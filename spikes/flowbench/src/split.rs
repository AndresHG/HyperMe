//! `--split`: how stages 2 and 3 of a voice command should be split (feedback item 48, issue
//! #1037). Each setup runs every case through the app's own [`Stages`] (stage 1 keywords, then
//! stage 2 when no single row decides, then stage 3's one tool call), and only the way stage 2
//! is answered changes:
//!
//! - `sep:CLASSIFIER+FIELDS`: separate calls. Stage 2 asks CLASSIFIER, stage 3 asks FIELDS.
//!   CLASSIFIER is a model in words (the app's prompt, any protocol), `openai-decisions:MODEL`
//!   (OpenAI's Decisions API, the rows as choices), or `same` for FIELDS itself (option b).
//!   Today's app is `sep:groq:openai/gpt-oss-20b:low+FIELDS` (the cleanup model, C-8).
//! - `joined:FIELDS`: one call (option a), the app's own joined path (spec 1037, R-1): when
//!   stage 1 decides nothing, stage 3 is offered every row's tools
//!   (`KeywordTable::offered_union`), `just_dictation` last, and no classifier is asked; in a mail
//!   thread its prompt carries the app's thread line (R-1b). When stage 1 decides, it is the same
//!   request as every other setup. A failed joined call fails the case: the bench has no rescue.
//!
//! The rows are those of the owner's setup (`stage2::owner_world`): GitHub connected and a
//! calendar that may add events. Cases are `commands.json` and `routing.json`; run 1 asks all of
//! them, later runs only those stage 1 leaves to stage 2, the only ones where setups differ.
//!
//! Each stage 2 answer is asked once per classifier, case and run and shared by every setup on
//! that classifier, as in `--commands`; every setup still counts its time and its tokens. A rate
//! limit, a 5xx, a timeout or a network failure is asked again after 5 s and then 15 s, for
//! every model alike; the time is the last try's, and the report counts the retries apart.
//!
//! Each case's stage 3 call (tool and fields) is kept in `target/split-calls-*.jsonl` for the
//! blind judge (`judge/fields_judge.py`). The cases are synthetic, written for the bench; the
//! report itself names cases by id only. Real paid calls: nothing here runs without `--split`
//! and keys, and `cargo test` uses the loopback test server.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Duration;

use anyhow::{Context as _, Result, anyhow, bail};
use hyperme_core::commands::stages::{
    CommandModel, Context, Joined, ModelAnswer, Stages, Understood,
};
use hyperme_core::commands::tools::Tool;
use hyperme_core::traits::{Error, ErrorKind};
use hyperme_providers::commands::{StageModel, TokenUsage};
use serde_json::{Value, json};
use time::PrimitiveDateTime;
use tokio::time::Instant;

use crate::commands::{
    Candidate, Fixture, Price, Verdict, World, candidate, command_words, failure_reason, price,
    score,
};
use crate::http::key_from_env;
use crate::stage2::{self, Decisions};
use crate::stats::{median, percentile};

const DECISIONS: &str = "openai-decisions";
const OPENAI_BASE: &str = "https://api.openai.com/v1";

/// The waits before the second and third tries of a request that failed for availability.
#[cfg(not(test))]
pub const BACKOFF: [Duration; 2] = [Duration::from_secs(5), Duration::from_secs(15)];
#[cfg(test)]
pub const BACKOFF: [Duration; 2] = [Duration::ZERO, Duration::ZERO];

/// How stage 2 is answered in a setup.
pub enum Router {
    /// A model asked in words, with the app's prompt (`StageModel::classify`).
    Words { spec: String, model: Box<Candidate> },
    /// OpenAI's Decisions API.
    Decisions { spec: String, api: Decisions },
    /// No stage 2: stage 3 gets every row's tools (option a).
    Joined,
}

impl Router {
    fn spec(&self) -> &str {
        match self {
            Router::Words { spec, .. } | Router::Decisions { spec, .. } => spec,
            Router::Joined => "joined",
        }
    }
}

/// One way of splitting stages 2 and 3, with its stage 3 model.
pub struct Setup {
    pub label: String,
    /// Short name for the tables: `base`, `a`, `b`, `c` or the spec.
    pub option: String,
    pub router: Router,
    pub fields: Candidate,
    /// Asked with the knowledge base's `remember` tool, in [`Options::remember_world`].
    pub remember: bool,
}

impl Setup {
    /// This setup as `--remember`'s arm C, or, with `on` false, its arm A.
    pub fn in_arm(mut self, on: bool) -> Setup {
        let (arm, with) = if on {
            ("C", "remember")
        } else {
            ("A", "no remember")
        };
        self.option = arm.to_owned();
        self.label = format!("{}, {with}", self.label);
        self.remember = on;
        self
    }
}

/// The option a setup stands for: `router` is stage 2's spec, `None` when joined.
fn option_of(router: Option<&str>, fields_spec: &str) -> String {
    match router {
        None => "a, joined".to_owned(),
        Some(spec) if spec == fields_spec => "b, same model".to_owned(),
        Some(spec) if spec.starts_with(DECISIONS) => "c, Decisions".to_owned(),
        Some(spec) if spec.starts_with("groq:openai/gpt-oss-20b") => {
            "today, cleanup model".to_owned()
        }
        Some(_) => "separate".to_owned(),
    }
}

/// Parses `--split` specs. A setup whose key is not set is left out and named; a run with none
/// left stops before anything is spent.
pub fn setups(specs: &[String], http: &reqwest::Client) -> Result<(Vec<Setup>, Vec<String>)> {
    let mut built = Vec::new();
    let mut skipped = Vec::new();
    for spec in specs {
        match setup(spec, http) {
            Ok(setup) => built.push(setup),
            Err(error) if error.to_string().contains("is not set") => {
                skipped.push(format!("{spec}: {error}"));
            }
            Err(error) => return Err(error),
        }
    }
    if built.is_empty() {
        bail!("no setup has its keys: {}", skipped.join("; "));
    }
    Ok((built, skipped))
}

/// One setup from `sep:CLASSIFIER+FIELDS` or `joined:FIELDS`.
pub fn setup(spec: &str, http: &reqwest::Client) -> Result<Setup> {
    let (kind, rest) = spec
        .split_once(':')
        .with_context(|| format!("{spec}: expected sep:CLASSIFIER+FIELDS or joined:FIELDS"))?;
    let (router_spec, fields_spec) = match kind {
        "joined" => (None, rest),
        "sep" => {
            let (c, f) = rest
                .split_once('+')
                .with_context(|| format!("{spec}: expected sep:CLASSIFIER+FIELDS"))?;
            (Some(if c == "same" { f } else { c }), f)
        }
        other => bail!("{spec}: {other} is neither sep nor joined"),
    };
    let fields = candidate(fields_spec)?;
    let router = match router_spec {
        None => Router::Joined,
        Some(c) if c.starts_with(&format!("{DECISIONS}:")) => {
            let model = &c[DECISIONS.len() + 1..];
            let key = key_from_env("OPENAI_API_KEY")?;
            Router::Decisions {
                spec: c.to_owned(),
                api: Decisions::new(http.clone(), OPENAI_BASE, model, &key),
            }
        }
        // Its own instance, so its tokens are counted apart from stage 3's.
        Some(c) => Router::Words {
            spec: c.to_owned(),
            model: Box::new(candidate(c)?),
        },
    };
    let label = match &router {
        Router::Joined => format!("joined: {}", fields.label),
        Router::Words { model, .. } => format!("{} → {}", model.label, fields.label),
        Router::Decisions { spec, .. } => format!("{spec} → {}", fields.label),
    };
    Ok(Setup {
        option: option_of(router_spec, fields_spec),
        label,
        router,
        fields,
        remember: false,
    })
}

/// A failure worth asking again: the provider's availability, not its answer.
fn retryable(error: &Error) -> bool {
    if matches!(
        error.kind,
        ErrorKind::Limited | ErrorKind::Network | ErrorKind::Busy
    ) {
        return true;
    }
    let reason = failure_reason(error);
    reason.starts_with("rate limit")
        || reason.starts_with("overloaded")
        || reason.starts_with("HTTP 5")
}

/// Stage 2's shared answer for one classifier, case and run: the text, its time, its tokens,
/// and how many tries it took.
#[derive(Clone)]
struct Routed {
    answer: Result<String, Error>,
    ms: u64,
    tokens: TokenUsage,
    retries: u32,
}

type Shared = Mutex<HashMap<String, Routed>>;

/// Stage 2 for one setup and case: asks the router, or takes its shared answer.
struct Stage2<'a> {
    router: &'a Router,
    shared: &'a Shared,
    choices: &'a [(String, String)],
    ms: Mutex<Option<u64>>,
    tokens: Mutex<TokenUsage>,
    retries: Mutex<u32>,
    failed: Mutex<Option<String>>,
}

impl Stage2<'_> {
    async fn ask_once(&self, system: &str, user: &str) -> (Result<String, Error>, TokenUsage) {
        match self.router {
            Router::Joined => unreachable!("a joined setup asks no classifier"),
            Router::Words { model, .. } => {
                let before = model.model.usage();
                let answer = model.model.classify(system, user).await;
                let after = model.model.usage();
                (
                    answer,
                    TokenUsage {
                        input: after.input - before.input,
                        output: after.output - before.output,
                    },
                )
            }
            Router::Decisions { api, .. } => match api.choose(user, self.choices).await {
                Ok(choice) => (Ok(choice.value), choice.tokens),
                // A refusal or an unreadable answer names no row: the app's "didn't
                // understand", as words with no single name (spec 567, R-4).
                Err(why) if why == "refused" || why == "unreadable answer" => {
                    (Ok(String::new()), TokenUsage::default())
                }
                Err(why) => (
                    Err(Error {
                        kind: if why.contains("429") || why == "timeout" || why == "network" {
                            ErrorKind::Limited
                        } else if why == "key rejected" {
                            ErrorKind::Auth
                        } else {
                            ErrorKind::Other
                        },
                        message: why,
                    }),
                    TokenUsage::default(),
                ),
            },
        }
    }
}

impl CommandModel for Stage2<'_> {
    async fn classify(&self, system: &str, user: &str) -> Result<String, Error> {
        let key = format!("{}\n{system}\n{user}", self.router.spec());
        let cached = self.shared.lock().unwrap().get(&key).cloned();
        let routed = match cached {
            Some(routed) => routed,
            None => {
                let mut retries = 0;
                let routed = loop {
                    let start = Instant::now();
                    let (answer, tokens) = self.ask_once(system, user).await;
                    let ms = start.elapsed().as_millis() as u64;
                    match &answer {
                        Err(error) if retryable(error) && (retries as usize) < BACKOFF.len() => {
                            tokio::time::sleep(BACKOFF[retries as usize]).await;
                            retries += 1;
                        }
                        _ => {
                            break Routed {
                                answer,
                                ms,
                                tokens,
                                retries,
                            };
                        }
                    }
                };
                self.shared.lock().unwrap().insert(key, routed.clone());
                routed
            }
        };
        if !matches!(self.router, Router::Joined) {
            *self.ms.lock().unwrap() = Some(routed.ms);
        }
        *self.tokens.lock().unwrap() = routed.tokens;
        *self.retries.lock().unwrap() = routed.retries;
        if let Err(error) = &routed.answer {
            *self.failed.lock().unwrap() = Some(failure_reason(error));
        }
        routed.answer
    }

    async fn call_tool(&self, _: &str, _: &str, _: &[&Tool]) -> Result<ModelAnswer, Error> {
        Ok(ModelAnswer::Invalid)
    }
}

/// Stage 3 for one setup and case: times each request (the last try of each), keeps its call.
struct Stage3<'a> {
    model: &'a StageModel,
    ms: Mutex<Vec<u64>>,
    retries: Mutex<u32>,
    failed: Mutex<Option<String>>,
    offered: Mutex<usize>,
    calls: Mutex<Vec<Value>>,
}

impl CommandModel for Stage3<'_> {
    async fn classify(&self, _: &str, _: &str) -> Result<String, Error> {
        unreachable!("stage 3 never classifies")
    }

    async fn call_tool(
        &self,
        system: &str,
        user: &str,
        tools: &[&Tool],
    ) -> Result<ModelAnswer, Error> {
        *self.offered.lock().unwrap() = tools.len();
        let mut tries = 0;
        loop {
            let start = Instant::now();
            let answer = self.model.call_tool(system, user, tools).await;
            let ms = start.elapsed().as_millis() as u64;
            match &answer {
                Err(error) if retryable(error) && tries < BACKOFF.len() => {
                    tokio::time::sleep(BACKOFF[tries]).await;
                    tries += 1;
                    *self.retries.lock().unwrap() += 1;
                }
                _ => {
                    self.ms.lock().unwrap().push(ms);
                    match &answer {
                        Err(error) => *self.failed.lock().unwrap() = Some(failure_reason(error)),
                        Ok(ModelAnswer::Calls(calls)) => {
                            for call in calls {
                                self.calls
                                    .lock()
                                    .unwrap()
                                    .push(json!({"tool": call.name, "arguments": call.arguments}));
                            }
                        }
                        Ok(ModelAnswer::Invalid) => {
                            self.calls.lock().unwrap().push(json!({"invalid": true}));
                        }
                    }
                    return answer;
                }
            }
        }
    }
}

/// One case under one setup.
pub struct Outcome {
    pub id: String,
    pub run: u32,
    pub lang: String,
    pub routed: bool,
    pub verdict: Verdict,
    pub tool: String,
    pub checks_day: bool,
    pub checks_count: bool,
    pub reason: Option<String>,
    pub stage2_ms: Option<u64>,
    pub stage3_ms: Option<u64>,
    /// Stage 2 and stage 3 as the app would wait for them (shared stage 2 time included).
    pub total_ms: u64,
    pub stage2_tokens: TokenUsage,
    pub stage3_tokens: TokenUsage,
    pub tools_offered: usize,
    pub retries: u32,
    /// The last call stage 3 made, for the judge.
    pub call: Option<Value>,
}

pub struct Options<'a> {
    pub world: &'a World,
    /// `--remember`: the world of its setups that offer the tool. Every run then asks every case.
    pub remember_world: Option<&'a World>,
    pub fixtures: &'a [Fixture],
    pub setups: &'a [Setup],
    pub skipped: &'a [String],
    pub prices: &'a Value,
    pub runs: u32,
    pub pace: Duration,
    pub stt_ms: u64,
    pub now: PrimitiveDateTime,
    pub time_zone: String,
    pub app: String,
    /// The app's dictionary line for every case ([`dictionary_line`]).
    pub dictionary: String,
    /// How many terms the `--dictionary` file gave, for the report; 0 without one.
    pub dictionary_terms: usize,
    /// Stop asking once the calls' price passes this many USD (AC-14's paid run); None: no cap.
    pub cap_usd: Option<f64>,
}

impl<'a> Options<'a> {
    fn world_of(&self, setup: &Setup) -> &'a World {
        match self.remember_world {
            Some(world) if setup.remember => world,
            _ => self.world,
        }
    }
}

/// #1037, AC-14: the dictionary line the app puts in a command's context. As the app does
/// (`dictionary::current`), the stored dictionary, here the file in the app's format or none,
/// goes through `dictionary::live`, which always adds the built-in name "Hyper", at the default
/// config's cap. A file that holds no term is refused, so a run that meant ten terms never runs
/// with none. Returns the line and the file's term count.
pub fn dictionary_line(text: Option<&str>) -> Result<(String, usize)> {
    use hyperme_core::dictionary::{Dictionary, live};
    let cap = hyperme_core::config::Config::default()
        .dictation
        .dictionary_prompt_cap as usize;
    let stored = text.map(Dictionary::parse).unwrap_or_default();
    if text.is_some() && stored.terms().is_empty() {
        bail!("the dictionary file holds no term");
    }
    let line = live(&stored).prompt_line(cap);
    if line.is_empty() {
        bail!("the dictionary has more than the cap of {cap} terms");
    }
    Ok((line, stored.terms().len()))
}

/// What the cases so far have cost, in USD, at each setup's stage 2 and stage 3 prices.
fn spent(outcomes: &[Vec<Outcome>], prices: &[(Price, Price)]) -> f64 {
    outcomes
        .iter()
        .zip(prices)
        .flat_map(|(cases, (p2, p3))| {
            cases
                .iter()
                .map(move |o| p2.of(o.stage2_tokens) + p3.of(o.stage3_tokens))
        })
        .sum()
}

/// Runs one case through `setup`.
async fn one(
    opts: &Options<'_>,
    setup: &Setup,
    fixture: &Fixture,
    run: u32,
    shared: &Shared,
    choices: &[(String, String)],
) -> Outcome {
    let world = opts.world_of(setup);
    let stage2 = Stage2 {
        router: &setup.router,
        shared,
        choices,
        ms: Mutex::new(None),
        tokens: Mutex::new(TokenUsage::default()),
        retries: Mutex::new(0),
        failed: Mutex::new(None),
    };
    let stage3 = Stage3 {
        model: &setup.fields.model,
        ms: Mutex::new(Vec::new()),
        retries: Mutex::new(0),
        failed: Mutex::new(None),
        offered: Mutex::new(0),
        calls: Mutex::new(Vec::new()),
    };
    let stages = Stages {
        registry: &world.registry,
        table: &world.table,
        classifier: &stage2,
        fields: &stage3,
        fallback: None,
        // The app's joined path, without a rescue: a failed call fails the case.
        joined: matches!(setup.router, Router::Joined).then_some(Joined { rescue: None }),
        deadline: Duration::from_secs(120),
    };
    let context = Context {
        now: opts.now,
        rules: world.rules,
        time_zone: opts.time_zone.clone(),
        app: Some(opts.app.clone()),
        dictionary: opts.dictionary.clone(),
        selection: fixture.selection.clone(),
    };
    let before = setup.fields.model.usage();
    let understood = stages
        .understand(&command_words(&fixture.text), &context)
        .await;
    let after = setup.fields.model.usage();
    let stage2_ms = *stage2.ms.lock().unwrap();
    let stage3_ms = {
        let ms = stage3.ms.lock().unwrap();
        (!ms.is_empty()).then(|| ms.iter().sum())
    };
    let reason = match &understood {
        Understood::Failed(_) => Some(
            match (
                stage2.failed.lock().unwrap().clone(),
                stage3.failed.lock().unwrap().clone(),
            ) {
                (Some(why), None) => format!("stage 2: {why}"),
                (_, Some(why)) => format!("stage 3: {why}"),
                _ => "failed".to_owned(),
            },
        ),
        Understood::Refused(refusal) => Some(format!("stage 3: refused twice: {refusal}")),
        Understood::TooLong => Some("over the bench's 120 s".to_owned()),
        _ => None,
    };
    let scored = score(fixture, &understood, &context);
    let routed = stage2::routed(world, fixture);
    Outcome {
        id: fixture.id.clone(),
        run,
        lang: fixture.lang.clone(),
        routed,
        verdict: scored.verdict,
        tool: scored.tool,
        checks_day: fixture.checks_day(),
        checks_count: fixture.tasks.is_some(),
        reason,
        stage2_ms,
        stage3_ms,
        total_ms: stage2_ms.unwrap_or(0) + stage3_ms.unwrap_or(0),
        stage2_tokens: *stage2.tokens.lock().unwrap(),
        stage3_tokens: TokenUsage {
            input: after.input - before.input,
            output: after.output - before.output,
        },
        tools_offered: *stage3.offered.lock().unwrap(),
        retries: *stage2.retries.lock().unwrap() + *stage3.retries.lock().unwrap(),
        call: stage3.calls.lock().unwrap().last().cloned(),
    }
}

/// Runs the bench. Returns the report and the calls for the judge (one JSON line per case,
/// setup and run).
pub async fn run(opts: Options<'_>) -> Result<(String, String)> {
    // A cap needs every price, or it cannot count; checked before any call.
    let mut prices = Vec::new();
    if opts.cap_usd.is_some() {
        for setup in opts.setups {
            let p2 = router_price(&setup.router, opts.prices);
            let p3 = price(
                &setup.fields.provider,
                setup.fields.model.model(),
                opts.prices,
            );
            match (p2, p3) {
                (Some(p2), Some(p3)) => prices.push((p2, p3)),
                _ => bail!("{} has no price, so --cap-usd cannot count it", setup.label),
            }
        }
    }
    for setup in opts.setups {
        setup
            .fields
            .model
            .warm()
            .await
            .map_err(|e| anyhow!("warming {}: {}", setup.fields.label, e.message))?;
        if let Router::Words { model, .. } = &setup.router {
            model
                .model
                .warm()
                .await
                .map_err(|e| anyhow!("warming {}: {}", model.label, e.message))?;
        }
    }
    let choices = stage2::choices(opts.world);
    let mut outcomes: Vec<Vec<Outcome>> = opts.setups.iter().map(|_| Vec::new()).collect();
    let mut calls = String::new();
    let mut stopped = None;
    'runs: for run in 1..=opts.runs {
        for fixture in opts.fixtures {
            if let Some(cap) = opts.cap_usd {
                let so_far = spent(&outcomes, &prices);
                if so_far > cap {
                    stopped = Some((so_far, cap));
                    break 'runs;
                }
            }
            let every_run = opts.remember_world.is_some();
            if run > 1 && !every_run && !stage2::routed(opts.world, fixture) {
                continue;
            }
            let shared: Shared = Mutex::new(HashMap::new());
            // Setups take turns going first, so no one always meets a cold path.
            let n = opts.setups.len();
            let start = (run as usize + outcomes[0].len()) % n;
            for k in 0..n {
                let i = (start + k) % n;
                let setup = &opts.setups[i];
                let o = one(&opts, setup, fixture, run, &shared, &choices).await;
                // Ids, verdicts, reasons and times only.
                println!(
                    "{:<12} run {run}  {:<64} {:<20} {:<22} {:>5} ms  {}",
                    o.id,
                    setup.label,
                    verdict_name(o.verdict),
                    o.tool,
                    o.total_ms,
                    o.reason.as_deref().unwrap_or("")
                );
                calls.push_str(
                    &json!({
                        "id": o.id, "run": run, "setup": setup.label, "option": setup.option,
                        "verdict": verdict_name(o.verdict), "call": o.call,
                        "total_ms": o.total_ms, "tool": o.tool,
                        "done_unix_ms": std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .map(|d| d.as_millis() as u64)
                            .unwrap_or(0),
                        "now": format!("{} {}, {}", opts.now.weekday(), opts.now, opts.time_zone),
                    })
                    .to_string(),
                );
                calls.push('\n');
                outcomes[i].push(o);
            }
            tokio::time::sleep(opts.pace).await;
        }
    }
    let mut report = markdown(&opts, &outcomes);
    if opts.cap_usd.is_some() {
        report.push_str(&format!(
            "\nSpent: {:.4} USD at the catalogue's prices.\n",
            spent(&outcomes, &prices)
        ));
    }
    if let Some((so_far, cap)) = stopped {
        report.push_str(&format!(
            "\nStopped at the cap: {so_far:.4} USD spent, over the cap of {cap:.4} USD; the \
rows above count only the cases asked.\n"
        ));
    }
    Ok((report, calls))
}

pub fn verdict_name(v: Verdict) -> &'static str {
    match v {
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

fn p50_p90(values: &[u64]) -> String {
    match (median(values), percentile(values, 90)) {
        (Some(p50), Some(p90)) => format!("{p50} / {p90}"),
        _ => "-".to_owned(),
    }
}

/// The price of the stage 2 router, if it has one.
fn router_price(router: &Router, prices: &Value) -> Option<Price> {
    match router {
        Router::Joined => Some(Price {
            input: 0.0,
            output: 0.0,
            source: String::new(),
        }),
        Router::Words { spec, model } => {
            let (provider, rest) = spec.split_once(':')?;
            let _ = rest;
            price(provider, model.model.model(), prices)
        }
        Router::Decisions { spec, .. } => {
            let model = spec.split_once(':')?.1;
            price(DECISIONS, model, prices)
        }
    }
}

/// USD per 1,000 commands: stage 2 and stage 3 tokens at their prices, over the cases where
/// every request answered (a failure reports no tokens and would look cheap).
fn per_thousand(cases: &[&Outcome], p2: Option<&Price>, p3: Option<&Price>) -> String {
    let answered: Vec<&&Outcome> = cases
        .iter()
        .filter(|o| !matches!(o.verdict, Verdict::Failed | Verdict::TooLong))
        .collect();
    match (p2, p3) {
        (Some(p2), Some(p3)) if !answered.is_empty() => {
            let total: f64 = answered
                .iter()
                .map(|o| p2.of(o.stage2_tokens) + p3.of(o.stage3_tokens))
                .sum();
            format!("{:.3}", total / answered.len() as f64 * 1000.0)
        }
        _ => "-".to_owned(),
    }
}

fn markdown(opts: &Options<'_>, outcomes: &[Vec<Outcome>]) -> String {
    let mut out = String::new();
    let routed_n = opts
        .fixtures
        .iter()
        .filter(|f| stage2::routed(opts.world, f))
        .count();
    out.push_str(&format!(
        "Cases: {} (run 1), of which {routed_n} are left to stage 2 by the keywords; runs: {} \
(runs after the first ask only those {routed_n}). Times in ms, p50 / p90 by nearest rank, on \
connections opened before the run. The app's deadline from key release to the card is {} ms; \
\"Over deadline\" adds {} ms of speech.\n\n",
        opts.fixtures.len(),
        opts.runs,
        opts.world.deadline_ms,
        opts.stt_ms,
    ));
    // #1037, AC-14: the two thread runs differ only by the dictionary; the report says which.
    out.push_str(&match opts.dictionary_terms {
        0 => "Dictionary: the built-in name only, the app's line for an empty dictionary.\n\n"
            .to_owned(),
        n => format!(
            "Dictionary: the built-in name and {n} terms from --dictionary, the app's line.\n\n"
        ),
    });
    if opts.remember_world.is_some() {
        out.push_str(
            "With --remember every run asks every case. A has no `remember` tool, so a fact cannot be \
right there; judge/remember_rule.py applies the decision rule to the calls.\n\n",
        );
    }
    for line in opts.skipped {
        out.push_str(&format!("Not run: {line}.\n\n"));
    }

    let header = |title: &str| {
        format!(
            "\n### {title}\n\n| Setup | Option | n | Right | Right route | Right fields | \
Pasted as dictation | Wrong tool | Invalid | Failed | Stage 2 p50 / p90 | Stage 3 p50 / p90 | \
Stages 2+3 p50 / p90 | Over deadline | USD per 1,000 |\n| --- | --- | --- | --- | --- | --- | \
--- | --- | --- | --- | --- | --- | --- | --- | --- |\n"
        )
    };
    let row = |setup: &Setup, cases: &[&Outcome]| {
        let n = cases.len();
        let is = |v: Verdict| cases.iter().filter(|o| o.verdict == v).count();
        let right_route = cases
            .iter()
            .filter(|o| {
                matches!(
                    o.verdict,
                    Verdict::Right | Verdict::WrongCount | Verdict::WrongDay
                )
            })
            .count();
        // Fields are checked where the case names a count or a day and the tool was right.
        let checked: Vec<&&Outcome> = cases
            .iter()
            .filter(|o| {
                (o.checks_day || o.checks_count)
                    && matches!(
                        o.verdict,
                        Verdict::Right | Verdict::WrongCount | Verdict::WrongDay
                    )
            })
            .collect();
        let fields_right = checked
            .iter()
            .filter(|o| o.verdict == Verdict::Right)
            .count();
        let s2: Vec<u64> = cases.iter().filter_map(|o| o.stage2_ms).collect();
        let s3: Vec<u64> = cases.iter().filter_map(|o| o.stage3_ms).collect();
        let total: Vec<u64> = cases.iter().map(|o| o.total_ms).collect();
        let over = cases
            .iter()
            .filter(|o| o.total_ms + opts.stt_ms > opts.world.deadline_ms)
            .count();
        let p2 = router_price(&setup.router, opts.prices);
        let p3 = price(
            &setup.fields.provider,
            setup.fields.model.model(),
            opts.prices,
        );
        format!(
            "| {} | {} | {n} | {} | {right_route} | {fields_right}/{} | {} | {} | {} | {} | {} | \
{} | {} | {over} | {} |\n",
            setup.label,
            setup.option,
            is(Verdict::Right),
            checked.len(),
            is(Verdict::Dictation),
            is(Verdict::WrongTool),
            is(Verdict::Invalid),
            is(Verdict::Failed) + is(Verdict::TooLong),
            p50_p90(&s2),
            p50_p90(&s3),
            p50_p90(&total),
            per_thousand(cases, p2.as_ref(), p3.as_ref()),
        )
    };

    out.push_str(&header(&format!(
        "The {routed_n} cases left to stage 2, all runs (where the options differ)"
    )));
    for (setup, cases) in opts.setups.iter().zip(outcomes) {
        let routed: Vec<&Outcome> = cases.iter().filter(|o| o.routed).collect();
        out.push_str(&row(setup, &routed));
    }
    out.push_str(&header("All cases, run 1 (stage 1 decided the rest)"));
    for (setup, cases) in opts.setups.iter().zip(outcomes) {
        let first: Vec<&Outcome> = cases.iter().filter(|o| o.run == 1).collect();
        out.push_str(&row(setup, &first));
    }
    out.push_str(
        "\nRight: the right tool, and for tasks the right count and day. Right route: the right \
tool, whatever its fields. Right fields: of the right routes on cases that name a task count or \
a day, those with both right (the blind judge in the research note scores the rest of the \
fields). Pasted as dictation: a command the app would show as \
\"didn't understand\"; dictation read as a command counts as a wrong tool. USD per 1,000: stage 2 and stage 3 tokens at \
list price, over answered cases; an upper bound, since cached input is priced in full.\n",
    );

    out.push_str(
        "\n### By language and run, cases left to stage 2\n\n| Setup | Right in English | \
Right in Spanish | Run 1 | Run 2 | Run 3 | Spread | Retries | Tools offered p50 | Tokens in / \
out per command (stage 2 + 3) |\n| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- \
|\n",
    );
    for (setup, cases) in opts.setups.iter().zip(outcomes) {
        let routed: Vec<&Outcome> = cases.iter().filter(|o| o.routed).collect();
        let lang = |l: &str| {
            let all: Vec<&&Outcome> = routed.iter().filter(|o| o.lang == l).collect();
            let right = all.iter().filter(|o| o.verdict == Verdict::Right).count();
            format!("{right}/{}", all.len())
        };
        let per_run: Vec<usize> = (1..=opts.runs.min(3))
            .map(|r| {
                routed
                    .iter()
                    .filter(|o| o.run == r && o.verdict == Verdict::Right)
                    .count()
            })
            .collect();
        let cell = |r: usize| per_run.get(r).map_or("-".to_owned(), |n| n.to_string());
        let spread = per_run.iter().max().unwrap_or(&0) - per_run.iter().min().unwrap_or(&0);
        let offered: Vec<u64> = routed.iter().map(|o| o.tools_offered as u64).collect();
        let k = routed.len().max(1) as u64;
        let input: u64 = routed
            .iter()
            .map(|o| o.stage2_tokens.input + o.stage3_tokens.input)
            .sum();
        let output: u64 = routed
            .iter()
            .map(|o| o.stage2_tokens.output + o.stage3_tokens.output)
            .sum();
        out.push_str(&format!(
            "| {} | {} | {} | {} | {} | {} | {spread} | {} | {} | {} / {} |\n",
            setup.label,
            lang("en"),
            lang("es"),
            cell(0),
            cell(1),
            cell(2),
            routed.iter().map(|o| o.retries).sum::<u32>(),
            median(&offered).map_or("-".to_owned(), |m| m.to_string()),
            input / k,
            output / k,
        ));
    }

    for (setup, cases) in opts.setups.iter().zip(outcomes) {
        let misses: Vec<&Outcome> = cases
            .iter()
            .filter(|o| o.verdict != Verdict::Right)
            .collect();
        if misses.is_empty() {
            continue;
        }
        out.push_str(&format!("\nMisses of {}:\n\n", setup.label));
        let mut by_case: Vec<(String, Vec<String>)> = Vec::new();
        for o in misses {
            let what = format!(
                "{} ({}){}",
                verdict_name(o.verdict),
                o.tool,
                o.reason
                    .as_deref()
                    .map(|r| format!(", {r}"))
                    .unwrap_or_default()
            );
            match by_case.iter_mut().find(|(id, _)| *id == o.id) {
                Some((_, list)) => list.push(format!("run {} {what}", o.run)),
                None => by_case.push((o.id.clone(), vec![format!("run {} {what}", o.run)])),
            }
        }
        for (id, list) in by_case {
            out.push_str(&format!("- {id}: {}\n", list.join("; ")));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::parse_now;
    use crate::testserver;
    use hyperme_core::config::ReasoningWire;
    use hyperme_providers::llm::{AnyModel, OpenAiChat};

    fn chat(base: &str) -> Candidate {
        Candidate {
            label: "luna".to_owned(),
            provider: "openai".to_owned(),
            model: StageModel::new(
                AnyModel::Chat(OpenAiChat::new("openai", base, "gpt-6-luna", "test-key").unwrap()),
                ReasoningWire::Effort("none".to_owned()),
            ),
        }
    }

    fn tool_answer(name: &str, arguments: &str) -> String {
        let body = json!({
            "choices": [{"message": {"tool_calls": [
                {"type": "function", "function": {"name": name, "arguments": arguments}}]}}],
            "usage": {"prompt_tokens": 900, "completion_tokens": 30},
        });
        testserver::ok("application/json", &body.to_string())
    }

    fn routed_case() -> Fixture {
        Fixture {
            id: "t".to_owned(),
            lang: "en".to_owned(),
            expect: vec!["add_tasks".to_owned()],
            tasks: Some(1),
            day: None,
            remind: None,
            task: None,
            text: "Hyper, I've got to call the plumber".to_owned(),
            selection: None,
        }
    }

    fn options<'a>(world: &'a World, setups: &'a [Setup]) -> Options<'a> {
        Options {
            world,
            remember_world: None,
            fixtures: &[],
            setups,
            skipped: &[],
            prices: &Value::Null,
            runs: 1,
            pace: Duration::ZERO,
            stt_ms: 0,
            now: parse_now("2026-12-18 10:00").unwrap(),
            time_zone: "UTC".to_owned(),
            app: "Notes".to_owned(),
            dictionary: String::new(),
            dictionary_terms: 0,
            cap_usd: None,
        }
    }

    // #1037, AC-14 is a paid run with a hard stop (owner, 19 December 2026: "tope 2 USD"): once
    // the calls' price passes the cap, no further case is asked, and the report says so.
    #[tokio::test]
    async fn a_run_stops_once_its_spend_passes_the_cap() {
        let world = world();
        let call = r#"{"tasks": [{"title": "call the plumber"}]}"#;
        // The warm-up, then one answer: a second request would find the server gone.
        let (base, handle) = testserver::serve(vec![
            testserver::ok("application/json", r#"{"data": []}"#),
            tool_answer("add_tasks", call),
        ])
        .await;
        let setups = [Setup {
            label: "joined".to_owned(),
            option: "a, joined".to_owned(),
            router: Router::Joined,
            fields: chat(&base),
            remember: false,
        }];
        let fixtures = [routed_case(), routed_case()];
        let mut opts = options(&world, &setups);
        opts.fixtures = &fixtures;
        opts.cap_usd = Some(0.0);
        let (report, calls) = run(opts).await.unwrap();
        assert_eq!(handle.await.unwrap().len(), 2);
        assert_eq!(calls.lines().count(), 1, "{calls}");
        assert!(report.contains("Stopped at the cap"), "{report}");
    }

    // specs/12-knowledge-base/remember-or-todo.md: arm C offers `remember` and arm A does not, a
    // keyword's case is asked in every run, and the calls keep what the model itself chose.
    #[tokio::test]
    async fn remember_asks_every_case_in_both_arms() {
        let (without, with) = (
            world(),
            stage2::owner_world_in(false).unwrap().with_remember(),
        );
        let owed = r#"{"sentence": "we owe Kim an answer", "about": {"said": "we"}, "kind": "commitment", "sensitive": false}"#;
        let task = r#"{"tasks": [{"title": "we owe Kim an answer"}]}"#;
        let warm = || testserver::ok("application/json", r#"{"data": []}"#);
        let mut fixture = routed_case();
        fixture.text = "Hyper, remember that we owe Kim an answer".to_owned();
        fixture.tasks = None;
        let answers = |tool, body| vec![warm(), tool_answer(tool, body), tool_answer(tool, body)];
        let (a, a_asked) = testserver::serve(answers("add_tasks", task)).await;
        let (c, c_asked) = testserver::serve(answers("remember", owed)).await;
        let arm = |base: &str, on| {
            Setup {
                label: "joined".to_owned(),
                option: "a, joined".to_owned(),
                router: Router::Joined,
                fields: chat(base),
                remember: false,
            }
            .in_arm(on)
        };
        let setups = [arm(&a, false), arm(&c, true)];
        let fixtures = [fixture];
        assert!(!stage2::routed(&with, &fixtures[0]));
        let mut opts = options(&without, &setups);
        opts.remember_world = Some(&with);
        opts.fixtures = &fixtures;
        opts.runs = 2;
        let (_, calls) = run(opts).await.unwrap();
        for (asked, offered) in [(a_asked, false), (c_asked, true)] {
            for request in &asked.await.unwrap()[1..] {
                assert_eq!(request.contains(r#""remember""#), offered);
            }
        }
        let calls: Vec<Value> = calls
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        assert_eq!(calls.len(), 4);
        for call in calls {
            let raw = if call["option"] == "C" {
                "remember"
            } else {
                "add_tasks"
            };
            assert_eq!(call["call"]["tool"], raw);
            // R-134: what we owe ends as a to-do all the same.
            assert_eq!(
                (&call["tool"], &call["verdict"]),
                (&json!("add_tasks"), &json!("right"))
            );
        }
    }

    // A cap the bench cannot count is refused before any call.
    #[tokio::test]
    async fn a_cap_needs_every_setup_priced() {
        let world = world();
        let mut fields = chat("http://127.0.0.1:9/v1");
        fields.provider = "nobody".to_owned();
        let setups = [Setup {
            label: "joined".to_owned(),
            option: "a, joined".to_owned(),
            router: Router::Joined,
            fields,
            remember: false,
        }];
        let mut opts = options(&world, &setups);
        opts.cap_usd = Some(2.0);
        let err = run(opts).await.unwrap_err().to_string();
        assert!(err.contains("no price"), "{err}");
    }

    // #1037, AC-14: the thread run is done again with ten dictionary terms; the bench hands the
    // app's own dictionary line to each case, so the joined request carries it as the app's does.
    #[tokio::test]
    async fn a_dictionary_reaches_the_request_as_the_apps_line() {
        let world = world();
        let (base, handle) = testserver::serve(vec![tool_answer(
            "add_tasks",
            r#"{"tasks": [{"title": "call the plumber"}]}"#,
        )])
        .await;
        let setups = [Setup {
            label: "joined".to_owned(),
            option: "a, joined".to_owned(),
            router: Router::Joined,
            fields: chat(&base),
            remember: false,
        }];
        let (line, n) = dictionary_line(Some("# terms\nKubernetes\nZentrix: sentrix\n")).unwrap();
        assert_eq!(n, 2);
        // The app's own line: the stored terms through `live`, which adds the name "Hyper".
        let app = hyperme_core::dictionary::live(&hyperme_core::dictionary::Dictionary::parse(
            "Kubernetes\nZentrix: sentrix\n",
        ))
        .prompt_line(150);
        assert_eq!(line, app);
        assert!(line.contains("Hyper"), "{line}");
        let mut opts = options(&world, &setups);
        opts.dictionary = line.clone();
        let shared = Mutex::new(HashMap::new());
        one(&opts, &setups[0], &routed_case(), 1, &shared, &[]).await;
        let requests = handle.await.unwrap();
        // The request is JSON: the line is in it as a JSON string's escaped text.
        let escaped = serde_json::to_string(&line).unwrap();
        assert!(
            requests[0].contains(&escaped[1..escaped.len() - 1]),
            "the request lacks the dictionary line"
        );
        assert!(dictionary_line(Some("# only a comment\n")).is_err());
        // No file is the app's empty dictionary: the name alone, never an empty line.
        let (empty, n) = dictionary_line(None).unwrap();
        assert_eq!(n, 0);
        assert!(empty.contains("Hyper"), "{empty}");
        // The file AC-14's second thread run reads: ten terms, all in the line.
        let (line, n) = dictionary_line(Some(include_str!("../dictionary-ten.txt"))).unwrap();
        assert_eq!(n, 10);
        for term in ["Kubernetes", "Zentrix", "Hyper", "nginx"] {
            assert!(line.contains(term), "{term} not in {line}");
        }
    }

    // Option a: no classifier request; one stage 3 request offered every row's tools.
    #[tokio::test]
    async fn a_joined_setup_asks_once_with_every_tool() {
        let world = world();
        assert!(stage2::routed(&world, &routed_case()));
        let (base, handle) = testserver::serve(vec![tool_answer(
            "add_tasks",
            r#"{"tasks": [{"title": "call the plumber"}]}"#,
        )])
        .await;
        let setups = [Setup {
            label: "joined".to_owned(),
            option: "a, joined".to_owned(),
            router: Router::Joined,
            fields: chat(&base),
            remember: false,
        }];
        let opts = options(&world, &setups);
        let shared = Mutex::new(HashMap::new());
        let o = one(&opts, &setups[0], &routed_case(), 1, &shared, &[]).await;
        let requests = handle.await.unwrap();
        assert_eq!(requests.len(), 1);
        for tool in ["add_tasks", "create_event", "just_dictation"] {
            assert!(
                requests[0].contains(&format!("\"{tool}\"")),
                "{tool} not offered"
            );
        }
        assert_eq!(o.verdict, Verdict::Right);
        assert_eq!(o.stage2_ms, None);
        assert_eq!(o.stage2_tokens, TokenUsage::default());
        assert!(o.tools_offered > 5, "{}", o.tools_offered);
        assert_eq!(o.call.unwrap()["tool"], "add_tasks");
    }

    // #1037, R-1b: in a mail thread the joined request carries the app's thread line, the
    // draft_reply row's words; a separate setup's requests do not.
    #[tokio::test]
    async fn in_a_thread_only_the_joined_request_carries_the_thread_line() {
        let world = stage2::owner_world_in(true).unwrap();
        let call = r#"{"tasks": [{"title": "call the plumber"}]}"#;
        let routed = json!({"choices": [{"message": {"content": "tasks"}}],
            "usage": {"prompt_tokens": 300, "completion_tokens": 2}});
        let (base, handle) = testserver::serve(vec![
            tool_answer("add_tasks", call),
            testserver::ok("application/json", &routed.to_string()),
            tool_answer("add_tasks", call),
        ])
        .await;
        let setups = [
            Setup {
                label: "joined".to_owned(),
                option: "a, joined".to_owned(),
                router: Router::Joined,
                fields: chat(&base),
                remember: false,
            },
            Setup {
                label: "separate".to_owned(),
                option: "b, same model".to_owned(),
                router: Router::Words {
                    spec: "openai:gpt-6-luna:none".to_owned(),
                    model: Box::new(chat(&base)),
                },
                fields: chat(&base),
                remember: false,
            },
        ];
        let opts = options(&world, &setups);
        let shared = Mutex::new(HashMap::new());
        one(&opts, &setups[0], &routed_case(), 1, &shared, &[]).await;
        one(&opts, &setups[1], &routed_case(), 1, &shared, &[]).await;
        let requests = handle.await.unwrap();
        assert_eq!(requests.len(), 3);
        let line = "This chat is about one email thread. draft_reply: write a reply draft";
        assert!(
            requests[0].contains(line),
            "the joined request lacks the line"
        );
        assert!(!requests[1].contains(line) && !requests[2].contains(line));
    }

    // Two setups on one classifier: one stage 2 request, its time and tokens in both.
    #[tokio::test]
    async fn a_shared_classifier_is_asked_once_and_counted_in_each_setup() {
        let world = world();
        let routed = json!({"choices": [{"message": {"content": "tasks"}}],
            "usage": {"prompt_tokens": 300, "completion_tokens": 2}});
        let call = r#"{"tasks": [{"title": "call the plumber"}]}"#;
        let (base, handle) = testserver::serve(vec![
            testserver::ok("application/json", &routed.to_string()),
            tool_answer("add_tasks", call),
            tool_answer("add_tasks", call),
        ])
        .await;
        let setup = |label: &str| Setup {
            label: label.to_owned(),
            option: "separate".to_owned(),
            router: Router::Words {
                spec: "openai:gpt-6-luna:none".to_owned(),
                model: Box::new(chat(&base)),
            },
            fields: chat(&base),
            remember: false,
        };
        let setups = [setup("one"), setup("two")];
        let opts = options(&world, &setups);
        let shared = Mutex::new(HashMap::new());
        let first = one(&opts, &setups[0], &routed_case(), 1, &shared, &[]).await;
        let second = one(&opts, &setups[1], &routed_case(), 1, &shared, &[]).await;
        assert_eq!(handle.await.unwrap().len(), 3);
        assert_eq!(first.stage2_ms, second.stage2_ms);
        assert!(first.stage2_ms.is_some());
        assert_eq!(
            second.stage2_tokens,
            TokenUsage {
                input: 300,
                output: 2
            }
        );
        assert_eq!(second.verdict, Verdict::Right);
        // Stage 2 at Luna's price plus stage 3: (300 + 900) × 0.10 + (2 + 30) × 0.50 = 136.
        let luna = price("openai", "gpt-6-luna", &json!({})).unwrap();
        assert_eq!(per_thousand(&[&second], Some(&luna), Some(&luna)), "0.136");
    }

    // A rate limit is asked again and counted as a retry, not as a miss.
    #[tokio::test]
    async fn a_rate_limit_is_asked_again() {
        let world = world();
        let (base, handle) = testserver::serve(vec![
            testserver::response("429 Too Many Requests", "application/json", "{}"),
            tool_answer("add_tasks", r#"{"tasks": [{"title": "call the plumber"}]}"#),
        ])
        .await;
        let setups = [Setup {
            label: "joined".to_owned(),
            option: "a, joined".to_owned(),
            router: Router::Joined,
            fields: chat(&base),
            remember: false,
        }];
        let opts = options(&world, &setups);
        let shared = Mutex::new(HashMap::new());
        let o = one(&opts, &setups[0], &routed_case(), 1, &shared, &[]).await;
        assert_eq!(handle.await.unwrap().len(), 2);
        assert_eq!(o.verdict, Verdict::Right);
        assert_eq!(o.retries, 1);
    }

    fn world() -> World {
        stage2::owner_world().unwrap()
    }

    #[test]
    fn setups_name_their_option() {
        let luna = "openai:gpt-6-luna:none";
        assert_eq!(option_of(None, luna), "a, joined");
        assert_eq!(option_of(Some(luna), luna), "b, same model");
        assert_eq!(
            option_of(Some("openai-decisions:gpt-6-luna"), luna),
            "c, Decisions"
        );
        assert_eq!(
            option_of(Some("groq:openai/gpt-oss-20b:low"), luna),
            "today, cleanup model"
        );
    }

    #[test]
    fn a_spec_needs_its_shape() {
        let http = reqwest::Client::new();
        assert!(setup("sep:groq:openai/gpt-oss-20b:low", &http).is_err());
        assert!(setup("both:openai:gpt-6-luna:none", &http).is_err());
    }
}
