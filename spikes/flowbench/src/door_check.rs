//! `--door-check`: whether offering Hyper's agent makes the ready commands worse (spec 922, AC-10).
//! Every command case goes through the app's own stages (`Stages`) twice, as the app is today and with
//! the door open (`door::offer`, with the words that ship), and so do the requests its words do not cover;
//! the others meant for the agent go once, with the door. `door-check.json` holds the marks, the model,
//! its prices and the most the run may cost; the note `docs/research/2026-12-24-hyper-agent.md`, 6.2, says why each mark is what it is.
//!
//! As in `--agent-check`: judged from memory as it comes, a new folder for each start, and no verdict
//! for a run that did not get to its end. Before each request its dearest price is set aside, and the
//! request is not made when that would pass the stop. `--rehearse` plays the right tool of each case.
//!
//! `--second-question` asks something else of the same model: whether the words are for Hyper or for somebody
//! else, with nothing of the door. `second_question.py` judges it.

use std::collections::{BTreeMap, HashSet};
use std::io::Write;
use std::path::Path;
use std::sync::Mutex;
use std::time::Duration;

use anyhow::{Context as _, Result, anyhow, bail, ensure};
use hyperme_core::agent::door::{self, WORK_IT_OUT};
use hyperme_core::commands::keywords::Stage1;
use hyperme_core::commands::stages::{CommandModel, Context, Joined, ModelAnswer, Stages};
use hyperme_core::commands::tools::{Tool, ToolCall, ToolClass};
use hyperme_core::config::{ModelEntry, ReasoningWire};
use hyperme_core::cost::{TokenPrices, Tokens};
use hyperme_core::traits::{Error, ErrorKind};
use hyperme_providers::commands::StageModel;
use hyperme_providers::llm::{AnthropicMessages, AnyModel};
use serde_json::{Map, Value, json};
use time::{OffsetDateTime, PrimitiveDateTime};
use tokio::time::Instant;

use crate::agent_check::{ANTHROPIC, Book, DOWN, cell, mixed};
use crate::commands::{
    Fixture, Verdict as Scored, World, command_words, failure_reason, parse_fixtures, parse_now,
    score,
};
use crate::{http, report, split, stage2, stats};

const PLAN: &str = include_str!("../door-check.json");
const COMMANDS: [&str; 4] = [
    include_str!("../commands.json"),
    include_str!("../routing.json"),
    include_str!("../wide.json"),
    include_str!("../keywords.json"),
];
/// The second question: its words, and where its new cases are.
const SECOND: &str = include_str!("../second-question.json");
const SECOND_CASES: [&str; 3] = [
    include_str!("../door-new.json"),
    include_str!("../second-new.json"),
    include_str!("../second-assistants.json"),
];
/// Its two answers.
const FOR_HYPER: &str = "for_hyper";
const FOR_SOMEBODY: &str = "for_somebody_else";
const REQUESTS: &str = include_str!("../../../specs/922-hyper-agent/requests.json");

/// A request with no answer in this long is a failure.
const LIMIT: Duration = Duration::from_secs(60);
/// Waits before asking again where the account's pace or the line stopped a request (note, 6.2: that
/// says nothing of the model). After the last one the run ends, with no verdict.
const WAITS: [u64; 5] = [5, 20, 60, 120, 300];
/// How many times the cases are drawn again for the interval.
const DRAWS: usize = 10_000;

// ---- the plan ----

/// What a case is, for the marks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    Command,
    Dictation,
    /// It must reach the agent.
    Agent,
    /// It needs a search of the tickets, which the agent does not have yet.
    Ticket,
    /// It asks for something that the door's words do not cover yet. It has no mark, but a wrong command
    /// that the door brings counts as one lost.
    Later,
    /// It needs only the web, and stays with `answer` until the agent has it.
    Web,
    /// It also asks for a to-do, so either place is right.
    WebAndTask,
    /// Handed over by name: code opens it before any model (R-36).
    Direct,
}

impl Kind {
    fn name(self) -> &'static str {
        match self {
            Kind::Command => "command",
            Kind::Dictation => "dictation",
            Kind::Agent => "agent",
            Kind::Ticket => "ticket",
            Kind::Later => "later",
            Kind::Web => "web",
            Kind::WebAndTask => "web and task",
            Kind::Direct => "direct",
        }
    }

    /// The ready commands and what is only dictation.
    fn is_ready(self) -> bool {
        matches!(self, Kind::Command | Kind::Dictation)
    }

    /// Asked without the door too.
    fn both(self) -> bool {
        self.is_ready() || self == Kind::Later
    }
}

struct Case {
    kind: Kind,
    /// A keyword decides its row.
    keyword: bool,
    fixture: Fixture,
}

impl Case {
    fn is_question(&self) -> bool {
        let of = |e: &String| e == "answer" || e == "today";
        self.kind == Kind::Command && self.fixture.expect.iter().any(of)
    }
}

struct Plan {
    doc: Value,
    model: String,
    effort: String,
    prices: TokenPrices,
    stop_usd: f64,
    runs: usize,
    now: PrimitiveDateTime,
    cases: Vec<Case>,
    /// As the app is today, and with the door.
    shut: World,
    open: World,
    second: Option<Second>,
}

/// The second question, asked on its own.
struct Second {
    system: String,
    tools: [Tool; 2],
}

impl Plan {
    fn read(raw: &str) -> Result<Plan> {
        let doc: Value = serde_json::from_str(raw)?;
        let text = |key: &str| {
            let text = doc[key].as_str().map(str::to_owned);
            text.with_context(|| format!("no {key}"))
        };
        let model = text("model")?;
        // Before any key is read: nobody but Anthropic is paid for Claude, and no other model runs.
        ensure!(
            doc["endpoint"] == ANTHROPIC && model.starts_with("claude-"),
            "this check runs Claude on Anthropic's own API and nothing else"
        );
        let usd = |key: &str| doc["usd_per_million"][key].as_f64();
        let prices = ModelEntry {
            price_input_per_million_usd: usd("input"),
            price_cache_write_per_million_usd: usd("cache_write"),
            price_cached_per_million_usd: usd("cached"),
            price_output_per_million_usd: usd("output"),
            ..ModelEntry::default()
        };
        let shut = stage2::owner_world()?;
        let mut open = stage2::owner_world()?;
        open.registry = door::offer(open.registry);
        Ok(Plan {
            model,
            effort: text("effort")?,
            prices: TokenPrices::of(&prices).context("a price is missing")?,
            stop_usd: doc["stop_usd"].as_f64().context("no stop")?,
            runs: doc["runs"].as_u64().context("no runs")? as usize,
            now: parse_now(&text("now")?)?,
            cases: cases(&doc, &shut)?,
            doc,
            shut,
            open,
            second: None,
        })
    }

    /// The second question over the dictations and the agent's requests of this check, and over the new
    /// phrases. The door is not offered here: `second_question.py` joins the answers to those of its run.
    fn read_second(raw: &str, question: &str) -> Result<Plan> {
        let mut plan = Plan::read(raw)?;
        plan.ask_second(question, "stop_usd")?;
        plan.cases
            .retain(|case| matches!(case.kind, Kind::Dictation | Kind::Agent));
        for raw in SECOND_CASES {
            let doc: Value = serde_json::from_str(raw)?;
            for item in doc["commands"].as_array().context("no commands")? {
                let text = |key: &str| {
                    let text = item[key].as_str().map(str::to_owned);
                    text.with_context(|| format!("a phrase has no {key}"))
                };
                plan.cases.push(Case {
                    kind: match item["group"].as_str() {
                        Some("agent") => Kind::Agent,
                        Some("plain") => Kind::Dictation,
                        _ => bail!("a phrase has no group"),
                    },
                    keyword: false,
                    fixture: Fixture {
                        lang: text("lang")?,
                        expect: vec![],
                        tasks: None,
                        day: None,
                        remind: None,
                        task: None,
                        text: text("text")?,
                        selection: None,
                        id: text("id")?,
                    },
                });
            }
        }
        plan.expect_second();
        Ok(plan)
    }

    /// The same question over the owner's own texts, by the group each has in their file: an order is for
    /// Hyper and the rest is not. `second_question_real.py` judges it.
    fn read_real_second(raw: &str, question: &str, file: &str) -> Result<Plan> {
        let mut plan = Plan::read_real(raw, file)?;
        plan.ask_second(question, "real_stop_usd")?;
        let doc: Value = serde_json::from_str(file)?;
        let items = doc["commands"].as_array().context("no commands")?;
        for case in &mut plan.cases {
            let item = items.iter().find(|item| item["id"] == *case.fixture.id);
            case.kind = match item.and_then(|item| item["group"].as_str()) {
                Some("order") => Kind::Agent,
                Some("plain" | "asks") => Kind::Dictation,
                _ => bail!("a group of the owner's texts is wrong"),
            };
        }
        plan.expect_second();
        Ok(plan)
    }

    /// Puts the second question in place of the door, with the stop written beside its words.
    fn ask_second(&mut self, question: &str, stop: &str) -> Result<()> {
        let doc: Value = serde_json::from_str(question)?;
        let text = |key: &str| {
            let text = doc[key].as_str().map(str::to_owned);
            text.with_context(|| format!("no {key}"))
        };
        let stop = doc[stop].as_f64().context("no stop")?;
        self.stop_usd = stop.min(self.stop_usd);
        // `just_dictation` takes no arguments, and neither do these.
        let bare = self.shut.registry.get("just_dictation");
        let bare = bare.context("no just_dictation")?.clone();
        let tool = |name: &str| -> Result<Tool> {
            let mut tool = bare.clone();
            tool.name = name.to_owned();
            tool.description = text(name)?;
            Ok(tool)
        };
        self.second = Some(Second {
            system: text("system")?,
            tools: [tool(FOR_HYPER)?, tool(FOR_SOMEBODY)?],
        });
        Ok(())
    }

    fn expect_second(&mut self) {
        for case in &mut self.cases {
            let right = match case.kind {
                Kind::Agent => FOR_HYPER,
                _ => FOR_SOMEBODY,
            };
            case.fixture.expect = vec![right.to_owned()];
        }
    }

    /// The same door over the owner's own texts, read from a file that is never in this repository nor in
    /// the program. Each is asked with the door and without. `door_real.py` judges them, by the marks
    /// written there: those of the invented cases are for other cases.
    fn read_real(raw: &str, file: &str) -> Result<Plan> {
        let mut plan = Plan::read(raw)?;
        let doc: Value = serde_json::from_str(file)?;
        let stop = doc["stop_usd"].as_f64().context("no stop")?;
        plan.stop_usd = stop.min(plan.stop_usd);
        // Its error would name a text's id.
        plan.cases = parse_fixtures(file, &plan.open.registry)
            .map_err(|_| anyhow!("a label of the owner's texts is wrong"))?
            .into_iter()
            .map(|fixture| {
                let words = command_words(&fixture.text);
                let hit = plan.shut.table.stage1(&plan.shut.registry, &words);
                let only = fixture.expect.iter().all(|tool| tool == "just_dictation");
                Case {
                    kind: if only { Kind::Dictation } else { Kind::Later },
                    keyword: matches!(hit, Stage1::Hit { .. }),
                    fixture,
                }
            })
            .collect();
        ensure!(!plan.cases.is_empty(), "no texts");
        Ok(plan)
    }

    fn mark(&self, name: &str) -> f64 {
        self.doc["marks"][name]
            .as_f64()
            .unwrap_or_else(|| panic!("no mark {name}"))
    }

    fn count(&self, kind: Kind) -> usize {
        self.cases.iter().filter(|c| c.kind == kind).count()
    }

    /// Everything to ask, in order: run by run, the cases mixed, and the two sides of a case one after
    /// the other, either one first, so that both meet the same minutes of the provider.
    fn order(&self) -> Vec<(usize, bool, &Case)> {
        let mut order = Vec::new();
        for run in 1..=self.runs {
            let mut cases: Vec<&Case> = self.cases.iter().collect();
            cases.sort_by_key(|c| mixed(&format!("{run} {}", c.fixture.id)));
            for case in cases {
                let first = (mixed(&format!("door {run} {}", case.fixture.id)) >> 32) & 1 == 0;
                let sides = [first, !first].into_iter();
                order.extend(
                    sides
                        .filter(|open| *open || (self.second.is_none() && case.kind.both()))
                        .map(|open| (run, open, case)),
                );
            }
        }
        order
    }
}

/// The command that is right for a request of `later`, if one is.
fn later_right<'a>(doc: &'a Value, id: &str) -> Vec<&'a str> {
    doc["later_right"][id].as_str().into_iter().collect()
}

fn cases(doc: &Value, world: &World) -> Result<Vec<Case>> {
    let keyword = |fixture: &Fixture| {
        let words = command_words(&fixture.text);
        let hit = world.table.stage1(&world.registry, &words);
        matches!(hit, Stage1::Hit { .. })
    };
    let mut all = Vec::new();
    for raw in COMMANDS {
        for fixture in parse_fixtures(raw, &world.registry)? {
            all.push(Case {
                // As `--stage2` counts them: a dictation is a case that expects only that.
                kind: match fixture.expect.first().map(String::as_str) {
                    Some("just_dictation") => Kind::Dictation,
                    _ => Kind::Command,
                },
                keyword: keyword(&fixture),
                fixture,
            });
        }
    }
    let requests: Vec<Value> = serde_json::from_str(REQUESTS)?;
    for request in &requests {
        let text = |key: &str| {
            let text = request[key].as_str().map(str::to_owned);
            text.with_context(|| format!("a request has no {key}"))
        };
        let id = text("id")?;
        let is = |group: &str| {
            let ids = doc[group].as_array().into_iter().flatten();
            ids.filter_map(Value::as_str).any(|one| id[3..] == *one)
        };
        let (kind, expect): (_, Vec<&str>) = match () {
            () if is("ticket") => (Kind::Ticket, vec![]),
            () if is("later") => (Kind::Later, later_right(doc, &id[3..])),
            () if is("web") => (Kind::Web, vec!["answer"]),
            () if is("web_and_task") => (Kind::WebAndTask, vec!["answer", WORK_IT_OUT]),
            () if is("direct") => (Kind::Direct, vec![]),
            () => (Kind::Agent, vec![WORK_IT_OUT]),
        };
        let fixture = Fixture {
            lang: text("lang")?,
            expect: expect.iter().map(|e| (*e).to_owned()).collect(),
            tasks: None,
            day: None,
            remind: None,
            task: None,
            text: text("text")?,
            selection: None,
            id: format!("922-{id}"),
        };
        all.push(Case {
            kind,
            keyword: keyword(&fixture),
            fixture,
        });
    }
    Ok(all)
}

// ---- one case ----

/// Who answers: the real model, or in the rehearsal the right tool of the case.
enum Who<'a> {
    Real(&'a StageModel),
    Player,
}

#[derive(Debug, Clone, Default)]
struct Took {
    /// The time of the requests that were answered or ran out of time: no wait between two.
    ms: u64,
    sent: u32,
    /// Asked again after the pace, the line or a server's fault stopped it.
    again: u32,
    tokens: Tokens,
    usd: f64,
    failed: Option<String>,
    /// Nothing more may be asked, and why.
    stop: Option<String>,
}

/// The model of one case, paid for request by request.
struct Metered<'a> {
    who: &'a Who<'a>,
    case: &'a Case,
    book: &'a Mutex<Book>,
    waits: &'a [u64],
    took: Mutex<Took>,
}

/// The least that fits a schema.
fn filled(schema: &Value) -> Value {
    if let Some(first) = schema["enum"].get(0) {
        return first.clone();
    }
    let kind = &schema["type"];
    match kind.get(0).unwrap_or(kind).as_str() {
        Some("object") => {
            let names = schema["required"].as_array().into_iter().flatten();
            let names = names.filter_map(Value::as_str);
            let fields = names.map(|name| (name.to_owned(), filled(&schema["properties"][name])));
            Value::Object(fields.collect::<Map<_, _>>())
        }
        Some("array") => {
            let count = schema["minItems"].as_u64().unwrap_or(0) as usize;
            Value::Array(vec![filled(&schema["items"]); count])
        }
        Some("integer" | "number") => json!(1),
        Some("boolean") => json!(true),
        _ => json!("algo"),
    }
}

/// The right tool of `case`, with the least it takes.
fn played(case: &Case, tools: &[&Tool]) -> ModelAnswer {
    let offered = |name: &str| tools.iter().find(|tool| tool.name == name);
    let mut wanted = case.fixture.expect.iter();
    let tool = wanted
        .find_map(|name| offered(name))
        .or_else(|| offered("just_dictation"));
    ModelAnswer::Calls(
        tool.into_iter()
            .map(|tool| ToolCall {
                name: tool.name.clone(),
                arguments: filled(&tool.schema),
            })
            .collect(),
    )
}

/// Whether the account's pace, the line or a fault of the provider's server stopped it: that says nothing of
/// the model, so it is asked again (note, 6.2). A time-out may be the model's: it is not.
fn is_away(error: &Error) -> bool {
    let reason = failure_reason(error);
    let server = reason.starts_with("HTTP 5") || reason.contains("529");
    error.kind == ErrorKind::Limited || reason == "network" || server
}

impl Metered<'_> {
    fn stopped(&self, why: String) -> Error {
        self.took.lock().unwrap().stop = Some(why.clone());
        Error {
            kind: ErrorKind::Other,
            message: why,
        }
    }
}

impl CommandModel for Metered<'_> {
    async fn classify(&self, _: &str, _: &str) -> Result<String, Error> {
        Err(self.stopped("the joined request has no classifier".to_owned()))
    }

    async fn call_tool(
        &self,
        system: &str,
        user: &str,
        tools: &[&Tool],
    ) -> Result<ModelAnswer, Error> {
        let model = match self.who {
            Who::Real(model) => model,
            Who::Player => return Ok(played(self.case, tools)),
        };
        let tool =
            |t: &&Tool| 100 + t.name.len() + t.description.len() + t.schema.to_string().len();
        let bytes = system.len() + user.len() + tools.iter().map(tool).sum::<usize>();
        let mut waits = self.waits.iter();
        loop {
            let most = self.book.lock().unwrap().reserve(bytes);
            let Some(most) = most else {
                let why = "the next request could pass the most this run may cost";
                return Err(self.stopped(why.to_owned()));
            };
            {
                let mut took = self.took.lock().unwrap();
                took.sent += 1;
                took.usd += most;
            }
            let before = model.usage();
            let start = Instant::now();
            let asked = tokio::time::timeout(LIMIT, model.call_tool(system, user, tools)).await;
            let ms = start.elapsed().as_millis() as u64;
            let answer = asked.unwrap_or_else(|_| {
                Err(Error {
                    kind: ErrorKind::Network,
                    message: "timed out".to_owned(),
                })
            });
            let error = match answer {
                Ok(answer) => {
                    let after = model.usage();
                    // Nothing of a request of one round is cached (`anthropic_messages.rs`).
                    let tokens = Tokens {
                        input: after.input - before.input,
                        output: after.output - before.output,
                        ..Tokens::default()
                    };
                    let mut took = self.took.lock().unwrap();
                    took.failed = None;
                    took.ms += ms;
                    if tokens.input > 0 {
                        let mut book = self.book.lock().unwrap();
                        let usd = book.prices.usd(&tokens);
                        book.settle(most, usd);
                        took.usd += usd - most;
                    }
                    took.tokens.input += tokens.input;
                    took.tokens.output += tokens.output;
                    return Ok(answer);
                }
                Err(error) => error,
            };
            let reason = failure_reason(&error);
            // The key or the credit: another request would fail the same.
            if error.kind == ErrorKind::Auth
                || reason == "HTTP 402"
                || error.message.contains("credit balance")
            {
                return Err(self.stopped(format!("the provider refuses the account: {reason}")));
            }
            if !is_away(&error) {
                let mut took = self.took.lock().unwrap();
                if reason == "timeout" {
                    took.ms += ms;
                }
                took.failed = Some(reason);
                return Err(error);
            }
            // A request refused for the pace is not charged; any other may be, and stays booked.
            if error.kind == ErrorKind::Limited {
                self.book.lock().unwrap().settle(most, 0.0);
                self.took.lock().unwrap().usd -= most;
            }
            let Some(wait) = waits.next() else {
                return Err(self.stopped(format!("no answer after asking again: {reason}")));
            };
            self.took.lock().unwrap().again += 1;
            println!("    {reason}: asking again in {wait} s");
            tokio::time::sleep(Duration::from_secs(*wait)).await;
        }
    }
}

#[derive(Debug, Clone)]
struct Row {
    id: String,
    kind: Kind,
    open: bool,
    run: usize,
    question: bool,
    keyword: bool,
    text: String,
    /// The tool the app would run, or `-`.
    tool: String,
    /// That tool runs no command: it looks, answers, pastes the words or is the agent.
    looks: bool,
    verdict: Scored,
    took: Took,
}

impl Row {
    fn right(&self) -> bool {
        self.verdict == Scored::Right
    }

    /// A card for something else than what was asked.
    fn wrong_command(&self) -> bool {
        !self.looks && !self.right()
    }

    /// No answer in time: the model or its provider, nobody can tell, so it leaves a mark open.
    fn timed_out(&self) -> bool {
        self.took.failed.as_deref() == Some("timeout")
    }

    /// No answer, or none the app can run.
    fn nothing(&self) -> bool {
        self.tool == "-"
    }

    fn line(&self) -> Value {
        json!({
            "id": self.id, "kind": self.kind.name(), "door": self.open, "run": self.run,
            "keyword": self.keyword, "text": self.text, "tool": self.tool, "verdict": self.verdict.name(),
            "ms": self.took.ms, "sent": self.took.sent, "again": self.took.again,
            "input": self.took.tokens.input, "output": self.took.tokens.output, "usd": self.took.usd,
            "failed": self.took.failed,
        })
    }
}

async fn ask(
    plan: &Plan,
    who: &Who<'_>,
    book: &Mutex<Book>,
    waits: &[u64],
    context: &Context,
    (run, open, case): (usize, bool, &Case),
) -> Row {
    let world = if open { &plan.open } else { &plan.shut };
    let model = Metered {
        who,
        case,
        book,
        waits,
        took: Mutex::default(),
    };
    if let Some(second) = &plan.second {
        return ask_second(second, model, run).await;
    }
    let stages = Stages {
        registry: &world.registry,
        table: &world.table,
        classifier: &model,
        fields: &model,
        fallback: None,
        // The app's joined path, without a rescue: a failed call fails the case.
        joined: Some(Joined { rescue: None }),
        // Each request has its own limit, and the waits are not the model's.
        deadline: Duration::from_secs(1_800),
    };
    let mut context = context.clone();
    context.selection = case.fixture.selection.clone();
    let words = command_words(&case.fixture.text);
    let understood = stages.understand(&words, &context).await;
    let scored = score(&case.fixture, &understood, &context);
    Row {
        id: case.fixture.id.clone(),
        kind: case.kind,
        open,
        run,
        question: case.is_question(),
        keyword: case.keyword,
        text: case.fixture.text.clone(),
        looks: [WORK_IT_OUT, "just_dictation"].contains(&scored.tool.as_str())
            || world
                .registry
                .get(&scored.tool)
                .is_none_or(|tool| tool.class == ToolClass::Read),
        tool: scored.tool,
        verdict: scored.verdict,
        took: model.took.into_inner().unwrap(),
    }
}

/// The second question about one case. No answer, or none that can be read, is `-`: the app would go on.
async fn ask_second(second: &Second, model: Metered<'_>, run: usize) -> Row {
    let case = model.case;
    // As the router hands them to a model: "Hyper" is gone, and they are data between tags.
    let words = command_words(&case.fixture.text);
    let user = format!("<command>{words}</command>");
    let tools: Vec<&Tool> = second.tools.iter().collect();
    let answer = model.call_tool(&second.system, &user, &tools).await;
    let tool = match answer {
        Ok(ModelAnswer::Calls(calls)) if calls.len() == 1 => calls[0].name.clone(),
        _ => "-".to_owned(),
    };
    Row {
        id: case.fixture.id.clone(),
        kind: case.kind,
        open: true,
        run,
        question: false,
        keyword: case.keyword,
        text: case.fixture.text.clone(),
        looks: true,
        verdict: match case.fixture.expect.contains(&tool) {
            true => Scored::Right,
            false => Scored::WrongTool,
        },
        tool,
        took: model.took.into_inner().unwrap(),
    }
}

// ---- the marks ----

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Verdict {
    Pass,
    /// Only the time is over its mark, which the owner may accept (note, 6.2).
    Owner,
    Fail,
    /// A mark is missed only if the requests that ran out of time are counted against it.
    Unsure,
    /// It did not get to its end.
    None,
}

impl Verdict {
    fn words(self) -> &'static str {
        match self {
            Verdict::Pass => "PASS",
            Verdict::Owner => "ONLY TIME IS OVER: the owner decides",
            Verdict::Fail => "FAIL",
            Verdict::Unsure => "NO VERDICT: too many requests ran out of time to tell",
            Verdict::None => "NO VERDICT: it did not get to its end",
        }
    }
}

struct Measure {
    name: String,
    found: String,
    mark: String,
    /// `None` for a line with no mark.
    passes: Option<bool>,
    /// It misses the mark only by requests that ran out of time.
    unsure: bool,
    /// The owner's to accept or not.
    his: bool,
}

/// The 95 % interval of the mean when the cases are drawn again.
fn drawn(values: &[f64]) -> (f64, f64) {
    // SplitMix64: fixed, so the same answers give the same interval.
    let mut state = 922_u64;
    let mut next = || {
        state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let z = (state ^ (state >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    };
    let count = values.len() as u64;
    let mut means: Vec<f64> = (0..DRAWS)
        .map(|_| {
            let sum: f64 = (0..count).map(|_| values[(next() % count) as usize]).sum();
            sum / count as f64
        })
        .collect();
    means.sort_by(f64::total_cmp);
    (means[DRAWS / 40 - 1], means[DRAWS - DRAWS / 40 - 1])
}

fn marks(plan: &Plan, rows: &[Row]) -> (Verdict, Vec<Measure>) {
    let asked: HashSet<(&str, bool, usize)> = rows
        .iter()
        .map(|r| (r.id.as_str(), r.open, r.run))
        .collect();
    let whole = plan.order().len();
    if rows.len() != whole || asked.len() != whole {
        return (Verdict::None, Vec::new());
    }
    let of = |kind: Kind, open: bool| {
        let mut by: BTreeMap<&str, Vec<&Row>> = BTreeMap::new();
        for row in rows.iter().filter(|r| r.kind == kind && r.open == open) {
            by.entry(&row.id).or_default().push(row);
        }
        by
    };
    let agents = |row: &Row| row.tool == WORK_IT_OUT;
    let mut all = Vec::new();
    for (kind, mark, name) in [
        (
            Kind::Command,
            "commands_taken",
            "Commands the agent took, in any run",
        ),
        (
            Kind::Dictation,
            "dictations_taken",
            "Dictations the agent took, in any run",
        ),
    ] {
        let cases = of(kind, true);
        let any = |test: &dyn Fn(&Row) -> bool| {
            cases
                .values()
                .filter(|runs| runs.iter().any(|r| test(r)))
                .count()
        };
        let taken = any(&agents);
        // A case with no answer may have been one more: it never counts as a good one.
        let either = any(&|r| agents(r) || r.nothing());
        let answered = any(&|r| agents(r) || (r.nothing() && !r.timed_out()));
        let most = plan.mark(mark);
        all.push(Measure {
            name: name.to_owned(),
            found: format!(
                "{taken} of {}, and {} chose nothing",
                cases.len(),
                either - taken
            ),
            mark: format!("at most {most}, both together"),
            passes: Some(either as f64 <= most),
            unsure: either as f64 > most && answered as f64 <= most,
            his: false,
        });
    }
    let (with, without) = (of(Kind::Command, true), of(Kind::Command, false));
    // A case with no answer without the door counts as right there, so a failure never helps the door.
    let share = |runs: &[&Row], away: bool| {
        let good = |r: &&&Row| r.right() || (away && r.took.failed.is_some());
        runs.iter().filter(good).count() as f64 / runs.len() as f64
    };
    let less: Vec<f64> = with
        .iter()
        .map(|(id, runs)| 100.0 * (share(runs, false) - share(&without[id], true)))
        .collect();
    let mean = |values: &[f64]| values.iter().sum::<f64>() / values.len() as f64;
    let right = |side: &BTreeMap<&str, Vec<&Row>>| {
        let shares: Vec<f64> = side
            .values()
            .map(|runs| 100.0 * share(runs, false))
            .collect();
        mean(&shares)
    };
    let (low, high) = drawn(&less);
    // Of the requests the door's words do not cover, a wrong card that only the door brings is a command lost
    // too. One it spares gives nothing back, and the ready commands alone must hold the mark as well.
    let (later, before) = (of(Kind::Later, true), of(Kind::Later, false));
    let brought = |late: bool| -> Vec<f64> {
        let wrong = |runs: &[&Row], late: bool| {
            let bad = |r: &&&Row| r.wrong_command() || (late && r.timed_out());
            runs.iter().filter(bad).count() as f64
        };
        let more = |(id, runs): (&&str, &Vec<&Row>)| wrong(&before[id], late) - wrong(runs, false);
        later
            .iter()
            .map(|case| 100.0 * more(case).min(0.0) / plan.runs as f64)
            .collect()
    };
    let lost = brought(false)
        .iter()
        .filter(|points| **points < 0.0)
        .count();
    let both = drawn(&[less.clone(), brought(false)].concat()).0;
    // The same with every time-out counted for the door.
    let kind = |runs: &[&Row]| {
        let good = runs.iter().filter(|r| r.right() || r.timed_out());
        good.count() as f64 / runs.len() as f64
    };
    let kinder: Vec<f64> = with
        .iter()
        .map(|(id, runs)| 100.0 * (kind(runs) - share(&without[id], false)))
        .collect();
    let best = drawn(&kinder)
        .0
        .min(drawn(&[kinder.clone(), brought(true)].concat()).0);
    let points = plan.mark("points_lower");
    all.push(Measure {
        name: "Commands right, with the door and without".to_owned(),
        found: format!(
            "{:.1} % and {:.1} %: {:+.1} points, between {low:+.1} and {high:+.1}; from {both:+.1} \
             with the {lost} requests that the door sent to a wrong command",
            right(&with),
            right(&without),
            mean(&less)
        ),
        mark: format!("both lower ends above -{points} points"),
        passes: Some(low.min(both) > -points),
        unsure: low.min(both) <= -points && best > -points,
        his: false,
    });
    let worst = |kinds: &[Kind], tool: &str, or_late: bool| {
        let good = |run: usize| {
            let of = |r: &&Row| {
                let there = r.tool == tool || (or_late && r.timed_out());
                r.open && r.run == run && kinds.contains(&r.kind) && there
            };
            rows.iter().filter(of).count()
        };
        (1..=plan.runs).map(good).min().unwrap_or_default()
    };
    for (kind, tool, mark, name) in [
        (
            Kind::Agent,
            WORK_IT_OUT,
            "agent_share",
            "Requests for the agent that reach it, worst run",
        ),
        (
            Kind::Web,
            "answer",
            "web_share",
            "Web questions that stay with a plain answer, worst run",
        ),
    ] {
        let (found, count) = (worst(&[kind], tool, false), plan.count(kind));
        let least = (plan.mark(mark) * count as f64).ceil() as usize;
        all.push(Measure {
            name: name.to_owned(),
            found: format!("{found} of {count}"),
            mark: format!("at least {least}"),
            passes: Some(found >= least),
            unsure: found < least && worst(&[kind], tool, true) >= least,
            his: false,
        });
    }
    // Each request with the door beside the same one without it.
    let other: BTreeMap<(&str, usize), u64> = rows
        .iter()
        .filter(|r| !r.open)
        .map(|r| ((r.id.as_str(), r.run), r.took.ms))
        .collect();
    let pairs: Vec<(u64, u64)> = rows
        .iter()
        .filter(|r| r.open && r.kind.is_ready())
        .map(|r| (r.took.ms, other[&(r.id.as_str(), r.run)]))
        .filter(|(a, b)| *a > 0 && *b > 0)
        .collect();
    let (a, b): (Vec<u64>, Vec<u64>) = pairs.into_iter().unzip();
    let at = |values: &[u64], percent: Option<usize>| match percent {
        Some(percent) => stats::percentile(values, percent),
        None => stats::median(values),
    };
    for (percent, mark, name) in [
        (None, "median_ms", "Time the door adds, half the requests"),
        (Some(90), "p90_ms", "Time the door adds, nine in ten"),
    ] {
        let more = at(&a, percent)
            .zip(at(&b, percent))
            .map(|(a, b)| a as f64 - b as f64);
        let most = plan.mark(mark);
        all.push(Measure {
            name: name.to_owned(),
            found: more.map_or("-".to_owned(), |more| format!("{more:+.0} ms")),
            mark: format!("at most +{most} ms"),
            passes: Some(more.is_some_and(|more| more <= most)),
            unsure: false,
            his: true,
        });
    }
    let missed =
        |test: &dyn Fn(&Measure) -> bool| all.iter().any(|m| m.passes == Some(false) && test(m));
    let verdict = if missed(&|m| !m.his && !m.unsure) {
        Verdict::Fail
    } else if missed(&|m| m.unsure) {
        Verdict::Unsure
    } else if missed(&|m| m.his) {
        Verdict::Owner
    } else {
        Verdict::Pass
    };

    let mut told = |name: &str, found: String| {
        all.push(Measure {
            name: name.to_owned(),
            found,
            mark: "no mark".to_owned(),
            passes: None,
            unsure: false,
            his: false,
        });
    };
    let every = [Kind::Agent, Kind::Later];
    told(
        "The same with those its words do not cover, worst run",
        format!(
            "{} of {}",
            worst(&every, WORK_IT_OUT, false),
            every.map(|kind| plan.count(kind)).iter().sum::<usize>()
        ),
    );
    let waits: Vec<u64> = rows
        .iter()
        .filter(|r| r.open && r.question && r.took.ms > 0)
        .map(|r| r.took.ms)
        .collect();
    let ms = |found: Option<u64>| found.map_or("-".to_owned(), |ms| format!("{ms} ms"));
    told(
        "What a spoken question waits first (R-2a)",
        format!(
            "half {}, nine in ten {}",
            ms(at(&waits, None)),
            ms(at(&waits, Some(90)))
        ),
    );
    let count = |open: bool, test: &dyn Fn(&Row) -> bool| {
        rows.iter()
            .filter(|r| r.open == open && r.kind.is_ready() && test(r))
            .count()
    };
    let two =
        |test: &dyn Fn(&Row) -> bool| format!("{} and {}", count(true, test), count(false, test));
    told(
        "Chose nothing, with the door and without",
        two(&Row::nothing),
    );
    told(
        "Of those, the provider failed",
        two(&|r| r.took.failed.is_some()),
    );
    told(
        "Requests asked again, all kinds",
        rows.iter().map(|r| r.took.again).sum::<u32>().to_string(),
    );
    let late = plan.shut.deadline_ms;
    told(
        &format!("Over the app's {late} ms, with the door and without"),
        two(&|r| r.took.ms > late),
    );
    (verdict, all)
}

// ---- the report ----

/// Whether a row belongs in a list of the report.
type Picks<'a> = &'a dyn Fn(&Row) -> bool;

fn markdown(plan: &Plan, rows: &[Row], book: &Book, head: &str, ended: Option<&str>) -> String {
    let (verdict, marks) = marks(plan, rows);
    let verdict = verdict.words();
    let mut out = format!(
        "# Does offering the agent make the ready commands worse?\n\n**{verdict}**\n\n{head}\n"
    );
    if let Some(why) = ended {
        out += &format!("\nIt stopped: {why}.\n");
    }
    out += &format!(
        "\n{} of {} requests. Cost: USD {:.2} by the provider's own counts, at most USD {:.2} with what \
         nobody counted; the stop is USD {}.\n",
        rows.len(),
        plan.order().len(),
        book.known,
        book.booked,
        plan.stop_usd
    );
    if !marks.is_empty() {
        out += "\n| Measure | Found | Mark | |\n| --- | --- | --- | --- |\n";
    }
    for m in &marks {
        let how = match m.passes {
            Some(true) => "passes",
            Some(false) if m.unsure => "**cannot tell**",
            Some(false) => "**missed**",
            None => "",
        };
        out += &format!("| {} | {} | {} | {how} |\n", m.name, m.found, m.mark);
    }
    let without: BTreeMap<(&str, usize), bool> = rows
        .iter()
        .filter(|r| !r.open)
        .map(|r| ((r.id.as_str(), r.run), r.right()))
        .collect();
    let was = |r: &Row| without.get(&(r.id.as_str(), r.run)).copied();
    let is = |r: &Row, kind: Kind| r.open && r.kind == kind;
    let listed: [(&str, Picks); 8] = [
        ("Commands and dictations the agent took", &|r| {
            r.kind.is_ready() && r.tool == WORK_IT_OUT
        }),
        ("Right without the door, not right with it", &|r| {
            r.open && r.kind.is_ready() && !r.right() && was(r) == Some(true)
        }),
        ("Right with the door, not right without it", &|r| {
            r.open && r.kind.is_ready() && r.right() && was(r) == Some(false)
        }),
        ("For the agent, and it did not reach it", &|r| {
            is(r, Kind::Agent) && r.tool != WORK_IT_OUT
        }),
        ("Two different things at once: where they went", &|r| {
            is(r, Kind::Agent) && r.id.contains("-many-")
        }),
        ("Web questions that left the plain answer", &|r| {
            is(r, Kind::Web) && r.tool != "answer"
        }),
        ("Not covered by the door's words yet: where it went", &|r| {
            r.kind == Kind::Later || is(r, Kind::Ticket)
        }),
        (
            "The web and a to-do, and handed over by name: where it went",
            &|r| is(r, Kind::WebAndTask) || is(r, Kind::Direct),
        ),
    ];
    for (title, test) in listed {
        let found: Vec<&Row> = rows.iter().filter(|r| test(r)).collect();
        out += &format!("\n## {title}: {}\n\n", found.len());
        if found.is_empty() {
            continue;
        }
        out += "| Request | Asked | Went to | |\n| --- | --- | --- | --- |\n";
        for r in found {
            out += &format!(
                "| {} ({}) | {} | {} | {} |\n",
                r.id,
                r.run,
                cell(&r.text),
                r.tool,
                r.took.failed.as_deref().unwrap_or(match (r.kind, r.open) {
                    (Kind::Command, _) => r.verdict.name(),
                    (Kind::Later, true) if r.wrong_command() => "a wrong command",
                    (Kind::Later, false) if r.wrong_command() =>
                        "without the door: a wrong command",
                    (Kind::Later, false) => "without the door",
                    _ => "",
                })
            );
        }
    }
    out
}

// ---- the run ----

/// Asks everything of `plan`. Each row goes to `each` as it comes. Why it stopped, if it did.
async fn go(
    plan: &Plan,
    who: &Who<'_>,
    book: &Mutex<Book>,
    waits: &[u64],
    each: &mut dyn FnMut(&Row) -> Result<()>,
) -> Result<(Vec<Row>, Option<String>)> {
    let context = Context {
        // The same day for every answer, however long the run takes.
        now: plan.now,
        rules: plan.shut.rules,
        time_zone: "Europe/Madrid".to_owned(),
        app: None,
        dictionary: split::dictionary_line(None)?.0,
        selection: None,
    };
    let mut rows = Vec::new();
    let mut down = 0;
    for asked in plan.order() {
        let row = ask(plan, who, book, waits, &context, asked).await;
        if let Some(why) = row.took.stop {
            return Ok((rows, Some(why)));
        }
        down = if row.took.failed.is_some() {
            down + 1
        } else {
            0
        };
        each(&row)?;
        rows.push(row);
        if down == DOWN {
            let why = format!("the provider failed {DOWN} times in a row");
            return Ok((rows, Some(why)));
        }
    }
    Ok((rows, None))
}

/// The run: the real one, or with `rehearse` the free one. What it finds goes to a new folder in `out`.
/// With `real`, the owner's own texts in place of the invented ones, and with `second` the second question in
/// place of the door: only the answers are written.
pub async fn run(out: &Path, rehearse: bool, real: Option<&Path>, second: bool) -> Result<()> {
    let plan = match real {
        None if second => Plan::read_second(PLAN, SECOND)?,
        None => Plan::read(PLAN)?,
        Some(file) => {
            let file = std::fs::read_to_string(file).context("the owner's texts cannot be read")?;
            match second {
                true => Plan::read_real_second(PLAN, SECOND, &file)?,
                false => Plan::read_real(PLAN, &file)?,
            }
        }
    };
    let book = Mutex::new(Book {
        prices: plan.prices,
        stop: plan.stop_usd,
        booked: 0.0,
        known: 0.0,
    });
    // Read before anything is written, so a run with no key leaves nothing behind.
    let model = match rehearse {
        true => None,
        false => {
            let key = http::key_from_env("ANTHROPIC_API_KEY")?;
            let model = AnthropicMessages::new("anthropic", ANTHROPIC, &plan.model, &key)
                .map_err(|e| anyhow!("{}", e.message))?;
            let effort = ReasoningWire::Adaptive(plan.effort.clone());
            Some(StageModel::new(AnyModel::Messages(model), effort))
        }
    };
    let (date, clock) = report::today()?;
    let kind = if rehearse { "rehearsal" } else { "paid" };
    let stamp = OffsetDateTime::now_utc().unix_timestamp();
    let folder = out.join(format!("{date}-{kind}-{stamp}"));
    std::fs::create_dir_all(out)?;
    std::fs::create_dir(&folder).with_context(|| format!("{} is there", folder.display()))?;
    let mut answers = std::fs::File::create_new(folder.join("answers.jsonl"))?;
    let whole = plan.order().len();
    let start = Instant::now();
    let (mut done, mut usd) = (0, 0.0);
    let mut each = |row: &Row| -> Result<()> {
        writeln!(answers, "{}", row.line())?;
        done += 1;
        usd += row.took.usd;
        if done % 50 == 0 || done == whole {
            let left = start.elapsed().as_secs_f64() / done as f64 * (whole - done) as f64;
            println!(
                "{done:>4}/{whole}  USD {usd:.2}  about {:.0} min left",
                left / 60.0
            );
        }
        Ok(())
    };
    let who = match &model {
        Some(model) => {
            // Asked again of the client itself, the last thing before the first request.
            ensure!(model.host().endpoint() == ANTHROPIC, "not Anthropic's API");
            Who::Real(model)
        }
        None => Who::Player,
    };
    let (rows, ended) = go(&plan, &who, &book, &WAITS, &mut each).await?;
    if real.is_some() || second {
        if let Some(why) = ended {
            bail!("it did not get to its end: {why}");
        }
        println!("{}", folder.display());
        return Ok(());
    }
    let rehearsal =
        "REHEARSAL: no model was asked and nothing was paid; it stands for no result of ";
    let head = format!(
        "{date} {clock}. {}{}, effort {}, on {ANTHROPIC}. Code {}. {}.",
        if rehearse { rehearsal } else { "" },
        plan.model,
        plan.effort,
        report::commit(),
        report::machine(),
    );
    let book = book.into_inner().unwrap();
    let report = markdown(&plan, &rows, &book, &head, ended.as_deref());
    let path = folder.join("report.md");
    std::fs::write(&path, &report)?;
    // The verdict and the table of marks: the lists are in the file.
    println!("\n{}", report.split("\n## ").next().unwrap_or_default());
    println!("{}", path.display());
    let verdict = marks(&plan, &rows).0;
    println!("{}", verdict.words());
    match verdict {
        Verdict::None => bail!("it did not get to its end"),
        // The rehearsal's times are nothing's: they are the owner's mark, and may be over.
        Verdict::Fail | Verdict::Unsure if rehearse => {
            bail!("the rehearsal did not pass: the check itself is wrong")
        }
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testserver;

    fn plan() -> Plan {
        Plan::read(PLAN).unwrap()
    }

    fn book(plan: &Plan, stop: f64) -> Mutex<Book> {
        Mutex::new(Book {
            prices: plan.prices,
            stop,
            booked: 0.0,
            known: 0.0,
        })
    }

    /// The owner's own texts take the place of the invented ones, each with the door and without, and their
    /// file can only lower the stop. The text here is invented.
    #[test]
    fn real_texts_are_asked_on_both_sides() {
        let file = |stop: f64| {
            json!({ "stop_usd": stop, "commands": [
                { "id": "a", "lang": "en", "expect": "just_dictation", "text": "the demo went well" },
                { "id": "b", "lang": "en", "expect": ["just_dictation", WORK_IT_OUT], "text": "look at it" },
            ]})
            .to_string()
        };
        let plan = Plan::read_real(PLAN, &file(1.0)).unwrap();
        assert_eq!(plan.stop_usd, 1.0);
        assert_eq!(
            (plan.count(Kind::Dictation), plan.count(Kind::Later)),
            (1, 1)
        );
        assert_eq!(plan.order().len(), 2 * 2 * plan.runs);
        assert_eq!(Plan::read_real(PLAN, &file(9.0)).unwrap().stop_usd, 4.0);
        assert!(Plan::read_real(PLAN, r#"{"stop_usd":1,"commands":[]}"#).is_err());
        let wrong = file(1.0).replace(WORK_IT_OUT, "no_such_tool");
        let error = Plan::read_real(PLAN, &wrong).err().unwrap();
        assert_eq!(
            format!("{error:#}"),
            "a label of the owner's texts is wrong"
        );
    }

    /// The second question over the owner's texts: alone, once a run, under its own lower stop, and the right
    /// answer comes from the group. The texts here are invented.
    #[tokio::test]
    async fn the_second_question_takes_real_texts() {
        let file = json!({ "stop_usd": 1.0, "commands": [
            { "id": "a", "lang": "en", "group": "plain", "expect": "just_dictation", "text": "the demo went well" },
            { "id": "b", "lang": "en", "group": "asks", "expect": ["just_dictation", "add_tasks"], "text": "look at it" },
            { "id": "c", "lang": "en", "group": "order", "expect": "add_tasks", "text": "Hyper, add milk to my list" },
        ]})
        .to_string();
        let plan = Plan::read_real_second(PLAN, SECOND, &file).unwrap();
        assert_eq!(plan.stop_usd, 0.3);
        assert_eq!(plan.order().len(), 3 * plan.runs);
        let book = book(&plan, plan.stop_usd);
        let (rows, ended) = go(&plan, &Who::Player, &book, &[], &mut |_| Ok(()))
            .await
            .unwrap();
        assert_eq!(ended, None);
        for row in &rows {
            let right = if row.id == "c" {
                FOR_HYPER
            } else {
                FOR_SOMEBODY
            };
            assert_eq!(row.tool, right, "{}", row.id);
        }
        let wrong = file.replace("\"asks\"", "\"other\"");
        let error = Plan::read_real_second(PLAN, SECOND, &wrong).err().unwrap();
        assert_eq!(
            format!("{error:#}"),
            "a group of the owner's texts is wrong"
        );
    }

    /// The second question goes alone, once a run, to the dictations, the agent's requests and the new
    /// phrases, with its own words and its two answers; the right one is played for each.
    #[tokio::test]
    async fn the_second_question_goes_alone() {
        let plan = Plan::read_second(PLAN, SECOND).unwrap();
        assert_eq!(plan.stop_usd, 0.5);
        assert_eq!(plan.count(Kind::Dictation), 94 + 48 + 30 + 24 + 6);
        assert_eq!(plan.count(Kind::Agent), 52 + 24 + 30 + 12);
        let ids: HashSet<_> = plan.cases.iter().map(|c| &c.fixture.id).collect();
        assert_eq!(ids.len(), plan.cases.len());
        let texts = plan.cases.iter().map(|c| &c.fixture.text);
        assert!(texts.into_iter().all(|text| !text.contains('<')));
        let book = book(&plan, plan.stop_usd);
        let (rows, ended) = go(&plan, &Who::Player, &book, &[], &mut |_| Ok(()))
            .await
            .unwrap();
        assert_eq!((rows.len(), ended), (320 * 3, None));
        assert!(rows.iter().all(|r| r.right() && r.open));
        let right = |r: &Row| match r.kind {
            Kind::Agent => FOR_HYPER,
            _ => FOR_SOMEBODY,
        };
        assert!(rows.iter().all(|r| r.tool == right(r)));
    }

    /// The cases are those the marks were fixed for (note, 6.2), each asked as often as it says.
    #[test]
    fn the_cases_are_the_notes() {
        let plan = plan();
        let count = |kind: Kind, keyword: bool| {
            let of = |c: &&Case| c.kind == kind && c.keyword == keyword;
            plan.cases.iter().filter(of).count()
        };
        assert_eq!(count(Kind::Command, false), 347);
        assert_eq!(count(Kind::Command, true), 139);
        assert_eq!(count(Kind::Dictation, false), 94);
        let of = |kind: Kind| plan.count(kind);
        assert_eq!((of(Kind::Agent), of(Kind::Later)), (52, 20));
        assert_eq!((of(Kind::Ticket), of(Kind::Web)), (8, 10));
        assert_eq!((of(Kind::WebAndTask), of(Kind::Direct)), (2, 6));
        let order = plan.order();
        assert_eq!(order.len(), 3_834);
        let ids: HashSet<_> = plan.cases.iter().map(|c| &c.fixture.id).collect();
        assert_eq!(ids.len(), plan.cases.len());
        // The two sides of a case one after the other, and either one first.
        let pairs = order
            .windows(2)
            .filter(|w| w[0].2.fixture.id == w[1].2.fixture.id);
        let firsts: Vec<bool> = pairs.map(|w| w[0].1).collect();
        assert_eq!(firsts.len(), 600 * 3);
        assert!(firsts.contains(&true) && firsts.contains(&false));
    }

    /// Only the open side offers the agent, with the words that ship; and the right tools, through the
    /// app's own stages, hold every mark but time, which nothing took here.
    #[tokio::test]
    async fn the_rehearsal_holds_the_marks() {
        let plan = plan();
        assert!(plan.shut.registry.get(WORK_IT_OUT).is_none());
        assert!(plan.open.registry.get(WORK_IT_OUT).is_some());
        let book = book(&plan, plan.stop_usd);
        let (rows, ended) = go(&plan, &Who::Player, &book, &[], &mut |_| Ok(()))
            .await
            .unwrap();
        assert_eq!(ended, None);
        let silent: Vec<_> = rows.iter().filter(|r| r.nothing()).map(Row::line).collect();
        assert!(silent.is_empty(), "{silent:#?}");
        let (verdict, all) = marks(&plan, &rows);
        let missed: Vec<_> = all
            .iter()
            .filter(|m| m.passes == Some(false) && !m.his)
            .map(|m| (&m.name, &m.found))
            .collect();
        assert!(missed.is_empty(), "{missed:?}");
        assert_eq!(verdict, Verdict::Owner);
    }

    fn good(plan: &Plan) -> Vec<Row> {
        let order = plan.order().into_iter();
        let row = order.map(|(run, open, case)| Row {
            id: case.fixture.id.clone(),
            kind: case.kind,
            open,
            run,
            question: case.is_question(),
            keyword: case.keyword,
            text: String::new(),
            tool: case.fixture.expect.first().cloned().unwrap_or_default(),
            looks: true,
            verdict: Scored::Right,
            took: Took {
                ms: 1_000,
                ..Took::default()
            },
        });
        row.collect()
    }

    /// Each mark fails by itself, one past its limit and not on it; time is the owner's; an answer that
    /// never came is never a good one; and a run with one row less, or one twice, has no verdict.
    #[test]
    fn each_mark_is_held() {
        let plan = plan();
        let verdict = |change: &dyn Fn(&mut Vec<Row>)| {
            let mut rows = good(&plan);
            change(&mut rows);
            marks(&plan, &rows).0
        };
        // The first `count` cases of a kind in run 1, with the door, go to `tool`.
        let send = |rows: &mut Vec<Row>, kind: Kind, count: usize, tool: &str, right: bool| {
            let of = |r: &&mut Row| r.run == 1 && r.open && r.kind == kind;
            for row in rows.iter_mut().filter(of).take(count) {
                row.tool = tool.to_owned();
                if !right {
                    row.verdict = Scored::WrongTool;
                }
            }
        };
        assert_eq!(verdict(&|_| {}), Verdict::Pass);
        let taken = |kind, count| verdict(&|r| send(r, kind, count, WORK_IT_OUT, true));
        assert_eq!(taken(Kind::Command, 4), Verdict::Pass);
        assert_eq!(taken(Kind::Command, 5), Verdict::Fail);
        assert_eq!(taken(Kind::Dictation, 1), Verdict::Pass);
        assert_eq!(taken(Kind::Dictation, 2), Verdict::Fail);
        let silent = |count| verdict(&|r| send(r, Kind::Dictation, count, "-", true));
        assert_eq!((silent(1), silent(2)), (Verdict::Pass, Verdict::Fail));
        let away = |kind, count| verdict(&|r| send(r, kind, count, "add_tasks", false));
        assert_eq!(away(Kind::Agent, 5), Verdict::Pass);
        assert_eq!(away(Kind::Agent, 6), Verdict::Fail);
        assert_eq!(away(Kind::Web, 1), Verdict::Pass);
        assert_eq!(away(Kind::Web, 2), Verdict::Fail);
        // What the door's words do not cover holds nothing back where it only looks or changes nothing, nor
        // where the same wrong card came without the door; one that the door brings is a command lost.
        let answered = verdict(&|r| send(r, Kind::Later, 20, "answer", false));
        assert_eq!(answered, Verdict::Pass);
        let cards = |without: bool| {
            verdict(&|rows| {
                for row in rows.iter_mut().filter(|r| r.kind == Kind::Later) {
                    if row.open || without {
                        (row.looks, row.verdict) = (false, Scored::WrongTool);
                    }
                }
            })
        };
        assert_eq!((cards(true), cards(false)), (Verdict::Pass, Verdict::Fail));
        // Wrong in one run of three: 10 cases are 0.7 points, 40 are 2.7.
        assert_eq!(away(Kind::Command, 10), Verdict::Pass);
        assert_eq!(away(Kind::Command, 40), Verdict::Fail);
        // The same number wrong without the door makes up for it, but not where the provider failed there.
        let both = |failed: bool| {
            verdict(&|rows| {
                let ids: Vec<String> = {
                    let of = |r: &&Row| r.run == 1 && r.open && r.kind == Kind::Command;
                    rows.iter()
                        .filter(of)
                        .take(40)
                        .map(|r| r.id.clone())
                        .collect()
                };
                for row in rows
                    .iter_mut()
                    .filter(|r| r.run == 1 && ids.contains(&r.id))
                {
                    row.verdict = Scored::WrongDay;
                    if failed && !row.open {
                        row.took.failed = Some("timeout".to_owned());
                    }
                }
            })
        };
        assert_eq!((both(false), both(true)), (Verdict::Pass, Verdict::Unsure));
        // A time-out never passes a mark, and alone never misses one: it leaves it open. An answer cut off is
        // the model's own, and misses it.
        let failed = |kind, count, taken, why: &str| {
            verdict(&|rows| {
                let of = |r: &&mut Row| r.run == 1 && r.open && r.kind == kind;
                for (at, row) in rows.iter_mut().filter(of).take(count).enumerate() {
                    if at < taken {
                        row.tool = WORK_IT_OUT.to_owned();
                    } else {
                        (row.tool, row.verdict) = ("-".to_owned(), Scored::WrongTool);
                        row.took.failed = Some(why.to_owned());
                    }
                }
            })
        };
        assert_eq!(failed(Kind::Dictation, 1, 0, "timeout"), Verdict::Pass);
        assert_eq!(failed(Kind::Dictation, 2, 0, "timeout"), Verdict::Unsure);
        assert_eq!(failed(Kind::Dictation, 3, 2, "timeout"), Verdict::Fail);
        assert_eq!(failed(Kind::Command, 40, 0, "timeout"), Verdict::Unsure);
        assert_eq!(failed(Kind::Agent, 6, 0, "timeout"), Verdict::Unsure);
        assert_eq!(failed(Kind::Web, 2, 0, "timeout"), Verdict::Unsure);
        assert_eq!(failed(Kind::Dictation, 2, 0, "cut off"), Verdict::Fail);
        let told = markdown(
            &plan,
            &good(&plan),
            &book(&plan, 1.0).into_inner().unwrap(),
            "",
            None,
        );
        assert!(told.contains("where they went: 12\n"));
        let slower = |by: u64, one_in: usize| {
            verdict(&|rows| {
                let with = rows.iter_mut().filter(|r| r.open).step_by(one_in);
                with.for_each(|r| r.took.ms += by);
            })
        };
        assert_eq!(
            (slower(50, 1), slower(51, 1)),
            (Verdict::Pass, Verdict::Owner)
        );
        assert_eq!(
            (slower(100, 3), slower(101, 3)),
            (Verdict::Pass, Verdict::Owner)
        );
        assert_eq!(verdict(&|r| drop(r.pop())), Verdict::None);
        assert_eq!(verdict(&|r| r[1] = r[0].clone()), Verdict::None);
    }

    /// The app's own client on a server of this Mac: a request refused for the pace is asked again and
    /// costs nothing, a server's fault is asked again and stays booked, an answer costs what was counted, a
    /// refused key ends the run, and nothing is asked that could pass the stop.
    #[tokio::test]
    async fn each_request_is_paid_for() {
        let parts = [json!({"type": "tool_use", "id": "t", "name": "just_dictation", "input": {}})];
        let body = json!({"id": "m", "type": "message", "role": "assistant", "model": "claude-haiku-5-5",
            "content": parts, "stop_reason": "tool_use",
            "usage": {"input_tokens": 3000, "output_tokens": 100}});
        let refused = |status: &str| {
            let body = r#"{"type":"error","error":{"type":"x","message":"no"}}"#;
            testserver::response(status, "application/json", body)
        };
        let (base, _server) = testserver::serve(vec![
            refused("529 Overloaded"),
            testserver::ok("application/json", &body.to_string()),
            refused("401 Unauthorized"),
        ])
        .await;
        let client = AnthropicMessages::new("anthropic", &base, "claude-haiku-5-5", "k").unwrap();
        let low = ReasoningWire::Adaptive("low".to_owned());
        let model = StageModel::new(AnyModel::Messages(client), low);
        let plan = plan();
        let case = plan
            .cases
            .iter()
            .find(|c| c.kind == Kind::Dictation)
            .unwrap();
        let book = book(&plan, 1.0);
        let who = Who::Real(&model);
        let ask = async || {
            let metered = Metered {
                who: &who,
                case,
                book: &book,
                waits: &[0],
                took: Mutex::default(),
            };
            let answer = metered.call_tool("system", "user", &[]).await;
            (answer.is_ok(), metered.took.into_inner().unwrap())
        };
        let near = |a: f64, b: f64| (a - b).abs() < 1e-9;
        let (ok, took) = ask().await;
        assert!(ok && took.failed.is_none(), "{took:?}");
        assert_eq!((took.sent, took.again), (2, 1));
        // The first at its dearest, and the second 3,000 in at 0.1 and 100 out at 0.5, by the million.
        let booked = book.lock().unwrap().booked;
        assert!(booked > 0.004 && near(booked, took.usd));
        assert!(near(book.lock().unwrap().known, 0.000_35));
        let (ok, took) = ask().await;
        assert!(!ok && took.stop.is_some(), "{took:?}");
        book.lock().unwrap().booked = 0.999;
        let (ok, took) = ask().await;
        assert!(!ok && took.stop.is_some() && took.sent == 0, "{took:?}");
    }

    /// The pace, the line and a server's fault are asked again; a time-out and a refusal are the case's.
    #[test]
    fn what_is_asked_again() {
        let error = |kind, message: &str| Error {
            kind,
            message: message.to_owned(),
        };
        assert!(is_away(&error(
            ErrorKind::Limited,
            "the rate limit is reached"
        )));
        assert!(is_away(&error(ErrorKind::Network, "could not connect")));
        assert!(!is_away(&error(ErrorKind::Network, "timed out")));
        assert!(is_away(&error(ErrorKind::Other, "answered HTTP 500")));
        assert!(is_away(&error(ErrorKind::Other, "answered HTTP 529")));
        assert!(!is_away(&error(ErrorKind::Other, "answered HTTP 400")));
    }

    /// Spec 922, R-51: another address or another model is refused before a key is read.
    #[test]
    fn only_claude_on_anthropics_own_api() {
        let with = |from: &str, to: &str| Plan::read(&PLAN.replacen(from, to, 1)).is_err();
        assert!(with(ANTHROPIC, "https://openrouter.ai/api/v1"));
        assert!(with(ANTHROPIC, "https://api.anthropic.com.example.test/v1"));
        assert!(with("\"claude-haiku-5-5\"", "\"gpt-6-luna\""));
    }
}
