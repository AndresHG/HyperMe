//! `--commands`: how right and how fast a voice command is understood, per stage 3 model
//! (spec 27: stages 1 to 3, AC-15).
//!
//! Each command goes through the app's own [`Stages`]: the router's name stripping, the keyword
//! table of the default config (stage 1), the classifier on the cleanup model when no row
//! decides (stage 2), and one tool-calling request over the row's tools (stage 3), with the
//! app's prompts, tool schemas, schema check, one retry of an invalid answer, and date check.
//! The models are the app's [`StageModel`], so the requests are the ones that ship. Each case
//! names the tool it expects, and for tasks how many and which day; the report counts right
//! tools, right days, wrong tools, commands pasted as dictation (the worst miss), invalid calls
//! and failures, beside p50 and p90 times.
//!
//! Each row also has its price: the tokens stage 3's answers report, priced from the app's
//! catalogue or `prices.json` (issue #547), as USD per 1,000 commands. Each miss names why
//! (a rate limit, another HTTP status, a timeout, an invalid call) and in which stage, so a rate
//! limit on a free plan stands out from a wrong answer. Stage 2 is asked once per case and run:
//! every stage 3 model gets the same routing, and the classifier's host gets one request per
//! case, not one per model.
//!
//! These are real paid calls. Nothing here runs without `--commands` and a key, so `cargo test`
//! and CI never reach the network: the tests use the loopback test server. The report names
//! cases by id only, never their words or the model's fields, so a private case file stays
//! private.

use std::collections::HashMap;
use std::future::Future;
use std::io::Write as _;
use std::path::Path;
use std::sync::Mutex;
use std::time::Duration;

use anyhow::{Context as _, Result, anyhow, bail};
use hyperme_core::commands::dates::{CheckedDate, DateCheck};
use hyperme_core::commands::keywords::KeywordTable;
use hyperme_core::commands::route::{Route, route};
use hyperme_core::commands::stages::{CommandModel, Context, ModelAnswer, Stages, Understood};
use hyperme_core::commands::task_actions::{self, Change, Heard, Pick, Plan, Question};
use hyperme_core::commands::tools::{Refusal, Tool, ToolRegistry, ValidCall};
use hyperme_core::config::{Config, DEFAULT_CONFIG, ReasoningWire};
use hyperme_core::own_runs::check_openrouter_model;
use hyperme_core::schedule::Zone;
use hyperme_core::tasks::{DayRules, Task};
use hyperme_core::traits::{Error, ErrorKind};
use hyperme_providers::commands::{StageModel, TokenUsage};
use hyperme_providers::llm::{AnthropicMessages, AnyModel, OpenAiChat, OpenAiResponses};
use serde_json::{Value, json};
use time::{Date, Month, PrimitiveDateTime, Time, UtcDateTime, UtcOffset};
use tokio::time::Instant;

use crate::allowance::Allowance;
use crate::http::{ensure_ok, key_from_env};
use crate::report;
use crate::stage2::routed;
use crate::stats::{median, percentile};

/// Where a model runs: an OpenAI-compatible host, its key and the model.
pub struct Endpoint {
    pub http: reqwest::Client,
    pub base_url: String,
    pub key: String,
    pub key_env: String,
    pub model: String,
    /// `None` leaves `reasoning_effort` out.
    pub effort: Option<String>,
}

impl Endpoint {
    /// Builds an endpoint from `provider:model[:effort]`, for example
    /// `groq:openai/gpt-oss-20b:low`. The key is read from the provider's variable and never
    /// printed.
    pub fn parse(spec: &str, http: reqwest::Client) -> Result<Endpoint> {
        let (provider, model, effort) = parse_spec(spec)?;
        let (base_url, key_env) = preset(provider)?;
        Ok(Endpoint {
            http,
            base_url: base_url.to_owned(),
            key: key_from_env(key_env)?,
            key_env: key_env.to_owned(),
            model: model.to_owned(),
            effort: effort.map(str::to_owned),
        })
    }

    pub fn label(&self) -> String {
        let host = crate::net::host_of(&self.base_url).unwrap_or("?");
        match &self.effort {
            Some(effort) => format!("{} on {host}, effort {effort}", self.model),
            None => format!("{} on {host}", self.model),
        }
    }

    /// Opens the connection so the timed requests find it warm, as the app's early connect does.
    pub async fn warm(&self) -> Result<()> {
        let resp = self
            .http
            .get(format!("{}/models", self.base_url))
            .bearer_auth(&self.key)
            .send()
            .await
            .with_context(|| format!("connecting to {}", self.base_url))?;
        ensure_ok(resp, &self.key_env).await?.bytes().await?;
        Ok(())
    }

    /// Fields every request carries for this model's reasoning.
    pub(crate) fn reasoning_fields(&self, body: &mut Value) {
        if let Some(effort) = &self.effort {
            body["reasoning_effort"] = json!(effort);
        }
        // Groq: gpt-oss takes include_reasoning; Qwen needs a parsed or hidden format with tools.
        if self.model.starts_with("openai/gpt-oss") {
            body["include_reasoning"] = json!(false);
        } else if self.model.starts_with("qwen/") {
            body["reasoning_format"] = json!("hidden");
        }
    }
}

/// Splits `provider:model[:effort]`. Model names can hold `/` but not `:`, so a second `:`
/// starts the effort; `off` means none.
fn parse_spec(spec: &str) -> Result<(&str, &str, Option<&str>)> {
    let (provider, rest) = spec
        .split_once(':')
        .with_context(|| format!("{spec}: expected provider:model[:effort]"))?;
    preset(provider)?;
    let (model, effort) = match rest.rsplit_once(':') {
        Some((model, effort)) => (model, (effort != "off").then_some(effort)),
        None => (rest, None),
    };
    if provider == "openrouter" {
        check_openrouter_model(model).map_err(|e| anyhow!(e))?;
    }
    Ok((provider, model, effort))
}

/// Refuses a closed model on OpenRouter in any setup (`--split`, `--stage2`, `--fields`, …), so
/// a run stops before it reads a key or starts the relay.
pub fn check_openrouter_specs<'a>(specs: impl IntoIterator<Item = &'a str>) -> Result<()> {
    for part in specs.into_iter().flat_map(|spec| spec.split('+')) {
        let part = part
            .strip_prefix("joined:")
            .or_else(|| part.strip_prefix("sep:"))
            .unwrap_or(part);
        if part.starts_with("openrouter:") {
            parse_spec(part)?;
        }
    }
    Ok(())
}

/// The relay's URL once `--openrouter-route` started it; OpenRouter itself otherwise.
pub static OPENROUTER_BASE: std::sync::OnceLock<String> = std::sync::OnceLock::new();

fn preset(provider: &str) -> Result<(&'static str, &'static str)> {
    Ok(match provider {
        "groq" => ("https://api.groq.com/openai/v1", "GROQ_API_KEY"),
        "openai" => ("https://api.openai.com/v1", "OPENAI_API_KEY"),
        // Anthropic's OpenAI-compatible endpoint, for a Haiku-class candidate.
        "anthropic" => ("https://api.anthropic.com/v1", "ANTHROPIC_API_KEY"),
        // Stage 3 only: the APIs that call tools while the model reasons (issue #547).
        "openai-responses" => ("https://api.openai.com/v1", "OPENAI_API_KEY"),
        "anthropic-messages" => ("https://api.anthropic.com/v1", "ANTHROPIC_API_KEY"),
        "cerebras" => ("https://api.cerebras.ai/v1", "CEREBRAS_API_KEY"),
        // OpenRouter through the bench's relay, which pins each model to one host (#1074).
        "openrouter" => (
            OPENROUTER_BASE
                .get()
                .map(String::as_str)
                .unwrap_or(crate::orproxy::UPSTREAM),
            "OPENROUTER_API_KEY",
        ),
        // Google's OpenAI compatibility endpoint (beta), as in the app's provider catalogue.
        "gemini" => (
            "https://generativelanguage.googleapis.com/v1beta/openai",
            "GEMINI_API_KEY",
        ),
        other => bail!(
            "unknown provider {other}: groq, openai, anthropic, cerebras, gemini, \
openrouter, openai-responses or anthropic-messages"
        ),
    })
}

/// The app's chat model for `provider:model[:effort]`, with its key from the provider's
/// variable, and a label for the report. The model name comes from the command line only. Stage
/// 2 is always a chat model: it runs on the cleanup provider (C-8).
pub fn chat_model(spec: &str) -> Result<(String, StageModel)> {
    let candidate = candidate(spec)?;
    match candidate.model.inner() {
        AnyModel::Chat(_) => Ok((candidate.label, candidate.model)),
        _ => bail!("{spec}: stage 2 runs on a chat provider, as the app's cleanup does"),
    }
}

/// A stage 3 model to compare: its label, its provider and model as on the command line (for
/// the price), and the app's model on the provider's protocol.
pub struct Candidate {
    pub label: String,
    pub provider: String,
    pub model: StageModel,
}

/// The stage 3 models of `specs`, and a line for each one left out because its provider's key
/// variable is not set, so a run without, say, an Anthropic key still scores the others.
pub fn candidates(specs: &[String]) -> Result<(Vec<Candidate>, Vec<String>)> {
    let mut built = Vec::new();
    let mut skipped = Vec::new();
    for spec in specs {
        let (provider, _, _) = parse_spec(spec)?;
        let (_, key_env) = preset(provider)?;
        if key_from_env(key_env).is_err() {
            skipped.push(format!("{spec}: skipped, {key_env} is not set"));
            continue;
        }
        built.push(candidate(spec)?);
    }
    if built.is_empty() {
        bail!("no stage 3 model has its key: {}", skipped.join("; "));
    }
    Ok((built, skipped))
}

/// The app's stage 3 model for `provider:model[:effort]`, on the provider's protocol.
pub fn candidate(spec: &str) -> Result<Candidate> {
    let (provider, model, effort) = parse_spec(spec)?;
    let (base_url, key_env) = preset(provider)?;
    let key = key_from_env(key_env)?;
    let effort = effort.unwrap_or("off");
    // An effort the model does not take would fail every case after the whole paced run.
    let config = Config::default();
    // The bench sends its effort words as written, as chat completions take them.
    if let Some(entry) = config.provider(provider)
        && let Some(listed) = entry.models.iter().find(|m| m.id == model)
        && !listed.reasoning_effort.is_empty()
    {
        let efforts = listed.cleanup_efforts();
        if !efforts.iter().any(|e| e == effort) {
            bail!("{spec}: {model} takes {}", efforts.join(", "));
        }
    }
    let label = format!("{provider} {model}, effort {effort}");
    // The bench's effort words, sent as they were before the app's provider layer: OpenAI's
    // word, or no field for `off`; on Messages `off` turns thinking off, `between-tools` is
    // Sonnet 5.5's way, and another word is adaptive thinking at that effort.
    let openai = |effort: &str| match effort {
        "off" => ReasoningWire::Omit,
        word => ReasoningWire::Effort(word.to_owned()),
    };
    let built = match provider {
        "openai-responses" => OpenAiResponses::new(provider, base_url, model, &key)
            .map(|m| StageModel::new(AnyModel::Responses(m), openai(effort))),
        "anthropic-messages" => {
            let thinking = match effort {
                "off" => ReasoningWire::Disabled,
                "between-tools" => ReasoningWire::BetweenTools,
                level => ReasoningWire::Adaptive(level.to_owned()),
            };
            AnthropicMessages::new(provider, base_url, model, &key)
                .map(|m| StageModel::new(AnyModel::Messages(m), thinking))
        }
        _ => OpenAiChat::new(provider, base_url, model, &key)
            .map(|m| StageModel::new(AnyModel::Chat(m), openai(effort))),
    }
    .map_err(|e| anyhow!("{spec}: {}", e.message))?;
    Ok(Candidate {
        label,
        provider: provider.to_owned(),
        model: built,
    })
}

/// USD per million tokens, and where the figures come from.
#[derive(Clone, Debug, PartialEq)]
pub struct Price {
    pub input: f64,
    pub output: f64,
    pub source: String,
}

impl Price {
    /// What `tokens` cost, in USD.
    pub fn of(&self, tokens: TokenUsage) -> f64 {
        (tokens.input as f64 * self.input + tokens.output as f64 * self.output) / 1_000_000.0
    }
}

/// The price of `model` on `provider`: the app's catalogue first, with the day it was checked,
/// then `extra` (the bench's `prices.json`), keyed `provider:model`.
pub fn price(provider: &str, model: &str, extra: &Value) -> Option<Price> {
    let config = Config::default();
    // The bench's names for OpenAI's and Anthropic's own APIs are the app's `openai` and
    // `anthropic` entries since spec 560 (R-30).
    let entry = match provider {
        "openai-responses" => "openai",
        "anthropic-messages" => "anthropic",
        other => other,
    };
    let listed = config
        .provider(entry)
        .and_then(|p| p.models.iter().find(|m| m.id == model));
    if let Some(m) = listed
        && let (Some(input), Some(output)) = (
            m.price_input_per_million_usd,
            m.price_output_per_million_usd,
        )
    {
        let checked = m.prices_checked.as_deref().unwrap_or("date not given");
        return Some(Price {
            input,
            output,
            source: format!("app catalogue, checked {checked}"),
        });
    }
    let entry = &extra["models"][format!("{provider}:{model}")];
    Some(Price {
        input: entry["input_per_million_usd"].as_f64()?,
        output: entry["output_per_million_usd"].as_f64()?,
        source: format!(
            "{}, checked {}",
            entry["source"].as_str()?,
            entry["checked"].as_str()?
        ),
    })
}

/// Reads the bench's price file; an empty table when there is none.
pub fn load_prices(path: &Path) -> Result<Value> {
    if !path.exists() {
        return Ok(json!({}));
    }
    let raw =
        std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    serde_json::from_str(&raw).with_context(|| format!("{} is not JSON", path.display()))
}

/// Why a provider failed, from the app's error: its HTTP status (a rate limit named), a
/// rejected key, a timeout or another network failure. Never the body, which could hold words.
pub fn failure_reason(error: &Error) -> String {
    let message = &error.message;
    if error.kind == ErrorKind::Auth {
        return "key rejected".to_owned();
    }
    if let Some(at) = message.find("HTTP ") {
        let code: String = message[at + 5..].chars().take(3).collect();
        if code.len() == 3 && code.chars().all(|c| c.is_ascii_digit()) {
            return match code.as_str() {
                "429" => "rate limit (HTTP 429)".to_owned(),
                "529" => "overloaded (HTTP 529)".to_owned(),
                _ => format!("HTTP {code}"),
            };
        }
    }
    if message.contains("was not found") {
        return "model not found".to_owned();
    }
    if error.kind == ErrorKind::Network {
        let lower = message.to_lowercase();
        return if lower.contains("timed out") || lower.contains("timeout") {
            "timeout".to_owned()
        } else {
            "network".to_owned()
        };
    }
    if message.contains("not the JSON expected") {
        return "unreadable answer".to_owned();
    }
    "other error".to_owned()
}

/// The day an add or a change should land on, checked on its first task.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Day {
    Today,
    Tomorrow,
    /// No date at all.
    None,
}

/// The reminder a "remind me" should set (specs/1291-alerts, AC-26).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Remind {
    At(PrimitiveDateTime),
    /// No time said: the card asks when.
    Ask,
}

/// One case from the command file.
#[derive(Clone, Debug)]
pub struct Fixture {
    pub id: String,
    pub lang: String,
    /// The tools that are right; the first is the one meant, the others are as good.
    pub expect: Vec<String>,
    /// How many tasks `add_tasks` should hold.
    pub tasks: Option<usize>,
    /// The day of the first task, when the case checks it.
    pub day: Option<Day>,
    /// The reminder, when the case checks it: then no due time may be set.
    pub remind: Option<Remind>,
    /// With `remind`, the to-do: words its new title holds, the open to-do put off, or `it`.
    pub task: Option<String>,
    /// The words as transcribed, with or without "Hyper, " before them.
    pub text: String,
    /// What "this" refers to, when the command has a selection (R-17).
    pub selection: Option<String>,
}

impl Fixture {
    pub fn checks_day(&self) -> bool {
        self.day.is_some() || self.remind.is_some()
    }
}

pub fn load(path: &Path, world: &World) -> Result<Vec<Fixture>> {
    let raw =
        std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    parse_fixtures(&raw, &world.registry)
}

/// The moment a file's cases are said at (`now`), when their right answers hold only then.
pub fn said_at(path: &Path) -> Result<Option<PrimitiveDateTime>> {
    let raw =
        std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    let doc: Value = serde_json::from_str(&raw).context("commands file is not JSON")?;
    doc["now"].as_str().map(parse_now).transpose()
}

pub fn parse_fixtures(raw: &str, registry: &ToolRegistry) -> Result<Vec<Fixture>> {
    let doc: Value = serde_json::from_str(raw).context("commands file is not JSON")?;
    let list = doc["commands"]
        .as_array()
        .context("commands file has no `commands` list")?;
    list.iter()
        .map(|item| {
            let text = |key: &str| item[key].as_str().map(str::to_owned);
            let id = text("id").context("a command has no id")?;
            let expect: Vec<String> = match &item["expect"] {
                Value::String(one) => vec![one.clone()],
                Value::Array(many) => many
                    .iter()
                    .map(|v| v.as_str().map(str::to_owned))
                    .collect::<Option<_>>()
                    .with_context(|| format!("{id}: expect holds a non-string"))?,
                _ => bail!("{id}: no expect"),
            };
            if expect.is_empty() {
                bail!("{id}: expect is empty");
            }
            for tool in &expect {
                if registry.get(tool).is_none() {
                    bail!("{id}: unknown tool {tool}");
                }
            }
            let day = match text("day").as_deref() {
                None => None,
                Some("today") => Some(Day::Today),
                Some("tomorrow") => Some(Day::Tomorrow),
                Some("none") => Some(Day::None),
                Some(other) => bail!("{id}: day {other}: today, tomorrow or none"),
            };
            let remind = match text("remind").as_deref() {
                None => None,
                Some("ask") => Some(Remind::Ask),
                Some(at) => Some(Remind::At(parse_now(at).with_context(|| id.clone())?)),
            };
            Ok(Fixture {
                lang: text("lang").with_context(|| format!("{id}: no lang"))?,
                expect,
                tasks: item["tasks"].as_u64().map(|n| n as usize),
                day,
                remind,
                task: text("task"),
                text: text("text").with_context(|| format!("{id}: no text"))?,
                selection: text("selection"),
                id,
            })
        })
        .collect()
}

/// The words stage 1 sees: the router strips "Hyper" and a greeting, as for a "Hyper, …"
/// dictation, and keeps words without the name as they are, as the command key would.
pub fn command_words(text: &str) -> String {
    match route(text, true, false) {
        Route::Command { text } => text,
        _ => text.trim().to_owned(),
    }
}

/// A GitHub account, so the ticket row is offered as on the owner's Mac. Invented names.
const GITHUB_ACCOUNT: &str = "\n[[connectors.accounts]]\nconnector = \"github\"\nlabel = \"work\"\n\
default_repo = \"octo-org/rocket\"\n";

/// The app's tools, keyword table and day rules, from the default config with GitHub connected.
pub struct World {
    pub registry: ToolRegistry,
    pub table: KeywordTable,
    pub rules: DayRules,
    /// The app's deadline from release to the card, for the report.
    pub deadline_ms: u64,
}

impl World {
    pub fn new() -> Result<World> {
        let text = format!("{DEFAULT_CONFIG}{GITHUB_ACCOUNT}");
        let config = Config::parse(&text, Path::new("config.toml"))?;
        let connectors = hyperme_core::connector_settings::registry(None, &config.connectors)?;
        Ok(World {
            // As the app builds them (voice_commands.rs, work_out).
            registry: ToolRegistry::built_in()
                .with_tickets(&connectors, &config.connectors)
                .without(&config.commands.off),
            table: KeywordTable::new(&config.commands.keywords),
            rules: config.tasks.day_rules(),
            deadline_ms: config.commands.deadline_ms,
        })
    }

    /// The same with the knowledge base on, as the app adds its tool and its keywords.
    pub fn with_remember(mut self) -> World {
        let mut rows = Config::default().commands.keywords;
        rows.push(hyperme_core::knowledge::remember::keywords());
        self.table = KeywordTable::new(&rows);
        self.registry = self.registry.with_remember();
        self
    }
}

/// Stage 2's answer for a case, or its failure, and the time it took, shared by every stage 3
/// model (see the module comment).
type Routing = Mutex<HashMap<String, (Result<String, Error>, u64)>>;

/// A command model that times each request it passes on and keeps why the last one failed.
struct Timed<'a, M> {
    model: &'a M,
    ms: Mutex<Vec<u64>>,
    failed: Mutex<Option<String>>,
    routing: Option<&'a Routing>,
    /// Stage 2 was asked (set before the call, so a call cut off still counts).
    asked: std::sync::atomic::AtomicBool,
    /// Time of a shared stage 2 answer, which this model did not wait for but the app would.
    borrowed_ms: Mutex<u64>,
    /// With `--free-plan`, what spaces the requests and ends the run.
    allowance: Option<&'a Allowance>,
}

impl<'a, M> Timed<'a, M> {
    fn new(model: &'a M) -> Self {
        Timed {
            model,
            ms: Mutex::new(Vec::new()),
            failed: Mutex::new(None),
            routing: None,
            asked: std::sync::atomic::AtomicBool::new(false),
            borrowed_ms: Mutex::new(0),
            allowance: None,
        }
    }

    /// The answer to `request`, and its time: the allowance's waits are not in it.
    async fn ask<T, F>(&self, request: impl Fn() -> F) -> (Result<T, Error>, u64)
    where
        F: Future<Output = Result<T, Error>>,
    {
        if let Some(allowance) = self.allowance {
            return allowance.ask(request).await;
        }
        let start = Instant::now();
        let answer = request().await;
        (answer, start.elapsed().as_millis() as u64)
    }

    fn total(&self) -> Option<u64> {
        let ms = self.ms.lock().unwrap();
        (!ms.is_empty()).then(|| ms.iter().sum())
    }

    fn note<T>(&self, answer: &Result<T, Error>) {
        if let Err(error) = answer {
            *self.failed.lock().unwrap() = Some(failure_reason(error));
        }
    }
}

impl<M: CommandModel + Sync> CommandModel for Timed<'_, M> {
    async fn classify(&self, system: &str, user: &str) -> Result<String, Error> {
        self.asked.store(true, std::sync::atomic::Ordering::Relaxed);
        let key = format!("{system}\n{user}");
        if let Some((answer, ms)) = self
            .routing
            .and_then(|routing| routing.lock().unwrap().get(&key).cloned())
        {
            // Every row pays stage 2's time and gets its answer or its failure, as if asked.
            self.ms.lock().unwrap().push(ms);
            *self.borrowed_ms.lock().unwrap() += ms;
            self.note(&answer);
            return answer;
        }
        let model = self.model;
        let (answer, ms) = self.ask(|| model.classify(system, user)).await;
        self.ms.lock().unwrap().push(ms);
        self.note(&answer);
        if let Some(routing) = self.routing {
            routing.lock().unwrap().insert(key, (answer.clone(), ms));
        }
        answer
    }

    async fn call_tool(
        &self,
        system: &str,
        user: &str,
        tools: &[&Tool],
    ) -> Result<ModelAnswer, Error> {
        let model = self.model;
        let (answer, ms) = self.ask(|| model.call_tool(system, user, tools)).await;
        self.ms.lock().unwrap().push(ms);
        self.note(&answer);
        answer
    }
}

/// How a case came out, worst last but one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Right,
    /// The right tool with the wrong number of tasks.
    WrongCount,
    /// The right tool on the wrong day, or a day the card shows twice (words and model disagree);
    /// for a reminder, another time or another to-do.
    WrongDay,
    WrongTool,
    /// A real command pasted as dictation: the worst miss.
    Dictation,
    /// The call was refused against the schema after its one retry.
    Invalid,
    /// The provider failed.
    Failed,
    /// Over the bench's own limit (a minute), not the app's deadline.
    TooLong,
}

impl Verdict {
    /// The verdicts on an answer. The others are the provider's failures.
    const ANSWERED: [Verdict; 6] = [
        Verdict::Right,
        Verdict::WrongCount,
        Verdict::WrongDay,
        Verdict::WrongTool,
        Verdict::Dictation,
        Verdict::Invalid,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Verdict::Right => "right",
            Verdict::WrongCount => "wrong count",
            Verdict::WrongDay => "wrong day",
            Verdict::WrongTool => "wrong tool",
            Verdict::Dictation => "pasted as dictation",
            Verdict::Invalid => "invalid call",
            Verdict::Failed => "failed",
            Verdict::TooLong => "too long",
        }
    }

    /// The tool was right, whatever its fields.
    fn right_tool(self) -> bool {
        matches!(
            self,
            Verdict::Right | Verdict::WrongCount | Verdict::WrongDay
        )
    }
}

/// A case's verdict and the tool the app would run (`-` for none).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Scored {
    pub verdict: Verdict,
    pub tool: String,
    /// Whether its day was right, when the case checks a day and the tool was right.
    pub day_right: Option<bool>,
}

/// The date the app would keep for the first task, as ISO `YYYY-MM-DD`: `Ok(None)` for no
/// date, `Err(())` when the words and the model disagree and the card shows both (R-11).
fn first_day(dates: &[CheckedDate]) -> Result<Option<String>, ()> {
    let first = dates
        .iter()
        .find(|d| d.field.starts_with("/tasks/0/") || !d.field.starts_with("/tasks/"));
    match first.map(|d| &d.check) {
        None => Ok(None),
        Some(DateCheck::Disagree { .. }) => Err(()),
        Some(
            DateCheck::Agree(value) | DateCheck::ModelOnly(value) | DateCheck::WordsOnly(value),
        ) => Ok(Some(value.chars().take(10).collect())),
    }
}

/// Why stage 3 refused, after its one retry, by the refusal's kind: a rerun shows the cause of
/// each invalid case (issue #636).
fn refused(refusal: &Refusal) -> String {
    let kind = match refusal {
        Refusal::NoCall => "NoCall",
        Refusal::SeveralCalls(_) => "SeveralCalls",
        Refusal::UnknownTool(_) => "UnknownTool",
        Refusal::NotOffered(_) => "NotOffered",
        Refusal::InvalidFields { .. } => "InvalidFields",
        Refusal::Malformed => "Malformed",
    };
    format!("stage 3: refused twice, {kind}: {refusal}")
}

fn iso(date: Date) -> String {
    format!(
        "{:04}-{:02}-{:02}",
        date.year(),
        u8::from(date.month()),
        date.day()
    )
}

/// The clock of a case's reminders: its `now` read as UTC, so a run scores the same anywhere.
struct CaseClock;

impl Zone for CaseClock {
    fn offset_at(&self, _at: UtcDateTime) -> UtcOffset {
        UtcOffset::UTC
    }
}

/// What the app would do with a task call, on a list of two to-dos: the case's own (1) and
/// another (2), which "it" means unless the case is about "it". `None` when it would do nothing.
fn planned(
    fixture: &Fixture,
    call: &ValidCall<'_>,
    dates: &[CheckedDate],
    context: &Context,
) -> Option<Plan> {
    let today = context.today();
    let (title, it) = match fixture.task.as_deref() {
        None | Some("it") => ("Order the lamp", 1),
        Some(title) => (title, 2),
    };
    let open = [
        Task::new(1, title, 0, today),
        Task::new(2, "Feed the cat", 0, today),
    ];
    let heard = Heard {
        said: &command_words(&fixture.text),
        now: UtcDateTime::new(context.now.date(), context.now.time()),
        zone: &CaseClock,
        rules: &context.rules,
        it: &[it],
        // A case's day is checked as the model gave it, the same with `remember` or without.
        remember: false,
    };
    task_actions::plan(call, dates, &open, &heard).ok()
}

/// The day a plan's first reminder is on.
fn reminder_day(plan: &Plan) -> Option<Date> {
    let reminder = match &plan.change {
        Change::Add(tasks) => tasks.first()?.remind,
        Change::Update { update, .. } => update.remind.flatten(),
        Change::Finish { .. } => None,
    };
    Some(reminder?.local_in(&CaseClock).date())
}

/// Whether a plan puts off the case's to-do, and only that, to `want`, with no due time.
fn reminds(plan: &Plan, want: Remind, fixture: &Fixture) -> bool {
    let (reminder, due, right_task) = match &plan.change {
        Change::Add(tasks) => {
            let [task] = tasks.as_slice() else {
                return false;
            };
            let title = task.title.to_lowercase();
            let named = fixture.task.as_ref();
            let right = named.is_none_or(|name| title.contains(&name.to_lowercase()));
            (task.remind, task.due, right)
        }
        Change::Update { task, update, .. } => (
            update.remind.flatten(),
            update.due.flatten(),
            *task == Pick::Task(1),
        ),
        Change::Finish { .. } => return false,
    };
    let asks = plan
        .questions
        .iter()
        .any(|q| matches!(q, Question::When { .. }));
    let right_time = match want {
        Remind::Ask => asks,
        Remind::At(at) => reminder.is_some_and(|r| r.local_in(&CaseClock) == at),
    };
    right_task && due.is_none() && right_time
}

/// Scores what the stages made of a case said in `context`.
pub fn score(fixture: &Fixture, understood: &Understood<'_>, context: &Context) -> Scored {
    let today = context.today();
    let (tool, call) = match understood {
        Understood::Call { call, dates, .. } => (call.tool.name.clone(), Some((call, dates))),
        Understood::Paste => ("just_dictation".to_owned(), None),
        Understood::Refused(_) => return scored(Verdict::Invalid, "-"),
        Understood::Failed(_) => return scored(Verdict::Failed, "-"),
        Understood::TooLong => return scored(Verdict::TooLong, "-"),
    };
    if !fixture.expect.contains(&tool) {
        let verdict = if tool == "just_dictation" {
            Verdict::Dictation
        } else {
            Verdict::WrongTool
        };
        return scored(verdict, &tool);
    }
    let Some((call, dates)) = call else {
        return scored(Verdict::Right, &tool);
    };
    let count_right = fixture.tasks.is_none_or(|n| {
        tool != "add_tasks" || call.arguments["tasks"].as_array().map_or(0, Vec::len) == n
    });
    let plan = planned(fixture, call, dates, context);
    let remind_right = fixture.remind.map(|want| {
        plan.as_ref()
            .is_some_and(|plan| reminds(plan, want, fixture))
    });
    let day_right = remind_right.or(fixture.day.map(|day| {
        let want = match day {
            Day::Today => Some(iso(today)),
            Day::Tomorrow => today.next_day().map(iso),
            Day::None => None,
        };
        // "Remind me tomorrow" is a reminder, with no day or due time beside it.
        first_day(dates).map(|day| day.or(plan.as_ref().and_then(reminder_day).map(iso)))
            == Ok(want)
    }));
    let verdict = if day_right == Some(false) {
        Verdict::WrongDay
    } else if !count_right {
        Verdict::WrongCount
    } else {
        Verdict::Right
    };
    Scored {
        verdict,
        tool,
        day_right,
    }
}

fn scored(verdict: Verdict, tool: &str) -> Scored {
    Scored {
        verdict,
        tool: tool.to_owned(),
        day_right: None,
    }
}

/// Reads `date "+%Y-%m-%d %H:%M"`.
pub fn parse_now(text: &str) -> Result<PrimitiveDateTime> {
    let bad = || format!("{text}: expected YYYY-MM-DD HH:MM");
    let (date, clock) = text.trim().split_once(' ').with_context(bad)?;
    let n = |s: &str| s.parse::<u16>().with_context(bad);
    let mut d = date.split('-');
    let mut c = clock.split(':');
    let (Some(y), Some(m), Some(day), Some(h), Some(min)) =
        (d.next(), d.next(), d.next(), c.next(), c.next())
    else {
        bail!(bad());
    };
    let date = Date::from_calendar_date(
        i32::from(n(y)?),
        Month::try_from(n(m)? as u8)?,
        n(day)? as u8,
    )?;
    Ok(PrimitiveDateTime::new(
        date,
        Time::from_hms(n(h)? as u8, n(min)? as u8, 0)?,
    ))
}

/// One case under one stage 3 model.
struct Outcome {
    lang: String,
    scored: Scored,
    /// Why it missed, when the reason is not the answer itself: the stage and the provider's
    /// failure, an invalid call, or the bench's own limit.
    reason: Option<String>,
    /// The tokens of stage 3's answers, its retry included.
    tokens: TokenUsage,
    /// Stage 3's requests, a retry included; `None` when stage 3 was not asked.
    fields_ms: Option<u64>,
    /// The classifier's time, when this model's run asked it.
    classifier_ms: Option<u64>,
    /// Stage 1 left the case to the classifier.
    by_classifier: bool,
    /// Stages 1 to 3, the whole of `understand`.
    total_ms: u64,
    checks_day: bool,
}

/// A run on a free plan: its allowance, and the file its answers are kept in, so that another
/// start goes on from there.
#[derive(Clone, Copy)]
pub struct Free<'a> {
    pub allowance: &'a Allowance,
    pub kept: &'a Path,
}

/// What a run gives.
pub struct Ran {
    /// The report, in markdown.
    pub report: String,
    /// Cases with no answer yet, on a free plan.
    pub left: usize,
    /// The ids of the cases that were not right.
    pub missed: Vec<String>,
}

pub struct Options<'a> {
    pub world: &'a World,
    pub fixtures: &'a [Fixture],
    pub classifier: &'a (String, StageModel),
    pub fields: &'a [Candidate],
    /// Rows left out for want of a key, named in the report.
    pub skipped: &'a [String],
    /// `prices.json`, for models the catalogue does not price.
    pub prices: &'a Value,
    pub runs: u32,
    pub pace: Duration,
    /// With `--free-plan`.
    pub free: Option<Free<'a>>,
    /// The 0.1 speech times, release to final transcript, to add for release to card.
    pub stt_ms: &'a [u64],
    pub now: PrimitiveDateTime,
    pub time_zone: String,
    pub app: String,
    pub dictionary: String,
}

/// Runs one case through the app's stages with one stage 3 model. `routing` holds stage 2's
/// answer for this case once a model has had it.
async fn one(
    world: &World,
    classifier: &StageModel,
    fields: &StageModel,
    context: &Context,
    fixture: &Fixture,
    routing: &Routing,
    allowance: Option<&Allowance>,
) -> Outcome {
    let mut classifier = Timed::new(classifier);
    classifier.routing = Some(routing);
    classifier.allowance = allowance;
    let mut fields = Timed::new(fields);
    fields.allowance = allowance;
    let before = fields.model.usage();
    let stages = Stages {
        registry: &world.registry,
        table: &world.table,
        classifier: &classifier,
        fields: &fields,
        fallback: None,
        joined: None,
        // Long enough to score a slow model; the app's own deadline is counted in the report.
        // With an allowance each request has its own minute, and the waits are long.
        deadline: Duration::from_secs(if allowance.is_some() { 30 * 60 } else { 60 }),
    };
    let mut context = context.clone();
    context.selection = fixture.selection.clone();
    let start = Instant::now();
    let understood = stages
        .understand(&command_words(&fixture.text), &context)
        .await;
    let total_ms = match allowance {
        Some(_) => classifier.total().unwrap_or(0) + fields.total().unwrap_or(0),
        None => start.elapsed().as_millis() as u64 + *classifier.borrowed_ms.lock().unwrap(),
    };
    let after = fields.model.usage();
    let reason = match &understood {
        Understood::Failed(_) => {
            let stage2 = classifier.failed.lock().unwrap().clone();
            let stage3 = fields.failed.lock().unwrap().clone();
            Some(match (stage2, stage3) {
                (Some(why), None) => format!("stage 2: {why}"),
                (_, Some(why)) => format!("stage 3: {why}"),
                (None, None) => "failed".to_owned(),
            })
        }
        Understood::Refused(refusal) => Some(refused(refusal)),
        Understood::TooLong => Some("over the bench's 60 s".to_owned()),
        _ => None,
    };
    Outcome {
        lang: fixture.lang.clone(),
        scored: score(fixture, &understood, &context),
        reason,
        tokens: TokenUsage {
            input: after.input - before.input,
            output: after.output - before.output,
        },
        fields_ms: fields.total(),
        classifier_ms: classifier.total(),
        by_classifier: classifier.asked.load(std::sync::atomic::Ordering::Relaxed),
        total_ms,
        checks_day: fixture.checks_day(),
    }
}

impl Outcome {
    /// As a line of the file a free run keeps: numbers, a verdict and a tool, never the words.
    fn kept(&self, id: &str, run: u32) -> Value {
        json!({
            "id": id, "run": run, "lang": self.lang, "verdict": self.scored.verdict.name(),
            "tool": self.scored.tool, "day_right": self.scored.day_right, "reason": self.reason,
            "input": self.tokens.input, "output": self.tokens.output, "fields_ms": self.fields_ms,
            "classifier_ms": self.classifier_ms, "by_classifier": self.by_classifier,
            "total_ms": self.total_ms, "checks_day": self.checks_day,
        })
    }

    fn from_kept(line: &Value) -> Option<((String, u32), Outcome)> {
        let text = |key: &str| line[key].as_str().map(str::to_owned);
        let verdict = Verdict::ANSWERED
            .into_iter()
            .find(|v| line["verdict"] == v.name())?;
        let outcome = Outcome {
            lang: text("lang")?,
            scored: Scored {
                verdict,
                tool: text("tool")?,
                day_right: line["day_right"].as_bool(),
            },
            reason: text("reason"),
            tokens: TokenUsage {
                input: line["input"].as_u64()?,
                output: line["output"].as_u64()?,
            },
            fields_ms: line["fields_ms"].as_u64(),
            classifier_ms: line["classifier_ms"].as_u64(),
            by_classifier: line["by_classifier"].as_bool()?,
            total_ms: line["total_ms"].as_u64()?,
            checks_day: line["checks_day"].as_bool()?,
        };
        Some(((text("id")?, line["run"].as_u64()? as u32), outcome))
    }
}

/// The answers a free run kept, by case and run; none when it has not started. A line cut short,
/// by a run stopped while it wrote, is skipped: its case is asked again.
fn load_kept(path: &Path) -> Result<HashMap<(String, u32), Outcome>> {
    if !path.exists() {
        return Ok(HashMap::new());
    }
    let raw =
        std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    Ok(raw
        .lines()
        .filter_map(|line| Outcome::from_kept(&serde_json::from_str::<Value>(line).ok()?))
        .collect())
}

fn keep(path: &Path, id: &str, run: u32, outcome: &Outcome) -> Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    }
    let mut file = std::fs::File::options()
        .create(true)
        .append(true)
        .open(path)
        .with_context(|| format!("opening {}", path.display()))?;
    // One write, and on a line of its own even after one that was cut short.
    let line = format!("\n{}\n", outcome.kept(id, run));
    file.write_all(line.as_bytes())
        .with_context(|| format!("writing {}", path.display()))
}

/// The calls a free run still has to make for `fixtures`, before any invalid answer asked again:
/// one for the fields, and one to the classifier when no keyword decides.
pub fn calls_left(world: &World, fixtures: &[Fixture], kept: &Path) -> Result<usize> {
    let kept = load_kept(kept)?;
    Ok(fixtures
        .iter()
        .filter(|f| !kept.contains_key(&(f.id.clone(), 1)))
        .map(|f| 1 + usize::from(routed(world, f)))
        .sum())
}

/// The case file at `path` with only the cases `ids`.
pub fn only(path: &Path, ids: &[String]) -> Result<String> {
    let raw =
        std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    let mut doc: Value = serde_json::from_str(&raw).context("commands file is not JSON")?;
    if let Some(cases) = doc["commands"].as_array_mut() {
        cases.retain(|case| ids.iter().any(|id| case["id"] == id.as_str()));
    }
    Ok(serde_json::to_string_pretty(&doc)?)
}

/// Runs the bench. On a free plan it asks only the cases with no answer kept, and none once the
/// allowance is over; a case cut short is asked whole in the next start.
pub async fn run(opts: Options<'_>) -> Result<Ran> {
    let mut kept = match opts.free {
        Some(free) => load_kept(free.kept)?,
        None => HashMap::new(),
    };
    let allowance = opts.free.map(|free| free.allowance);
    let over = || allowance.is_some_and(|a| a.over().is_some());
    let mut left = 0;
    let (_, classifier) = opts.classifier;
    classifier
        .warm()
        .await
        .map_err(|e| anyhow!("warming the classifier: {}", e.message))?;
    for c in opts.fields {
        c.model
            .warm()
            .await
            .map_err(|e| anyhow!("warming {}: {}", c.label, e.message))?;
    }
    let context = Context {
        now: opts.now,
        rules: opts.world.rules,
        time_zone: opts.time_zone.clone(),
        app: Some(opts.app.clone()),
        dictionary: opts.dictionary.clone(),
        selection: None,
    };
    let mut outcomes: Vec<Vec<(String, u32, Outcome)>> =
        opts.fields.iter().map(|_| Vec::new()).collect();
    for run in 1..=opts.runs {
        for fixture in opts.fixtures {
            let routing: Routing = Mutex::new(HashMap::new());
            for (c, out) in opts.fields.iter().zip(outcomes.iter_mut()) {
                if let Some(outcome) = kept.remove(&(fixture.id.clone(), run)) {
                    out.push((fixture.id.clone(), run, outcome));
                    continue;
                }
                if over() {
                    left += 1;
                    continue;
                }
                let outcome = one(
                    opts.world, classifier, &c.model, &context, fixture, &routing, allowance,
                )
                .await;
                if over() {
                    left += 1;
                    continue;
                }
                if let Some(free) = opts.free {
                    if Verdict::ANSWERED.contains(&outcome.scored.verdict) {
                        keep(free.kept, &fixture.id, run, &outcome)?;
                    } else {
                        left += 1;
                    }
                }
                // Ids, verdicts, reasons and times only: never the words or the fields.
                println!(
                    "{:<12} run {run}  {:<44} {:<20} {:<16} {:>5} ms  {}",
                    fixture.id,
                    c.label,
                    outcome.scored.verdict.name(),
                    outcome.scored.tool,
                    outcome.total_ms,
                    outcome.reason.as_deref().unwrap_or("")
                );
                out.push((fixture.id.clone(), run, outcome));
            }
            tokio::time::sleep(opts.pace).await;
        }
    }
    let missed = outcomes
        .iter()
        .flatten()
        .filter(|(_, _, o)| o.scored.verdict != Verdict::Right)
        .map(|(id, _, _)| id.clone())
        .collect();
    Ok(Ran {
        report: markdown(&opts, &outcomes),
        left,
        missed,
    })
}

/// p50 / p90 by nearest rank, or a dash when there are no values.
fn p50_p90(values: &[u64]) -> String {
    match (median(values), percentile(values, 90)) {
        (Some(p50), Some(p90)) => format!("{p50} / {p90}"),
        _ => "-".to_owned(),
    }
}

/// Every sum of one value from `a` and one from `b`: the distribution of a sum of two
/// independent stages, for release to card.
pub fn sums(a: &[u64], b: &[u64]) -> Vec<u64> {
    a.iter()
        .flat_map(|x| b.iter().map(move |y| x + y))
        .collect()
}

fn markdown(opts: &Options<'_>, outcomes: &[Vec<(String, u32, Outcome)>]) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "Cases: {}, runs: {}. Stage 2: {}, asked once per case and run; every stage 3 model \
gets its answer. Times in ms, p50 / p90 by nearest rank. The app's deadline from release to the \
card is {} ms.\n\n",
        opts.fixtures.len(),
        opts.runs,
        opts.classifier.0,
        opts.world.deadline_ms
    ));
    for line in opts.skipped {
        out.push_str(&format!("Not run: {line}.\n\n"));
    }
    out.push_str(
        "| Stage 3 model | n | Right | Right tool | Right day | Wrong tool | Pasted as dictation \
| Invalid | Failed | Stage 3 | Stages 1 to 3 | Over deadline | USD per 1,000 commands |\n\
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |\n",
    );
    for (c, cases) in opts.fields.iter().zip(outcomes) {
        let n = cases.len();
        let count = |f: &dyn Fn(&Outcome) -> bool| cases.iter().filter(|(_, _, o)| f(o)).count();
        let is = |v: Verdict| count(&|o| o.scored.verdict == v);
        let fields_ms: Vec<u64> = cases.iter().filter_map(|(_, _, o)| o.fields_ms).collect();
        let total_ms: Vec<u64> = cases.iter().map(|(_, _, o)| o.total_ms).collect();
        // A deadline counts from key release, so add the speech time when it is given.
        let speech = opts.stt_ms.iter().copied().max().unwrap_or(0);
        let price = price(&c.provider, c.model.model(), opts.prices);
        out.push_str(&format!(
            "| {} | {n} | {} | {} | {}/{} | {} | {} | {} | {} | {} | {} | {} | {} |\n",
            c.label,
            is(Verdict::Right),
            count(&|o| o.scored.verdict.right_tool()),
            count(&|o| o.scored.day_right == Some(true)),
            count(&|o| o.checks_day),
            is(Verdict::WrongTool),
            is(Verdict::Dictation),
            is(Verdict::Invalid),
            is(Verdict::Failed) + is(Verdict::TooLong),
            p50_p90(&fields_ms),
            p50_p90(&total_ms),
            count(&|o| o.total_ms + speech > opts.world.deadline_ms),
            per_thousand(cases, price.as_ref()),
        ));
    }
    out.push_str(
        "\nRight: the right tool, task count and day. Right day counts the cases that check a \
day. Pasted as dictation: a real command the app would paste, the worst miss. Over deadline \
adds the slowest speech time given with --stt-ms, if any. Stage 2's time counts in every row, \
asked or shared. USD per 1,000 commands: stage 3's tokens on the cases it answered (a retry \
included, stage 2 not), at the list prices below; an upper bound, since cached input tokens \
cost less and are priced in full here.\n",
    );

    out.push_str(
        "\n| Stage 3 model | Answered | Tokens in / out per command | Failures by reason | Price per million in / out | Price source |\n\
| --- | --- | --- | --- | --- | --- |\n",
    );
    for (c, cases) in opts.fields.iter().zip(outcomes) {
        let answered = answered(cases);
        let n = answered.len().max(1) as u64;
        let input: u64 = answered.iter().map(|o| o.tokens.input).sum();
        let output: u64 = answered.iter().map(|o| o.tokens.output).sum();
        let price = price(&c.provider, c.model.model(), opts.prices);
        let (rates, source) = match &price {
            Some(p) => (format!("{} / {}", p.input, p.output), p.source.clone()),
            None => (
                "-".to_owned(),
                format!(
                    "none: add {}:{} to prices.json",
                    c.provider,
                    c.model.model()
                ),
            ),
        };
        out.push_str(&format!(
            "| {} | {}/{} | {} / {} | {} | {rates} | {source} |\n",
            c.label,
            answered.len(),
            cases.len(),
            input / n,
            output / n,
            reasons(cases),
        ));
    }

    out.push_str("\n| Stage 3 model | Right in English | Right in Spanish | Stage 2 asked | Stage 2 |\n| --- | --- | --- | --- | --- |\n");
    for (c, cases) in opts.fields.iter().zip(outcomes) {
        let lang = |l: &str| {
            let all = cases.iter().filter(|(_, _, o)| o.lang == l);
            let right = all
                .clone()
                .filter(|(_, _, o)| o.scored.verdict == Verdict::Right)
                .count();
            format!("{right}/{}", all.count())
        };
        let class: Vec<u64> = cases
            .iter()
            .filter_map(|(_, _, o)| o.classifier_ms)
            .collect();
        out.push_str(&format!(
            "| {} | {} | {} | {} | {} |\n",
            c.label,
            lang("en"),
            lang("es"),
            cases.iter().filter(|(_, _, o)| o.by_classifier).count(),
            p50_p90(&class)
        ));
    }

    if !opts.stt_ms.is_empty() {
        out.push_str(&format!(
            "\nRelease to card, with the 0.1 speech time ({} values, {}):\n\n\
| Stage 3 model | p50 / p90 |\n| --- | --- |\n",
            opts.stt_ms.len(),
            p50_p90(opts.stt_ms)
        ));
        for (c, cases) in opts.fields.iter().zip(outcomes) {
            let total_ms: Vec<u64> = cases.iter().map(|(_, _, o)| o.total_ms).collect();
            out.push_str(&format!(
                "| {} | {} |\n",
                c.label,
                p50_p90(&sums(opts.stt_ms, &total_ms))
            ));
        }
    }

    for (c, cases) in opts.fields.iter().zip(outcomes) {
        let misses: Vec<&(String, u32, Outcome)> = cases
            .iter()
            .filter(|(_, _, o)| o.scored.verdict != Verdict::Right)
            .collect();
        if misses.is_empty() {
            continue;
        }
        out.push_str(&format!("\nMisses of {}:\n\n", c.label));
        for (id, run, o) in misses {
            let by = if o.by_classifier {
                "classifier"
            } else {
                "keywords"
            };
            let why = o
                .reason
                .as_deref()
                .map(|r| format!(", {r}"))
                .unwrap_or_default();
            out.push_str(&format!(
                "- {id} (run {run}): {}, tool {}, routed by {by}{why}\n",
                o.scored.verdict.name(),
                o.scored.tool
            ));
        }
    }
    out
}

/// The cases stage 3 answered: a failure that reported no tokens would make a rate-limited row
/// look cheaper.
fn answered(cases: &[(String, u32, Outcome)]) -> Vec<&Outcome> {
    cases
        .iter()
        .map(|(_, _, o)| o)
        .filter(|o| o.tokens != TokenUsage::default())
        .collect()
}

/// USD per 1,000 commands over the answered cases, or a dash without a price or an answer.
fn per_thousand(cases: &[(String, u32, Outcome)], price: Option<&Price>) -> String {
    let answered = answered(cases);
    match price {
        Some(price) if !answered.is_empty() => {
            let total: f64 = answered.iter().map(|o| price.of(o.tokens)).sum();
            format!("{:.3}", total / answered.len() as f64 * 1000.0)
        }
        _ => "-".to_owned(),
    }
}

/// The misses with a reason, counted by reason: "stage 2: rate limit (HTTP 429) ×4".
fn reasons(cases: &[(String, u32, Outcome)]) -> String {
    let mut counted: Vec<(&str, usize)> = Vec::new();
    for reason in cases.iter().filter_map(|(_, _, o)| o.reason.as_deref()) {
        match counted.iter_mut().find(|(r, _)| *r == reason) {
            Some((_, n)) => *n += 1,
            None => counted.push((reason, 1)),
        }
    }
    if counted.is_empty() {
        return "none".to_owned();
    }
    counted
        .iter()
        .map(|(r, n)| format!("{r} ×{n}"))
        .collect::<Vec<_>>()
        .join("; ")
}

/// The header of the results file: date, machine, network, commit.
pub fn header() -> Result<String> {
    let (date, clock) = report::today()?;
    Ok(format!(
        "# Command models, {date}\n\n| Item | Value |\n| --- | --- |\n| Date | {date}, {clock} |\n\
| Machine | {} |\n| Network | {} |\n| Commit | {} |\n\n",
        report::machine(),
        report::network_interface(),
        report::commit()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testserver;
    use hyperme_core::commands::remind::{self, NoReminder};

    fn world() -> World {
        World::new().unwrap()
    }

    fn fixtures() -> Vec<Fixture> {
        load(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("commands.json"),
            &world(),
        )
        .unwrap()
    }

    /// Saturday 5 December 2026, 10:00: the task list's day is the date.
    fn context() -> Context {
        Context {
            now: parse_now("2026-12-05 10:00").unwrap(),
            rules: world().rules,
            time_zone: "Europe/Madrid".to_owned(),
            app: Some("Slack".to_owned()),
            dictionary: String::new(),
            selection: None,
        }
    }

    // Issue #636, i9: a refusal is reported by its kind, not as "invalid call, twice".
    #[test]
    fn a_refusal_names_its_kind() {
        let cases = [
            (Refusal::NoCall, "NoCall"),
            (Refusal::SeveralCalls(2), "SeveralCalls"),
            (Refusal::UnknownTool("fly".to_owned()), "UnknownTool"),
            (Refusal::NotOffered("answer".to_owned()), "NotOffered"),
            (
                Refusal::InvalidFields {
                    tool: "add_tasks".to_owned(),
                    errors: vec!["tasks is required".to_owned()],
                },
                "InvalidFields",
            ),
            (Refusal::Malformed, "Malformed"),
        ];
        for (refusal, kind) in cases {
            let why = refused(&refusal);
            assert!(why.contains(&format!(", {kind}: ")), "{why}");
            assert!(why.ends_with(&refusal.to_string()), "{why}");
        }
    }

    // AC-15: the cases cover each built-in tool in both languages, chains, and days.
    #[test]
    fn cases_cover_each_tool_in_both_languages() {
        let fixtures = fixtures();
        for tool in [
            "add_tasks",
            "update_task",
            "finish_task",
            "answer",
            "create_ticket",
            "just_dictation",
        ] {
            for lang in ["en", "es"] {
                assert!(
                    fixtures
                        .iter()
                        .any(|f| f.expect[0] == tool && f.lang == lang),
                    "no {lang} case for {tool}"
                );
            }
        }
        assert!(
            fixtures.iter().any(|f| f.tasks.unwrap_or(0) > 2),
            "no chain"
        );
        for day in [Day::Today, Day::Tomorrow, Day::None] {
            assert!(fixtures.iter().any(|f| f.day == Some(day)), "{day:?}");
        }
        let mut ids: Vec<&str> = fixtures.iter().map(|f| f.id.as_str()).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), fixtures.len(), "an id is used twice");
    }

    // The miss of 5 December 2026 is a case: "Hyper, add a task to check the mark today" was
    // pasted as dictation twice, with stage 1 offering four tools.
    #[test]
    fn the_missed_command_is_a_case_and_stage_1_offers_four_tools() {
        let world = world();
        let case = fixtures()
            .into_iter()
            .find(|f| f.text == "Hyper, add a task to check the mark today")
            .unwrap();
        assert_eq!(case.day, Some(Day::Today));
        let words = command_words(&case.text);
        assert_eq!(words, "add a task to check the mark today");
        match world.table.stage1(&world.registry, &words) {
            hyperme_core::commands::keywords::Stage1::Hit { tools, .. } => assert_eq!(
                tools,
                ["add_tasks", "update_task", "finish_task", "just_dictation"]
            ),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_case_must_name_known_tools_and_days() {
        let registry = world().registry;
        let case = |extra: &str| {
            format!(r#"{{"commands": [{{"id": "x", "lang": "en", "text": "t", {extra}}}]}}"#)
        };
        assert!(parse_fixtures(&case(r#""expect": "delete_all""#), &registry).is_err());
        assert!(parse_fixtures(&case(r#""expect": []"#), &registry).is_err());
        assert!(
            parse_fixtures(
                &case(r#""expect": "add_tasks", "day": "friday""#),
                &registry
            )
            .is_err()
        );
        let ok = parse_fixtures(
            &case(r#""expect": ["today", "answer"], "day": "none""#),
            &registry,
        )
        .unwrap();
        assert_eq!(ok[0].expect, ["today", "answer"]);
        assert_eq!(ok[0].day, Some(Day::None));
    }

    #[test]
    fn spec_splits_model_and_effort() {
        assert_eq!(
            parse_spec("groq:openai/gpt-oss-20b:low").unwrap(),
            ("groq", "openai/gpt-oss-20b", Some("low"))
        );
        assert_eq!(
            parse_spec("openai:gpt-6-luna:off").unwrap(),
            ("openai", "gpt-6-luna", None)
        );
        assert_eq!(
            parse_spec("openai:gpt-6-luna").unwrap(),
            ("openai", "gpt-6-luna", None)
        );
        assert!(parse_spec("nowhere:m").is_err());
    }

    /// Owner's rule of 24 December 2026: a closed model is refused on OpenRouter only, in
    /// every form a setup is written, and the error names its own API.
    #[test]
    fn a_closed_model_on_openrouter_is_refused() {
        let check = |spec: &str| check_openrouter_specs([spec]);
        for spec in [
            "openrouter:anthropic/claude-haiku-5.5:low",
            "joined:openrouter:anthropic/claude-haiku-5.5:low",
            "sep:openrouter:anthropic/claude-haiku-5.5+openrouter:qwen/qwen4-35b-a3b",
            "sep:same+openrouter:anthropic/claude-haiku-5.5",
        ] {
            let error = check(spec).unwrap_err().to_string();
            assert!(error.contains("Anthropic's own API"), "{spec}: {error}");
        }
        for spec in [
            "joined:openrouter:z-ai/glm-5.3-flash:low",
            "sep:same+anthropic-messages:claude-haiku-5-5:low",
            "openai-decisions:gpt-6-luna",
        ] {
            assert!(check(spec).is_ok(), "{spec}");
        }
        assert!(parse_spec("openrouter:openai/gpt-6-luna:none").is_err());
    }

    #[test]
    fn now_reads_the_date_command() {
        let now = parse_now("2026-12-05 09:07\n").unwrap();
        assert_eq!(iso(now.date()), "2026-12-05");
        assert_eq!((now.hour(), now.minute()), (9, 7));
        assert!(parse_now("tomorrow").is_err());
    }

    fn tool_answer(name: &str, arguments: &str) -> String {
        let body = json!({"choices": [{"message": {"tool_calls": [
            {"type": "function", "function": {"name": name, "arguments": arguments}}
        ]}}]});
        testserver::ok("application/json", &body.to_string())
    }

    /// One case through the app's stages against the loopback server, which answers stage 3
    /// with `answers` in turn. Returns the score and the raw requests.
    async fn through_stages(
        text: &str,
        day: Option<Day>,
        answers: Vec<String>,
    ) -> (Scored, Vec<String>) {
        let (base, handle) = testserver::serve(answers).await;
        let model = StageModel::new(
            AnyModel::Chat(OpenAiChat::new("openai", &base, "gpt-6-luna", "test-key").unwrap()),
            ReasoningWire::Effort("none".to_owned()),
        );
        let fixture = Fixture {
            id: "t".to_owned(),
            lang: "en".to_owned(),
            expect: vec!["add_tasks".to_owned()],
            tasks: Some(1),
            day,
            remind: None,
            task: None,
            text: text.to_owned(),
            selection: None,
        };
        let fields = StageModel::new(
            AnyModel::Chat(OpenAiChat::new("openai", &base, "gpt-6-luna", "test-key").unwrap()),
            ReasoningWire::Effort("none".to_owned()),
        );
        let routing: Routing = Mutex::new(HashMap::new());
        let outcome = one(
            &world(),
            &model,
            &fields,
            &context(),
            &fixture,
            &routing,
            None,
        )
        .await;
        assert!(outcome.classifier_ms.is_none(), "stage 1 decides");
        assert!(!outcome.by_classifier);
        assert!(outcome.fields_ms.is_some());
        (outcome.scored, handle.await.unwrap())
    }

    /// AC-26 (specs/1291-alerts): 20 phrases per language, each with a time that some of its own
    /// words give at the file's moment, or "later" words that ask.
    #[test]
    fn the_reminder_phrases_can_be_read_as_they_expect() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("remind.json");
        let world = world();
        let fixtures = load(&path, &world).unwrap();
        let now = said_at(&path).unwrap().unwrap();
        let now = UtcDateTime::new(now.date(), now.time());
        for lang in ["en", "es"] {
            assert_eq!(fixtures.iter().filter(|f| f.lang == lang).count(), 20);
        }
        for fixture in &fixtures {
            assert!(fixture.task.is_some(), "{} names no to-do", fixture.id);
            let said = command_words(&fixture.text);
            let words: Vec<&str> = said.split_whitespace().collect();
            let read = (0..words.len())
                .flat_map(|from| (from + 1..=words.len()).map(move |to| (from, to)))
                .map(|(from, to)| {
                    remind::read(&words[from..to].join(" "), now, &CaseClock, &world.rules)
                })
                .any(|read| match (fixture.remind.unwrap(), read) {
                    (Remind::At(at), Ok(reminder)) => reminder.local_in(&CaseClock) == at,
                    (Remind::Ask, Err(NoReminder::Open)) => true,
                    _ => false,
                });
            assert!(read, "{}: no words of it give its time", fixture.id);
        }
    }

    /// AC-26: a reminder is right with its time, its to-do and no due time, and a case that
    /// checks a day finds it in the reminder.
    #[tokio::test]
    async fn a_reminder_is_scored_by_its_time_and_its_to_do() {
        let call = |title: &str| {
            let arguments = json!({"tasks": [{"title": title, "remind": "tomorrow at 10",
                "remind_iso": "2026-12-06T10:00:00"}]});
            tool_answer("add_tasks", &arguments.to_string())
        };
        let text = "Hyper, remind me to call Ana tomorrow at 10";
        let (scored, _) = through_stages(text, Some(Day::Tomorrow), vec![call("Call Ana")]).await;
        assert_eq!(scored.verdict, Verdict::Right);

        let at = |hour| Remind::At(parse_now(&format!("2026-12-06 {hour}")).unwrap());
        for (remind, title, verdict) in [
            (at("10:00"), "Call Ana", Verdict::Right),
            (at("09:00"), "Call Ana", Verdict::WrongDay),
            (at("10:00"), "Call Luis", Verdict::WrongDay),
            (Remind::Ask, "Call Ana", Verdict::WrongDay),
        ] {
            let (base, handle) = testserver::serve(vec![call(title)]).await;
            let case = Fixture {
                remind: Some(remind),
                task: Some("call ana".to_owned()),
                ..fixture(text)
            };
            let routing: Routing = Mutex::new(HashMap::new());
            let model = chat(&base);
            let outcome = one(&world(), &model, &model, &context(), &case, &routing, None).await;
            handle.await.unwrap();
            assert_eq!(outcome.scored.verdict, verdict, "{remind:?} {title}");
        }
    }

    const TODAY_TASK: &str =
        r#"{"tasks": [{"title": "check the mark", "day": "today", "day_iso": "2026-12-05"}]}"#;

    // The real path: the app's stage 3 request, with its tools and effort, to the endpoint.
    #[tokio::test]
    async fn a_right_call_on_the_right_day_is_right() {
        let (scored, requests) = through_stages(
            "Hyper, add a task to check the mark today",
            Some(Day::Today),
            vec![tool_answer("add_tasks", TODAY_TASK)],
        )
        .await;
        assert_eq!(
            scored,
            Scored {
                verdict: Verdict::Right,
                tool: "add_tasks".to_owned(),
                day_right: Some(true),
            }
        );
        let request = &requests[0];
        assert!(request.starts_with("POST /v1/chat/completions"));
        assert!(
            request
                .to_lowercase()
                .contains("authorization: bearer test-key")
        );
        let body: Value = serde_json::from_str(request.split("\r\n\r\n").nth(1).unwrap()).unwrap();
        assert_eq!(body["model"], "gpt-6-luna");
        assert_eq!(body["reasoning_effort"], "none");
        assert_eq!(body["tool_choice"], "required");
        let tools: Vec<&str> = body["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["function"]["name"].as_str().unwrap())
            .collect();
        assert_eq!(
            tools,
            ["add_tasks", "update_task", "finish_task", "just_dictation"]
        );
        assert_eq!(
            body["messages"][1]["content"],
            "<command>add a task to check the mark today</command>"
        );
    }

    #[tokio::test]
    async fn a_command_answered_as_dictation_is_the_worst_miss() {
        let (scored, _) = through_stages(
            "Hyper, add a task to check the mark today",
            Some(Day::Today),
            vec![tool_answer("just_dictation", "{}")],
        )
        .await;
        assert_eq!(scored.verdict, Verdict::Dictation);
        assert_eq!(scored.tool, "just_dictation");
    }

    #[tokio::test]
    async fn a_task_without_its_day_is_the_wrong_day() {
        let (scored, _) = through_stages(
            "Hyper, add a task to check the mark today",
            Some(Day::Today),
            vec![tool_answer(
                "add_tasks",
                r#"{"tasks": [{"title": "check the mark today"}]}"#,
            )],
        )
        .await;
        assert_eq!(scored.verdict, Verdict::WrongDay);
        assert_eq!(scored.day_right, Some(false));
        let (scored, _) = through_stages(
            "Hyper, add a task to check the mark today",
            Some(Day::Tomorrow),
            vec![tool_answer("add_tasks", TODAY_TASK)],
        )
        .await;
        assert_eq!(scored.verdict, Verdict::WrongDay);
    }

    // R-10, R-23: an invalid call is asked again once, then refused.
    #[tokio::test]
    async fn two_invalid_calls_are_an_invalid_case() {
        let (scored, requests) = through_stages(
            "Hyper, add a task to check the mark today",
            None,
            vec![
                tool_answer("add_tasks", "not json"),
                tool_answer("add_tasks", r#"{"tasks": "check the mark"}"#),
            ],
        )
        .await;
        assert_eq!(scored.verdict, Verdict::Invalid);
        assert_eq!(requests.len(), 2);
    }

    fn error(kind: ErrorKind, message: &str) -> Error {
        Error {
            kind,
            message: message.to_owned(),
        }
    }

    // Issue #547: a miss names why, so a free plan's rate limit stands out from a wrong answer.
    #[test]
    fn a_failure_names_its_reason_never_its_body() {
        let reason = |kind, message| failure_reason(&error(kind, message));
        assert_eq!(
            reason(
                ErrorKind::Other,
                "Groq: HTTP 429 Too Many Requests: {\"error\":\"words\"}"
            ),
            "rate limit (HTTP 429)"
        );
        assert_eq!(
            reason(
                ErrorKind::Other,
                "Anthropic: HTTP 529 <unknown status code>: x"
            ),
            "overloaded (HTTP 529)"
        );
        assert_eq!(
            reason(ErrorKind::Other, "OpenAI: HTTP 400 Bad Request: the words"),
            "HTTP 400"
        );
        assert_eq!(
            reason(ErrorKind::Auth, "the key was rejected"),
            "key rejected"
        );
        assert_eq!(
            reason(
                ErrorKind::Network,
                "could not reach the commands host: operation timed out"
            ),
            "timeout"
        );
        assert_eq!(
            reason(
                ErrorKind::Network,
                "could not reach the commands host: refused"
            ),
            "network"
        );
        assert_eq!(
            reason(ErrorKind::Other, "the model x was not found. Pick another"),
            "model not found"
        );
    }

    fn usage_answer(name: &str, arguments: &str, input: u64, output: u64) -> String {
        let body = json!({
            "choices": [{"message": {"tool_calls": [
                {"type": "function", "function": {"name": name, "arguments": arguments}}]}}],
            "usage": {"prompt_tokens": input, "completion_tokens": output},
        });
        testserver::ok("application/json", &body.to_string())
    }

    fn fixture(text: &str) -> Fixture {
        Fixture {
            id: "t".to_owned(),
            lang: "en".to_owned(),
            expect: vec!["add_tasks".to_owned()],
            tasks: Some(1),
            day: None,
            remind: None,
            task: None,
            text: text.to_owned(),
            selection: None,
        }
    }

    fn chat(base: &str) -> StageModel {
        StageModel::new(
            AnyModel::Chat(OpenAiChat::new("openai", base, "gpt-6-luna", "test-key").unwrap()),
            ReasoningWire::Effort("none".to_owned()),
        )
    }

    // Issue #547: a rate limit in stage 3 is a failed case that says so, with no tokens.
    #[tokio::test]
    async fn a_rate_limit_is_a_failure_named_by_stage() {
        let (base, handle) = testserver::serve(vec![testserver::response(
            "429 Too Many Requests",
            "application/json",
            r#"{"error":{"message":"slow down"}}"#,
        )])
        .await;
        let routing: Routing = Mutex::new(HashMap::new());
        let outcome = one(
            &world(),
            &chat(&base),
            &chat(&base),
            &context(),
            &fixture("Hyper, add a task to check the mark today"),
            &routing,
            None,
        )
        .await;
        assert_eq!(outcome.scored.verdict, Verdict::Failed);
        assert_eq!(
            outcome.reason.as_deref(),
            Some("stage 3: rate limit (HTTP 429)")
        );
        assert_eq!(outcome.tokens, TokenUsage::default());
        handle.await.unwrap();
    }

    /// The provider's refusal at its limit, naming the seconds to wait.
    fn limited(retry_after: &str) -> String {
        let status = format!("429 Too Many Requests\r\nretry-after: {retry_after}");
        testserver::response(&status, "application/json", "{}")
    }

    /// One start of a free run of `cases` against `answers`, its answers kept in `kept`.
    async fn free_start(
        cases: &[Fixture],
        kept: &Path,
        most: u32,
        answers: Vec<String>,
    ) -> (Ran, Allowance, usize) {
        // The two models are warmed first.
        let mut responses = vec![testserver::ok("application/json", "{}"); 2];
        responses.extend(answers);
        let (base, handle) = testserver::serve(responses).await;
        let allowance = Allowance::new(Duration::ZERO, Duration::from_millis(100), most);
        let fields = [Candidate {
            label: "fields".to_owned(),
            provider: "openai".to_owned(),
            model: chat(&base),
        }];
        let ran = run(Options {
            world: &world(),
            fixtures: cases,
            classifier: &("classifier".to_owned(), chat(&base)),
            fields: &fields,
            skipped: &[],
            prices: &json!({}),
            runs: 1,
            pace: Duration::ZERO,
            free: Some(Free {
                allowance: &allowance,
                kept,
            }),
            stt_ms: &[],
            now: context().now,
            time_zone: "Europe/Madrid".to_owned(),
            app: "Slack".to_owned(),
            dictionary: String::new(),
        })
        .await
        .unwrap();
        (ran, allowance, handle.await.unwrap().len() - 2)
    }

    /// Cases `ids`, all with words stage 1 decides, and a file of its own for their answers.
    fn free_cases(name: &str, ids: &[&str]) -> (Vec<Fixture>, std::path::PathBuf) {
        let cases = ids.iter().map(|id| Fixture {
            id: (*id).to_owned(),
            ..fixture("Hyper, add a task to check the mark today")
        });
        let file = format!("flowbench-{name}-{}.jsonl", std::process::id());
        let kept = std::env::temp_dir().join(file);
        let _ = std::fs::remove_file(&kept);
        (cases.collect(), kept)
    }

    /// Spec 1291, AC-26, on a free plan: when the day's limit is reached half way the run ends
    /// with what it has and asks nothing more; the next start asks only the rest.
    #[tokio::test]
    async fn a_used_up_free_plan_stops_and_the_next_start_goes_on() {
        let (cases, kept) = free_cases("quota", &["a", "b", "c"]);
        let right = || tool_answer("add_tasks", TODAY_TASK);

        let answers = vec![right(), limited("3600")];
        let (first, allowance, asked) = free_start(&cases, &kept, 9, answers).await;
        assert_eq!((asked, allowance.answered(), first.left), (2, 1, 2));
        assert!(allowance.over().is_some());
        assert!(
            first.report.contains("| fields | 1 | 1 |"),
            "{}",
            first.report
        );

        let answers = vec![right(), tool_answer("just_dictation", "{}")];
        let (second, allowance, asked) = free_start(&cases, &kept, 9, answers).await;
        assert_eq!((asked, allowance.answered(), second.left), (2, 2, 0));
        assert_eq!(allowance.over(), None);
        assert!(
            second.report.contains("| fields | 3 | 2 |"),
            "{}",
            second.report
        );
        assert_eq!(second.missed, ["c"]);
        std::fs::remove_file(&kept).unwrap();
    }

    /// Spec 1291, AC-26: a line cut short is skipped, and what is kept after it is read.
    #[tokio::test]
    async fn a_line_cut_short_is_asked_again() {
        let (cases, kept) = free_cases("cut", &["a"]);
        std::fs::write(&kept, r#"{"id": "a", "run": 1, "la"#).unwrap();
        let answers = vec![tool_answer("add_tasks", TODAY_TASK)];
        let (first, _, asked) = free_start(&cases, &kept, 9, answers).await;
        assert_eq!((asked, first.left), (1, 0));
        let (second, _, asked) = free_start(&cases, &kept, 9, Vec::new()).await;
        assert_eq!((asked, second.left), (0, 0));
        assert!(
            second.report.contains("| fields | 1 | 1 |"),
            "{}",
            second.report
        );
        std::fs::remove_file(&kept).unwrap();
    }

    /// Spec 1291, AC-26: a limit by the minute is waited out once, and the case is scored.
    #[tokio::test]
    async fn a_short_limit_is_waited_out() {
        let (cases, kept) = free_cases("minute", &["a"]);
        let answers = vec![limited("0.02"), tool_answer("add_tasks", TODAY_TASK)];
        let (ran, allowance, asked) = free_start(&cases, &kept, 9, answers).await;
        assert_eq!((asked, allowance.answered(), ran.left), (2, 1, 0));
        assert!(ran.missed.is_empty());
        std::fs::remove_file(&kept).unwrap();
    }

    /// Spec 1291, AC-26: a start sends no more requests than it said.
    #[tokio::test]
    async fn a_start_stops_at_its_most_requests() {
        let (cases, kept) = free_cases("most", &["a", "b"]);
        let answers = vec![tool_answer("add_tasks", TODAY_TASK)];
        let (ran, allowance, asked) = free_start(&cases, &kept, 1, answers).await;
        assert_eq!((asked, ran.left), (1, 1));
        assert!(allowance.over().is_some());
        std::fs::remove_file(&kept).unwrap();
    }

    // Issue #547: stage 3's tokens per case, priced per 1,000 commands.
    #[tokio::test]
    async fn each_case_counts_its_tokens_and_is_priced() {
        let (base, handle) = testserver::serve(vec![usage_answer(
            "add_tasks",
            r#"{"tasks": [{"title": "check the mark"}]}"#,
            800,
            40,
        )])
        .await;
        let routing: Routing = Mutex::new(HashMap::new());
        let fields = chat(&base);
        let outcome = one(
            &world(),
            &chat(&base),
            &fields,
            &context(),
            &fixture("Hyper, add a task to check the mark"),
            &routing,
            None,
        )
        .await;
        handle.await.unwrap();
        assert_eq!(
            outcome.tokens,
            TokenUsage {
                input: 800,
                output: 40
            }
        );
        let luna = price("openai", "gpt-6-luna", &json!({})).unwrap();
        assert!(luna.source.starts_with("app catalogue, checked "));
        // 800 × 0.10 + 40 × 0.50 = 100 micro-dollars a command: USD 0.100 per 1,000.
        let cases = vec![("t".to_owned(), 1, outcome)];
        assert_eq!(per_thousand(&cases, Some(&luna)), "0.100");
        assert_eq!(per_thousand(&cases, None), "-");
    }

    // Issue #547: Claude through the Messages API is priced from the app's catalogue; a model
    // the catalogue does not price comes from prices.json, with its source and date.
    #[test]
    fn prices_come_from_the_catalogue_then_the_file() {
        let haiku = price("anthropic-messages", "claude-haiku-5-5", &json!({})).unwrap();
        assert_eq!((haiku.input, haiku.output), (0.10, 0.50));
        let file = load_prices(&Path::new(env!("CARGO_MANIFEST_DIR")).join("prices.json")).unwrap();
        let big = price("groq", "openai/gpt-oss-120b", &file).unwrap();
        assert!(big.source.contains("console.groq.com"), "{}", big.source);
        assert!(big.source.contains("checked 2026-"), "{}", big.source);
        assert!(price("groq", "no-such-model", &file).is_none());
    }

    // Stage 2 is asked once per case: the second model reuses its answer, and the case still
    // counts as routed by the classifier.
    #[tokio::test]
    async fn stage_2_is_asked_once_per_case() {
        let routed = json!({"choices": [{"message": {"content": "tasks"}}]});
        let call = r#"{"tasks": [{"title": "renew my passport"}]}"#;
        let (base, handle) = testserver::serve(vec![
            testserver::ok("application/json", &routed.to_string()),
            usage_answer("add_tasks", call, 1, 1),
            usage_answer("add_tasks", call, 1, 1),
        ])
        .await;
        let routing: Routing = Mutex::new(HashMap::new());
        let classifier = chat(&base);
        let case = fixture("I need to renew my passport sometime next month");
        let first = one(
            &world(),
            &classifier,
            &chat(&base),
            &context(),
            &case,
            &routing,
            None,
        )
        .await;
        let second = one(
            &world(),
            &classifier,
            &chat(&base),
            &context(),
            &case,
            &routing,
            None,
        )
        .await;
        let requests = handle.await.unwrap();
        assert_eq!(requests.len(), 3);
        assert!(first.by_classifier && second.by_classifier);
        // The second row pays the first row's stage 2 time, so row order changes no latency.
        assert_eq!(first.classifier_ms, second.classifier_ms);
        assert!(second.total_ms >= second.classifier_ms.unwrap());
        assert_eq!(second.scored.tool, "add_tasks");
    }

    // A stage 2 failure is shared too: the case fails the same way on every row.
    #[tokio::test]
    async fn a_stage_2_failure_fails_every_row() {
        let (base, handle) = testserver::serve(vec![testserver::response(
            "429 Too Many Requests",
            "application/json",
            "{}",
        )])
        .await;
        let routing: Routing = Mutex::new(HashMap::new());
        let classifier = chat(&base);
        let case = fixture("I need to renew my passport sometime next month");
        for _ in 0..2 {
            let outcome = one(
                &world(),
                &classifier,
                &chat(&base),
                &context(),
                &case,
                &routing,
                None,
            )
            .await;
            assert_eq!(outcome.scored.verdict, Verdict::Failed);
            assert_eq!(
                outcome.reason.as_deref(),
                Some("stage 2: rate limit (HTTP 429)")
            );
            assert!(outcome.by_classifier);
        }
        assert_eq!(handle.await.unwrap().len(), 1);
    }

    // A failed case without tokens does not make a row look cheaper.
    #[test]
    fn the_price_counts_only_answered_cases() {
        let outcome = |input, output, verdict| Outcome {
            lang: "en".to_owned(),
            scored: Scored {
                verdict,
                tool: "-".to_owned(),
                day_right: None,
            },
            reason: None,
            tokens: TokenUsage { input, output },
            fields_ms: None,
            classifier_ms: None,
            by_classifier: false,
            total_ms: 0,
            checks_day: false,
        };
        let cases = vec![
            ("a".to_owned(), 1, outcome(800, 40, Verdict::Right)),
            ("b".to_owned(), 1, outcome(0, 0, Verdict::Failed)),
        ];
        let luna = price("openai", "gpt-6-luna", &json!({})).unwrap();
        assert_eq!(per_thousand(&cases, Some(&luna)), "0.100");
    }

    // A row whose key is not set is left out with a line, and the others still run.
    #[test]
    fn a_row_without_its_key_is_skipped() {
        // A variable no test sets, so the test does not race others over the environment.
        let spec = "cerebras:some-model:off".to_owned();
        if std::env::var("CEREBRAS_API_KEY").is_ok() {
            return;
        }
        let error = candidates(std::slice::from_ref(&spec)).err().unwrap();
        assert!(
            error.to_string().contains("CEREBRAS_API_KEY is not set"),
            "{error}"
        );
    }

    #[test]
    fn sums_pair_every_value() {
        let mut s = sums(&[100, 200], &[10, 20]);
        s.sort_unstable();
        assert_eq!(s, [110, 120, 210, 220]);
    }
}
