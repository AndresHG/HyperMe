//! The provider check (T-3 pull request 3 of `docs/plans/2026-12-10-test-system.md`, issue
//! #900): one short real call through each speech and cleanup provider of the app's built-in
//! catalogue, on change and before a release, never on a schedule. Run through
//! `scripts/provider-check.sh`, in the owner's terminal, on his yes:
//!
//! ```sh
//! scripts/provider-check.sh --plan [--only groq,speechmatics]
//! scripts/provider-check.sh --run --yes-cost <cents> [--only …]
//! ```
//!
//! - `plan` prints each provider, its cheapest priced model, the calls and the estimated cost in
//!   US cents from the catalogue's prices (`default-providers.toml`). It makes no network call
//!   and reads no key (AC-12).
//! - `run` refuses unless `--yes-cost` is at or above the most the run can cost (every cleanup
//!   answer at [`OUTPUT_CAP`]; the plan's "at most"), and refuses inside a CI job
//!   (`CI` or `GITHUB_ACTIONS` set): no provider key lives in GitHub (AC-13, AC-14). Keys come
//!   only from the dev copy's Keychain service, [`DEV_KEYS`] (`HyperMe Dev`), read-only, never
//!   from the installed app's `HyperMe` and never from the environment. A provider with no key
//!   there is "no key", never passed.
//! - Speech: the generated clip (`say`, made by the script, 24 kHz mono) through the app's own
//!   `any::speech`; passed when a transcript comes back. Cleanup: the first English and first
//!   Spanish text of the repository's invented set (`hyperme-quality/sets/formatting/raw.json`)
//!   through the app's own `any::cleanup`; passed when text comes back. A chat-completions stream
//!   that closes without `[DONE]` or a `finish_reason` is an error in the client itself
//!   (`llm/openai_chat.rs`, #641), so a pass means the stream ended properly (AC-15).
//! - OpenRouter is checked with an open-weight model, not the closed ones the catalogue lists
//!   there: our own runs never pay for those through it (`hyperme_core::own_runs`).
//! - Each provider is called with the config Settings would make for it (`choose_provider`):
//!   its own endpoint from the catalogue, and a reasoning effort its model takes.
//!   Exactly the planned calls, each with the planned model; every cleanup answer is capped
//!   at [`OUTPUT_CAP`] tokens, so the plan's "at most" bounds the cost. Keys reach `run` only
//!   as a [`DevKeys`], which only the dev copy's Keychain service can make.
//! - Unknown flags and a commit that is not a full hash are refused (2).
//! - It writes `docs/results/<date>-provider-check.md` (commit, each provider's result, the
//!   one-word reason of a failure and the timing; names and numbers only, a later run of the
//!   day below the earlier one) and, when `docs/results/candidates/<commit>.md` exists, appends
//!   `provider-check <passed|failed|not run> <that file>` to it. "passed" needs the whole
//!   catalogue to have run and passed: a provider with no key, or `--only`, makes it "not run".
//!
//! Exit codes: 0 passed, 1 a provider failed or the record could not be written, 2 usage, 3
//! not run (refused: CI, the cost, no clip, not a Mac; or not every provider ran). The
//! estimate is unmeasured until the first run.

use std::path::{Path, PathBuf};
use std::time::Instant;

use hyperme_core::config::{
    Config, DEFAULT_CONFIG, ModelEntry, ProviderEntry, Role, choose_provider,
};
use hyperme_core::own_runs::check_endpoint;
use hyperme_core::secrets::SecretStore;
use hyperme_core::traits::{CleanupProvider, ErrorKind, LiveSession, SpeechProvider};
use hyperme_providers::any;
use hyperme_providers::speechmatics::{MAX_CHUNK_SAMPLES, SAMPLE_RATE};

/// The dev copy's Keychain service: the only place `run` reads keys from.
#[cfg(target_os = "macos")]
const DEV_KEYS: &str = "HyperMe Dev";

/// The clip's length the estimate assumes, in seconds (the script's sentence is shorter).
const CLIP_SECONDS: f64 = 6.0;
/// The tokens one cleanup call is estimated to send and get back, thinking included: the
/// prompt with one short text in, the cleaned text and some thinking out. Unmeasured.
const TOKENS_IN: f64 = 1_500.0;
const TOKENS_OUT: f64 = 1_000.0;
/// The output limit each cleanup call of the check sends (thinking included), so the worst
/// case is bounded: no answer may cost more than this many output tokens.
const OUTPUT_CAP: u32 = 2_000;

/// The repository's invented texts (their folder's `SYNTHETIC` says none is real).
const TEXTS: &str = include_str!("../../hyperme-quality/sets/formatting/raw.json");

const NOT_RUN: i32 = 3;
const USAGE: &str = "usage: provider_check plan [--only a,b] | run --yes-cost <cents> \
     --clip <wav> --commit <sha> --root <repo> [--only a,b]";

/// One planned check: a provider in one role, with the model and calls it uses.
#[derive(Debug, Clone, PartialEq)]
struct Planned {
    provider: String,
    model: String,
    role: Role,
    calls: usize,
    /// `None` when the catalogue has no price for the model.
    cents: Option<f64>,
    /// The most it can cost: every cleanup answer at [`OUTPUT_CAP`].
    worst: Option<f64>,
}

impl Planned {
    fn role_name(&self) -> &'static str {
        match self.role {
            Role::Speech => "speech",
            _ => "cleanup",
        }
    }
}

/// The two texts each cleanup check sends: the set's first English and first Spanish text.
fn texts() -> Vec<String> {
    let set: serde_json::Map<String, serde_json::Value> =
        serde_json::from_str(TEXTS).unwrap_or_default();
    ["en-", "es-"]
        .iter()
        .filter_map(|lang| {
            set.iter()
                .find(|(id, _)| id.starts_with(lang))
                .and_then(|(_, text)| text.as_str().map(str::to_owned))
        })
        .collect()
}

fn speech_cents(model: &ModelEntry) -> Option<f64> {
    model
        .price_per_hour_usd
        .map(|hour| hour * CLIP_SECONDS / 3600.0 * 100.0)
}

fn cleanup_cents(model: &ModelEntry, calls: usize) -> Option<f64> {
    let (input, output) = (
        model.price_input_per_million_usd?,
        model.price_output_per_million_usd?,
    );
    Some(calls as f64 * (TOKENS_IN * input + TOKENS_OUT * output) / 1e6 * 100.0)
}

/// [`cleanup_cents`] with every answer at the cap.
fn cleanup_worst(model: &ModelEntry, calls: usize) -> Option<f64> {
    let (input, output) = (
        model.price_input_per_million_usd?,
        model.price_output_per_million_usd?,
    );
    Some(calls as f64 * (TOKENS_IN * input + f64::from(OUTPUT_CAP) * output) / 1e6 * 100.0)
}

/// The cheapest priced model of `entry` for `role`, or its first when none is priced.
fn pick(
    entry: &ProviderEntry,
    cents: impl Fn(&ModelEntry) -> Option<f64>,
) -> Option<(&ModelEntry, Option<f64>)> {
    let priced = entry
        .models
        .iter()
        .filter_map(|m| cents(m).map(|c| (m, Some(c))))
        .min_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
    priced.or_else(|| entry.models.first().map(|m| (m, None)))
}

/// The open-weight model the check uses on OpenRouter, where the catalogue lists closed ones
/// only. Its prices are the dearest host's of each kind, since OpenRouter picks the host:
/// openrouter.ai/api/v1/models/openai/gpt-oss-20b/endpoints.
fn open_weight_model() -> ModelEntry {
    ModelEntry {
        id: "openai/gpt-oss-20b".to_owned(),
        price_per_hour_usd: None,
        price_input_per_million_usd: Some(0.20),
        price_output_per_million_usd: Some(0.36),
        prices_checked: Some("2026-12-24".to_owned()),
        reasoning_effort: Vec::new(),
        reasoning: Vec::new(),
        reasoning_off: None,
        measured: None,
        tools: false,
        json_schema: false,
        commands: Vec::new(),
    }
}

/// `entry` with the models our own runs may call: its catalogue models, but on OpenRouter only
/// open-weight ones (`hyperme_core::own_runs`), or [`open_weight_model`] when it lists none.
fn own_entry(entry: &ProviderEntry) -> ProviderEntry {
    let mut own = entry.clone();
    own.models
        .retain(|m| check_endpoint(&entry.endpoint, &m.id).is_ok());
    if own.models.is_empty() && !entry.models.is_empty() {
        own.models.push(open_weight_model());
    }
    own
}

/// AC-12: every keyed speech and cleanup provider of the catalogue (or those `only` names),
/// with its model, calls and cost. No network, no key.
fn plan(config: &Config, only: &[String]) -> Vec<Planned> {
    let wanted = |id: &str| only.is_empty() || only.iter().any(|o| o == id);
    let texts = texts().len();
    let mut planned = Vec::new();
    for role in [Role::Speech, Role::Cleanup] {
        for (id, entry) in config.providers_for(role) {
            // A server on this Mac (no key) is not a paid provider and may not be running.
            if !entry.key_required || !wanted(id) {
                continue;
            }
            let entry = own_entry(entry);
            let (calls, picked) = match role {
                Role::Speech => (1, pick(&entry, speech_cents)),
                _ => (texts, pick(&entry, |m| cleanup_cents(m, texts))),
            };
            if let Some((model, cents)) = picked {
                let worst = match role {
                    Role::Speech => cents,
                    _ => cleanup_worst(model, calls),
                };
                planned.push(Planned {
                    provider: id.to_owned(),
                    model: model.id.clone(),
                    role,
                    calls,
                    cents,
                    worst,
                });
            }
        }
    }
    planned
}

/// The total in US cents, or `None` when a planned model has no price.
fn total(planned: &[Planned]) -> Option<f64> {
    planned.iter().map(|p| p.cents).sum()
}

/// The most the run can cost in US cents (every cleanup answer at [`OUTPUT_CAP`]): what
/// `--yes-cost` must cover. `None` when a planned model has no price.
fn bound(planned: &[Planned]) -> Option<f64> {
    planned.iter().map(|p| p.worst).sum()
}

fn plan_lines(planned: &[Planned]) -> Vec<String> {
    let mut lines: Vec<String> = planned
        .iter()
        .map(|p| {
            let cost = p
                .cents
                .map_or_else(|| "no price".to_owned(), |c| format!("{c:.3} US cents"));
            format!(
                "{} {} `{}`: {} call(s), {cost}",
                p.role_name(),
                p.provider,
                p.model,
                p.calls
            )
        })
        .collect();
    match (total(planned), bound(planned)) {
        (Some(cents), Some(most)) => {
            lines.push(format!("estimated total: {cents:.3} US cents"));
            lines.push(format!(
                "at most: {most:.3} US cents (each cleanup answer capped at {OUTPUT_CAP} \
                 tokens; pass --yes-cost {} or more)",
                most.ceil()
            ));
        }
        _ => lines.push("estimated total: unknown, a model has no price (use --only)".to_owned()),
    }
    lines
}

/// The process environment `run` looks at: only whether it is inside a CI job.
struct Env {
    ci: bool,
}

impl Env {
    fn from_process() -> Self {
        Self::from_lookup(|name| std::env::var(name).ok())
    }

    /// `CI` or `GITHUB_ACTIONS` set to anything marks a CI job.
    fn from_lookup(var: impl Fn(&str) -> Option<String>) -> Self {
        let set = |name: &str| var(name).is_some_and(|v| !v.is_empty());
        Env {
            ci: set("CI") || set("GITHUB_ACTIONS"),
        }
    }
}

/// The real calls, or a test's stand-ins.
trait Calls {
    async fn speech(
        &self,
        config: &Config,
        keys: &dyn SecretStore,
        pcm: &[i16],
    ) -> Result<String, ErrorKind>;
    /// `cap`: the answer's token limit, which the request must send.
    async fn cleanup(
        &self,
        config: &Config,
        keys: &dyn SecretStore,
        text: &str,
        cap: u32,
    ) -> Result<String, ErrorKind>;
}

/// The app's own providers, built by `any` from the config the check sets for each provider.
struct Real;

impl Calls for Real {
    async fn speech(
        &self,
        config: &Config,
        keys: &dyn SecretStore,
        pcm: &[i16],
    ) -> Result<String, ErrorKind> {
        let speech = any::speech(config, keys).map_err(|e| e.kind)?;
        let mut session = speech.open().await.map_err(|e| e.kind)?;
        for chunk in pcm.chunks(MAX_CHUNK_SAMPLES) {
            session.send_audio(chunk).await.map_err(|e| e.kind)?;
        }
        Ok(session.finish().await.map_err(|e| e.kind)?.text)
    }

    async fn cleanup(
        &self,
        config: &Config,
        keys: &dyn SecretStore,
        text: &str,
        cap: u32,
    ) -> Result<String, ErrorKind> {
        let cleaner = any::cleanup(config, keys)
            .map_err(|e| e.kind)?
            .with_output_cap(cap);
        let mut out = String::new();
        cleaner
            .clean(text, None, &mut |piece| out.push_str(piece))
            .await
            .map_err(|e| e.kind)?;
        Ok(out)
    }
}

/// One provider's result.
#[derive(Debug, PartialEq)]
enum Outcome {
    Passed,
    /// Why, in one word: the error's kind or "empty answer"; never the provider's message.
    Failed(&'static str),
    NoKey,
}

fn kind_word(kind: ErrorKind) -> &'static str {
    match kind {
        ErrorKind::Auth => "auth",
        ErrorKind::Network => "network",
        ErrorKind::Busy => "busy",
        ErrorKind::Limited => "limited",
        ErrorKind::TooLong => "too long",
        ErrorKind::Device => "device",
        ErrorKind::CutOff => "cut off",
        ErrorKind::Other => "other",
    }
}

/// A call's result as an outcome: an error's kind, or an empty answer, fails.
fn outcome(answer: Result<String, ErrorKind>) -> Outcome {
    match answer {
        Ok(text) if !text.trim().is_empty() => Outcome::Passed,
        Ok(_) => Outcome::Failed("empty answer"),
        Err(kind) => Outcome::Failed(kind_word(kind)),
    }
}

/// The app's config for one checked provider, made the way Settings makes it
/// (`choose_provider`): the catalogue's endpoint for that provider and a reasoning effort its
/// model takes, so a key only ever goes to its own provider's host. It starts from the
/// built-in config, the same one `cli` plans from: the check is of the built-in catalogue.
fn config_for(role: Role, provider: &str, model: &str) -> Result<Config, String> {
    let text = choose_provider(DEFAULT_CONFIG, role, provider, model).map_err(|e| e.to_string())?;
    Config::parse(&text, Path::new("default-config.toml")).map_err(|e| e.to_string())
}

#[derive(Debug)]
struct Ran {
    planned: Planned,
    result: Outcome,
    ms: u128,
}

/// What `run` was asked.
struct Run<'a> {
    only: Vec<String>,
    yes_cost: f64,
    pcm: &'a [i16],
    commit: String,
    root: PathBuf,
    date: String,
    /// Where a line goes as it happens, before the results: `main` writes it to stderr.
    notice: &'a dyn Fn(&str),
}

/// AC-13, AC-14: refuses in CI or below the estimate, then runs each planned check with keys
/// from `keys` only. The error is the words of a refusal (nothing ran).
async fn run(
    config: &Config,
    keys: &DevKeys,
    calls: &impl Calls,
    env: &Env,
    ask: &Run<'_>,
) -> Result<Vec<Ran>, String> {
    if env.ci {
        return Err(
            "refused: provider checks never run in a CI job (no provider key in GitHub)".to_owned(),
        );
    }
    let planned = plan(config, &ask.only);
    if planned.is_empty() {
        return Err("refused: no provider to check".to_owned());
    }
    let Some(most) = bound(&planned) else {
        return Err("refused: a planned model has no price; leave it out with --only".to_owned());
    };
    // The yes covers the most the run can cost, not the estimate (AC-13 as amended after #903).
    if ask.yes_cost < most {
        return Err(format!(
            "refused: the run may cost up to {most:.3} US cents, above --yes-cost {}",
            ask.yes_cost
        ));
    }
    if ask.pcm.is_empty() {
        return Err("refused: the clip has no audio".to_owned());
    }
    let texts = texts();
    if texts.len() != 2 {
        return Err("refused: the invented set has no English and Spanish text".to_owned());
    }
    // The first key read may wait on a macOS dialog; without this line it looks like a hang.
    (ask.notice)(&format!(
        "reading keys from {} (read-only); macOS may ask to allow access: answer its dialog",
        keys.service()
    ));
    let keys = keys.store();
    let mut ran = Vec::new();
    for p in planned {
        if !any::key_ready(config, &p.provider, keys) {
            ran.push(Ran {
                planned: p,
                result: Outcome::NoKey,
                ms: 0,
            });
            continue;
        }
        let Ok(config) = config_for(p.role, &p.provider, &p.model) else {
            ran.push(Ran {
                planned: p,
                result: Outcome::Failed("config"),
                ms: 0,
            });
            continue;
        };
        let started = Instant::now();
        let result = match p.role {
            Role::Speech => outcome(calls.speech(&config, keys, ask.pcm).await),
            _ => {
                let mut result = Outcome::Passed;
                for text in &texts {
                    let one = outcome(calls.cleanup(&config, keys, text, OUTPUT_CAP).await);
                    if result == Outcome::Passed {
                        result = one;
                    }
                }
                result
            }
        };
        ran.push(Ran {
            planned: p,
            result,
            ms: started.elapsed().as_millis(),
        });
    }
    Ok(ran)
}

/// The run's overall word for the candidate record. "passed" only when the whole catalogue
/// was planned (no `--only`) and every provider ran and passed: R-4 reads this word for any
/// provider file, so a provider left out or without a key makes it "not run".
fn verdict(ran: &[Ran], whole: bool) -> &'static str {
    if ran.iter().any(|r| matches!(r.result, Outcome::Failed(_))) {
        "failed"
    } else if whole && !ran.is_empty() && ran.iter().all(|r| r.result == Outcome::Passed) {
        "passed"
    } else {
        "not run"
    }
}

fn result_lines(ran: &[Ran]) -> Vec<String> {
    ran.iter()
        .map(|r| {
            let word = match r.result {
                Outcome::Passed => "passed".to_owned(),
                Outcome::Failed(why) => format!("failed ({why})"),
                Outcome::NoKey => "no key".to_owned(),
            };
            format!(
                "{} {} `{}`: {word}, {} ms",
                r.planned.role_name(),
                r.planned.provider,
                r.planned.model,
                r.ms
            )
        })
        .collect()
}

/// AC-13: the results file, and the candidate record's line when that record exists. Returns
/// the results file's path relative to `root`.
fn record(ask: &Run<'_>, ran: &[Ran]) -> std::io::Result<String> {
    let relative = format!("docs/results/{}-provider-check.md", ask.date);
    let path = ask.root.join(&relative);
    std::fs::create_dir_all(path.parent().unwrap_or(Path::new(".")))?;
    let word = verdict(ran, ask.only.is_empty());
    // A later run on the same day is added below the earlier one, never over it.
    let mut text = if path.exists() {
        "\n".to_owned()
    } else {
        format!("# Provider check, {}\n\n", ask.date)
    };
    text.push_str(&format!("Commit: {}\nResult: {word}\n\n", ask.commit));
    for line in result_lines(ran) {
        text.push_str(&format!("- {line}\n"));
    }
    {
        use std::io::Write;
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)?;
        file.write_all(text.as_bytes())?;
    }
    let candidate = ask
        .root
        .join(format!("docs/results/candidates/{}.md", ask.commit));
    if candidate.is_file() {
        use std::io::Write;
        let mut file = std::fs::OpenOptions::new().append(true).open(candidate)?;
        writeln!(file, "provider-check {word} {relative}")?;
    }
    Ok(relative)
}

/// 16-bit mono PCM from a WAV file at [`SAMPLE_RATE`], as `say --data-format=LEI16@24000`
/// writes it; anything else is refused.
fn read_wav(bytes: &[u8]) -> Result<Vec<i16>, &'static str> {
    if bytes.len() < 12 || &bytes[..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err("the clip is not a WAV file");
    }
    let mut at = 12;
    let mut format_ok = false;
    while at + 8 <= bytes.len() {
        let id = &bytes[at..at + 4];
        let size = u32::from_le_bytes([bytes[at + 4], bytes[at + 5], bytes[at + 6], bytes[at + 7]])
            as usize;
        let body = bytes
            .get(at + 8..at + 8 + size)
            .ok_or("the clip is cut short")?;
        if id == b"fmt " {
            let u16_at = |i: usize| u16::from_le_bytes([body[i], body[i + 1]]);
            if body.len() < 16 {
                return Err("the clip's format is cut short");
            }
            let rate = u32::from_le_bytes([body[4], body[5], body[6], body[7]]);
            format_ok = u16_at(0) == 1 && u16_at(2) == 1 && rate == SAMPLE_RATE && u16_at(14) == 16;
        } else if id == b"data" {
            if !format_ok {
                return Err("the clip must be 16-bit mono PCM at 24 kHz");
            }
            return Ok(body
                .as_chunks::<2>()
                .0
                .iter()
                .map(|b| i16::from_le_bytes(*b))
                .collect());
        }
        at += 8 + size + size % 2;
    }
    Err("the clip has no audio")
}

mod dev_keys {
    //! The only key store `run` takes. Its fields are private to this module, and outside the
    //! tests the one way to make one is [`DevKeys::keychain`]: the dev copy's Keychain service,
    //! read-only. So `main` cannot hand `run` the installed app's `HyperMe`, or any other.

    use hyperme_core::secrets::SecretStore;

    pub struct DevKeys {
        store: Box<dyn SecretStore>,
        service: String,
        read_only: bool,
    }

    impl DevKeys {
        /// The dev copy's keys ([`super::DEV_KEYS`]), read-only.
        #[cfg(target_os = "macos")]
        pub fn keychain() -> Self {
            let store = hyperme_platform::keychain::KeychainStore::with_service(super::DEV_KEYS)
                .read_only();
            DevKeys {
                service: store.service().to_owned(),
                read_only: store.is_read_only(),
                store: Box::new(store),
            }
        }

        /// A test's memory store.
        #[cfg(test)]
        pub fn stand_in(store: impl SecretStore + 'static) -> Self {
            DevKeys {
                store: Box::new(store),
                service: "stand-in".to_owned(),
                read_only: true,
            }
        }

        pub fn store(&self) -> &dyn SecretStore {
            self.store.as_ref()
        }

        pub fn service(&self) -> &str {
            &self.service
        }

        pub fn is_read_only(&self) -> bool {
            self.read_only
        }
    }
}

use dev_keys::DevKeys;

/// The keys `main` gives `cli`: the dev copy's on a Mac, none elsewhere (the run refuses).
fn main_keys() -> Option<DevKeys> {
    #[cfg(target_os = "macos")]
    return Some(DevKeys::keychain());
    #[cfg(not(target_os = "macos"))]
    None
}

fn only(value: &str) -> Vec<String> {
    value
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Everything `main` does but print. An error is the exit code and words.
async fn cli(
    args: &[String],
    env: &Env,
    keys: Option<&DevKeys>,
    calls: &impl Calls,
    date: &str,
) -> Result<Vec<String>, (i32, String)> {
    let config = Config::default();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let mut flags = std::collections::BTreeMap::new();
    let Some((cmd, rest)) = args.split_first() else {
        return Err((2, USAGE.to_owned()));
    };
    let mut rest = rest.iter();
    while let Some(flag) = rest.next() {
        let value = rest.next().ok_or((2, USAGE.to_owned()))?;
        if !flag.starts_with("--") || flags.insert(*flag, *value).is_some() {
            return Err((2, USAGE.to_owned()));
        }
    }
    let wanted = only(flags.get("--only").copied().unwrap_or_default());
    match *cmd {
        "plan" if flags.keys().all(|f| *f == "--only") => Ok(plan_lines(&plan(&config, &wanted))),
        "run" => {
            let known = ["--yes-cost", "--clip", "--commit", "--root", "--only"];
            if !flags.keys().all(|f| known.contains(f)) {
                return Err((2, USAGE.to_owned()));
            }
            let (Some(cost), Some(clip), Some(commit), Some(root)) = (
                flags.get("--yes-cost"),
                flags.get("--clip"),
                flags.get("--commit"),
                flags.get("--root"),
            ) else {
                return Err((2, USAGE.to_owned()));
            };
            // The commit names a file under docs/results/candidates/: a full hash only.
            if commit.len() != 40 || !commit.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err((2, USAGE.to_owned()));
            }
            let yes_cost: f64 = cost
                .parse()
                .ok()
                .filter(|c: &f64| c.is_finite() && *c >= 0.0)
                .ok_or((2, USAGE.to_owned()))?;
            let Some(keys) = keys else {
                return Err((
                    NOT_RUN,
                    "refused: provider checks run on the owner's Mac".to_owned(),
                ));
            };
            let bytes =
                std::fs::read(clip).map_err(|_| (NOT_RUN, "refused: no clip".to_owned()))?;
            let pcm = read_wav(&bytes).map_err(|w| (NOT_RUN, format!("refused: {w}")))?;
            let ask = Run {
                only: wanted,
                yes_cost,
                pcm: &pcm,
                commit: (*commit).to_owned(),
                root: PathBuf::from(root),
                date: date.to_owned(),
                notice: &|line: &str| eprintln!("{line}"),
            };
            let ran = run(&config, keys, calls, env, &ask)
                .await
                .map_err(|w| (NOT_RUN, w))?;
            let mut lines = vec![format!(
                "keys: {}{}",
                keys.service(),
                if keys.is_read_only() {
                    ", read-only"
                } else {
                    ""
                }
            )];
            lines.extend(result_lines(&ran));
            let word = verdict(&ran, ask.only.is_empty());
            let written = record(&ask, &ran);
            match &written {
                Ok(path) => lines.push(format!("written: {path}")),
                Err(_) => lines.push("the results file could not be written".to_owned()),
            }
            lines.push(format!("result: {word}"));
            match (word, written) {
                ("failed", _) | (_, Err(_)) => Err((1, lines.join("\n"))),
                ("not run", _) => Err((NOT_RUN, lines.join("\n"))),
                _ => Ok(lines),
            }
        }
        _ => Err((2, USAGE.to_owned())),
    }
}

fn today() -> String {
    std::process::Command::new("date")
        .arg("+%F")
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|d| d.trim().to_owned())
        .unwrap_or_else(|| "undated".to_owned())
}

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let keys = main_keys();
    match cli(&args, &Env::from_process(), keys.as_ref(), &Real, &today()).await {
        Ok(lines) => lines.iter().for_each(|l| println!("{l}")),
        Err((code, words)) => {
            eprintln!("{words}");
            std::process::exit(code);
        }
    }
}

/// The crate's own local OpenAI-compatible server for tests (`tests/chat_server`).
#[cfg(test)]
#[path = "../tests/chat_server/mod.rs"]
mod chat_server;

#[cfg(test)]
mod tests {
    //! Stand-in providers and a memory key store: no network, no key, no Keychain. Each test
    //! names the criterion of issue #900 it proves.

    use std::collections::BTreeMap;
    use std::sync::Mutex;

    use hyperme_core::secrets::SecretError;

    use super::*;

    #[derive(Default)]
    struct Keys(BTreeMap<String, String>);

    impl Keys {
        fn dev(self) -> DevKeys {
            DevKeys::stand_in(self)
        }

        fn with(names: &[&str]) -> Self {
            Keys(
                names
                    .iter()
                    .map(|n| ((*n).to_owned(), "invented-key".to_owned()))
                    .collect(),
            )
        }
    }

    impl SecretStore for Keys {
        fn get(&self, account: &str) -> Result<Option<String>, SecretError> {
            Ok(self.0.get(account).cloned())
        }
        fn set(&self, _: &str, _: &str) -> Result<(), SecretError> {
            panic!("the check never saves a key")
        }
        fn delete(&self, _: &str) -> Result<(), SecretError> {
            panic!("the check never removes a key")
        }
    }

    /// Records each call as `role provider`; providers in `failing` fail, an empty answer for
    /// those in `empty`.
    #[derive(Default)]
    struct StandIn {
        failing: Vec<&'static str>,
        /// Cleanup fails for the set's first text only.
        fail_first_text: bool,
        empty: Vec<&'static str>,
        seen: Mutex<Vec<String>>,
        /// Each call, as the config and arguments handed it.
        configs: Mutex<Vec<Call>>,
    }

    /// One call a stand-in received.
    #[derive(Clone, Debug)]
    struct Call {
        role: Role,
        provider: String,
        model: String,
        endpoint: String,
        effort: String,
        cap: Option<u32>,
    }

    impl StandIn {
        fn answer(&self, role: &str, provider: &str) -> Result<String, ErrorKind> {
            self.seen.lock().unwrap().push(format!("{role} {provider}"));
            if self.failing.contains(&provider) {
                Err(ErrorKind::Other)
            } else if self.empty.contains(&provider) {
                Ok(String::new())
            } else {
                Ok("Invented answer.".to_owned())
            }
        }
        fn seen(&self) -> Vec<String> {
            self.seen.lock().unwrap().clone()
        }
    }

    impl Calls for StandIn {
        async fn speech(
            &self,
            config: &Config,
            _: &dyn SecretStore,
            pcm: &[i16],
        ) -> Result<String, ErrorKind> {
            assert!(!pcm.is_empty());
            let s = &config.speech;
            self.configs.lock().unwrap().push(Call {
                role: Role::Speech,
                provider: s.provider.clone(),
                model: s.model.clone(),
                endpoint: s.endpoint.clone(),
                effort: String::new(),
                cap: None,
            });
            self.answer("speech", &config.speech.provider)
        }
        async fn cleanup(
            &self,
            config: &Config,
            _: &dyn SecretStore,
            text: &str,
            cap: u32,
        ) -> Result<String, ErrorKind> {
            assert!(texts().iter().any(|t| t == text));
            let c = &config.cleanup;
            self.configs.lock().unwrap().push(Call {
                role: Role::Cleanup,
                provider: c.provider.clone(),
                model: c.model.clone(),
                endpoint: c.endpoint.clone(),
                effort: c.reasoning_effort.clone(),
                cap: Some(cap),
            });
            if self.fail_first_text && text == texts()[0] {
                return Err(ErrorKind::Other);
            }
            self.answer("cleanup", &config.cleanup.provider)
        }
    }

    fn no_ci() -> Env {
        Env { ci: false }
    }

    fn ask<'a>(only: &[&str], yes_cost: f64, pcm: &'a [i16], root: &Path) -> Run<'a> {
        Run {
            only: only.iter().map(|s| (*s).to_owned()).collect(),
            yes_cost,
            pcm,
            commit: "0123abc".to_owned(),
            root: root.to_owned(),
            date: "2026-12-11".to_owned(),
            notice: &|_: &str| {},
        }
    }

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!(
                "hyperme-provider-check-{name}-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
            std::fs::create_dir_all(&dir).unwrap();
            TempDir(dir)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    const PCM: [i16; 4] = [1, -1, 2, -2];
    const COMMIT: &str = "0123456789abcdef0123456789abcdef01234567";

    /// A stand-in catalogue entry's priced model, for the cost arithmetic.
    fn priced(hour: Option<f64>, input: Option<f64>, output: Option<f64>) -> ModelEntry {
        let config = Config::default();
        let mut model = config.provider("groq").unwrap().models[0].clone();
        model.price_per_hour_usd = hour;
        model.price_input_per_million_usd = input;
        model.price_output_per_million_usd = output;
        model
    }

    /// AC-12: the plan names each keyed speech and cleanup provider of the catalogue with a
    /// model, its calls and a cost from the catalogue's prices, plus the total; servers on this
    /// Mac (no key) are left out. It takes no key and no network: it is a pure function of the
    /// config.
    #[test]
    fn ac12_the_plan_lists_providers_calls_and_cost_from_the_catalogue() {
        let config = Config::default();
        let planned = plan(&config, &[]);
        let speech: Vec<&str> = planned
            .iter()
            .filter(|p| p.role == Role::Speech)
            .map(|p| p.provider.as_str())
            .collect();
        assert!(speech.contains(&"speechmatics"), "{speech:?}");
        assert!(
            planned
                .iter()
                .any(|p| p.role == Role::Cleanup && p.provider == "groq")
        );
        for p in &planned {
            let entry = own_entry(config.provider(&p.provider).unwrap());
            assert!(entry.key_required, "{}", p.provider);
            assert!(entry.models.iter().any(|m| m.id == p.model));
        }
        let groq = planned.iter().find(|p| p.provider == "groq").unwrap();
        assert_eq!(groq.calls, 2);
        let model = config
            .provider("groq")
            .unwrap()
            .models
            .iter()
            .find(|m| m.id == groq.model);
        assert_eq!(groq.cents, cleanup_cents(model.unwrap(), 2));
        // The bound: every answer at the cap; above the estimate, and said in the plan.
        assert_eq!(groq.worst, cleanup_worst(model.unwrap(), 2));
        assert!(groq.worst.unwrap() > groq.cents.unwrap());
        let speech = planned
            .iter()
            .find(|p| p.provider == "speechmatics")
            .unwrap();
        assert_eq!(speech.worst, speech.cents);
        let lines = plan_lines(&planned);
        assert_eq!(lines.len(), planned.len() + 2);
        let worst: f64 = planned.iter().map(|p| p.worst.unwrap()).sum();
        assert_eq!(bound(&planned), Some(worst));
        assert!(lines[planned.len()].starts_with("estimated total: "));
        assert_eq!(
            lines[planned.len() + 1],
            format!(
                "at most: {worst:.3} US cents (each cleanup answer capped at {OUTPUT_CAP} \
                 tokens; pass --yes-cost {} or more)",
                worst.ceil()
            )
        );
        assert!(
            lines
                .iter()
                .any(|l| l.starts_with("speech speechmatics `melia-1`: 1 call(s), "))
        );
    }

    /// Owner's rule of 24 December 2026: OpenRouter is still checked, with an open-weight model
    /// and never one of the closed ones the catalogue lists there for users.
    #[test]
    fn openrouter_is_checked_with_an_open_weight_model() {
        let planned = plan(&Config::default(), &["openrouter".to_owned()]);
        assert_eq!(planned.len(), 1, "{planned:?}");
        assert_eq!(planned[0].model, "openai/gpt-oss-20b");
        assert!(planned[0].worst.is_some());
    }

    /// AC-12: the cost arithmetic: an hour's price over the clip's seconds, and per-million
    /// prices over the estimated tokens, in US cents; the cheapest priced model is picked; an
    /// unpriced model makes the total unknown.
    #[test]
    fn ac12_cost_comes_from_the_prices_and_an_unpriced_model_makes_it_unknown() {
        let hour = priced(Some(0.36), None, None);
        assert!((speech_cents(&hour).unwrap() - 0.06).abs() < 1e-9);
        let chat = priced(None, Some(1.0), Some(2.0));
        let expected = 2.0 * (TOKENS_IN * 1.0 + TOKENS_OUT * 2.0) / 1e6 * 100.0;
        assert!((cleanup_cents(&chat, 2).unwrap() - expected).abs() < 1e-9);
        assert_eq!(cleanup_cents(&priced(None, Some(1.0), None), 2), None);

        let mut entry = Config::default().provider("groq").unwrap().clone();
        let mut cheap = priced(None, Some(0.01), Some(0.01));
        cheap.id = "cheap".to_owned();
        let mut dear = priced(None, Some(9.0), Some(9.0));
        dear.id = "dear".to_owned();
        entry.models = vec![dear, cheap];
        assert_eq!(pick(&entry, |m| cleanup_cents(m, 2)).unwrap().0.id, "cheap");

        let mut planned = plan(&Config::default(), &["groq".to_owned()]);
        assert!(total(&planned).is_some());
        planned[0].cents = None;
        assert_eq!(total(&planned), None);
        // The plan's --yes-cost hint is the bound's, not the estimate's.
        let mut two = plan(&Config::default(), &["groq".to_owned()]);
        two[0].cents = Some(0.5);
        two[0].worst = Some(3.2);
        assert!(
            plan_lines(&two)
                .last()
                .unwrap()
                .ends_with("pass --yes-cost 4 or more)")
        );
        assert!(plan_lines(&planned).last().unwrap().contains("unknown"));
    }

    /// AC-12: the plan through `cli`, with `--only`; a key store that panics on any read
    /// proves the plan reads no key.
    #[tokio::test]
    async fn ac12_plan_through_cli_reads_no_key() {
        struct NoReads;
        impl SecretStore for NoReads {
            fn get(&self, _: &str) -> Result<Option<String>, SecretError> {
                panic!("the plan reads no key")
            }
            fn set(&self, _: &str, _: &str) -> Result<(), SecretError> {
                panic!()
            }
            fn delete(&self, _: &str) -> Result<(), SecretError> {
                panic!()
            }
        }
        let args: Vec<String> = ["plan", "--only", "groq"]
            .iter()
            .map(|a| (*a).to_owned())
            .collect();
        let stand_in = StandIn::default();
        let lines = cli(
            &args,
            &no_ci(),
            Some(&DevKeys::stand_in(NoReads)),
            &stand_in,
            "2026-12-11",
        )
        .await
        .unwrap();
        assert_eq!(lines.len(), 3);
        assert!(lines[0].starts_with("cleanup groq "), "{lines:?}");
        assert!(stand_in.seen().is_empty());
    }

    /// AC-13 (amended after #903): `run` refuses when `--yes-cost` is below the most the run can
    /// cost, even at or above the estimate, before any call; at the bound, it runs.
    #[tokio::test]
    async fn ac13_run_refuses_below_the_bound_and_runs_at_it() {
        let dir = TempDir::new("cost");
        let config = Config::default();
        let planned = plan(&config, &["groq".to_owned()]);
        let (estimate, most) = (total(&planned).unwrap(), bound(&planned).unwrap());
        assert!(estimate < most);
        let stand_in = StandIn::default();
        let keys = Keys::with(&["groq"]).dev();
        let at_estimate = ask(&["groq"], estimate, &PCM, &dir.0);
        let refused = run(&config, &keys, &stand_in, &no_ci(), &at_estimate).await;
        assert!(refused.unwrap_err().contains("above --yes-cost"));
        let below = ask(&["groq"], most - 0.0001, &PCM, &dir.0);
        let refused = run(&config, &keys, &stand_in, &no_ci(), &below).await;
        assert!(refused.unwrap_err().contains("above --yes-cost"));
        assert!(stand_in.seen().is_empty());
        let at = ask(&["groq"], most, &PCM, &dir.0);
        let ran = run(&config, &keys, &stand_in, &no_ci(), &at).await.unwrap();
        assert_eq!(ran.len(), 1);
        assert_eq!(ran[0].result, Outcome::Passed);
        assert_eq!(stand_in.seen(), ["cleanup groq", "cleanup groq"]);
    }

    /// A run says where it reads keys, and that macOS may ask, before its first key read: a
    /// dialog waiting on the owner must not look like a hang (the first live run, after #904).
    #[tokio::test]
    async fn ac14_the_run_says_it_reads_keys_before_the_first_read() {
        use std::sync::{Arc, Mutex};
        struct Logged(Arc<Mutex<Vec<String>>>);
        impl SecretStore for Logged {
            fn get(&self, account: &str) -> Result<Option<String>, SecretError> {
                self.0.lock().unwrap().push(format!("read {account}"));
                Ok(None)
            }
            fn set(&self, _: &str, _: &str) -> Result<(), SecretError> {
                panic!()
            }
            fn delete(&self, _: &str) -> Result<(), SecretError> {
                panic!()
            }
        }
        let dir = TempDir::new("notice");
        let log = Arc::new(Mutex::new(Vec::new()));
        let keys = DevKeys::stand_in(Logged(log.clone()));
        let into = log.clone();
        let notice = move |line: &str| into.lock().unwrap().push(line.to_owned());
        let mut asked = ask(&["groq"], 100.0, &PCM, &dir.0);
        asked.notice = &notice;
        run(
            &Config::default(),
            &keys,
            &StandIn::default(),
            &no_ci(),
            &asked,
        )
        .await
        .unwrap();
        let log = log.lock().unwrap().clone();
        assert_eq!(
            log[0],
            "reading keys from stand-in (read-only); macOS may ask to allow access: answer its dialog"
        );
        assert!(
            log.len() > 1 && log[1..].iter().all(|l| l.starts_with("read ")),
            "{log:?}"
        );
    }

    /// AC-13: each provider's pass or fail: a failed call or an empty answer fails, a provider
    /// with no key is "no key" and never called; speech gets the clip.
    #[tokio::test]
    async fn ac13_each_provider_passes_fails_or_has_no_key() {
        let dir = TempDir::new("each");
        let config = Config::default();
        let only = ["speechmatics", "groq", "openai", "openrouter"];
        let planned = plan(&config, &only.map(str::to_owned));
        let cost = bound(&planned).unwrap();
        let stand_in = StandIn {
            failing: vec!["groq"],
            empty: vec!["openai"],
            ..StandIn::default()
        };
        let keys = Keys::with(&["speechmatics", "groq", "openai"]).dev();
        let ran = run(
            &config,
            &keys,
            &stand_in,
            &no_ci(),
            &ask(&only, cost, &PCM, &dir.0),
        )
        .await
        .unwrap();
        let by = |provider: &str, role: Role| {
            ran.iter()
                .find(|r| r.planned.provider == provider && r.planned.role == role)
                .map(|r| &r.result)
        };
        assert_eq!(by("speechmatics", Role::Speech), Some(&Outcome::Passed));
        assert_eq!(by("groq", Role::Cleanup), Some(&Outcome::Failed("other")));
        assert_eq!(
            by("openai", Role::Cleanup),
            Some(&Outcome::Failed("empty answer"))
        );
        assert_eq!(by("openrouter", Role::Cleanup), Some(&Outcome::NoKey));
        assert!(!stand_in.seen().iter().any(|s| s.ends_with("openrouter")));
        assert_eq!(verdict(&ran, true), "failed");
        let lines = result_lines(&ran);
        assert!(
            lines
                .iter()
                .any(|l| l.contains("groq `") && l.contains(": failed (other), "))
        );
    }

    /// AC-13: an empty transcript fails speech; one failing text of two fails cleanup; an
    /// empty clip and an unpriced model refuse the run before any call.
    #[tokio::test]
    async fn ac13_partial_answers_fail_and_unknown_cost_or_no_audio_refuse() {
        let dir = TempDir::new("partial");
        let config = Config::default();
        let keys = Keys::with(&["speechmatics", "groq"]).dev();
        let stand_in = StandIn {
            empty: vec!["speechmatics"],
            fail_first_text: true,
            ..StandIn::default()
        };
        let ran = run(
            &config,
            &keys,
            &stand_in,
            &no_ci(),
            &ask(&["speechmatics", "groq"], 100.0, &PCM, &dir.0),
        )
        .await
        .unwrap();
        assert!(
            ran.iter().all(|r| matches!(r.result, Outcome::Failed(_))),
            "{ran:?}"
        );

        let stand_in = StandIn::default();
        let refused = run(
            &config,
            &keys,
            &stand_in,
            &no_ci(),
            &ask(&["groq"], 100.0, &[], &dir.0),
        )
        .await;
        assert!(refused.unwrap_err().contains("no audio"));
        let mut unpriced = config.clone();
        for model in &mut unpriced.providers.get_mut("groq").unwrap().models {
            model.price_input_per_million_usd = None;
        }
        let refused = run(
            &unpriced,
            &keys,
            &stand_in,
            &no_ci(),
            &ask(&["groq"], 100.0, &PCM, &dir.0),
        )
        .await;
        assert!(refused.unwrap_err().contains("no price"));
        assert!(stand_in.seen().is_empty());
    }

    /// AC-12: a provider that needs no key (a server on this Mac) is never planned.
    #[test]
    fn ac12_a_keyless_server_is_not_planned() {
        let mut config = Config::default();
        let mut local = config.provider("groq").unwrap().clone();
        local.key_required = false;
        config.providers.insert("local-test".to_owned(), local);
        assert!(
            plan(&config, &[])
                .iter()
                .all(|p| p.provider != "local-test")
        );
        assert!(plan(&config, &["local-test".to_owned()]).is_empty());
    }

    /// AC-13: the results file holds the commit, each provider's result and timing, and no
    /// text or key; the candidate record gets one line when it exists, and is not made when
    /// it does not.
    #[tokio::test]
    async fn ac13_the_results_file_and_the_candidate_line() {
        let dir = TempDir::new("record");
        let config = Config::default();
        let keys = Keys::with(&["groq"]).dev();
        let only = ["groq", "openrouter"];
        let cost = bound(&plan(&config, &only.map(str::to_owned))).unwrap();
        let ask = ask(&only, cost, &PCM, &dir.0);
        let ran = run(&config, &keys, &StandIn::default(), &no_ci(), &ask)
            .await
            .unwrap();
        let candidates = dir.0.join("docs/results/candidates");
        assert_eq!(
            record(&ask, &ran).unwrap(),
            "docs/results/2026-12-11-provider-check.md"
        );
        assert!(!candidates.exists());
        let text = std::fs::read_to_string(dir.0.join("docs/results/2026-12-11-provider-check.md"))
            .unwrap();
        // A run of some providers, one with no key, is "not run": R-4 cannot take it as a
        // check of the providers it left out.
        assert!(text.contains("Commit: 0123abc") && text.contains("Result: not run"));
        assert!(text.contains("cleanup groq `") && text.contains(": passed, "));
        assert!(text.contains("cleanup openrouter `") && text.contains(": no key, 0 ms"));
        for leak in ["invented-key", "Invented answer", &texts()[0]] {
            assert!(!text.contains(leak), "{leak}");
        }

        std::fs::create_dir_all(&candidates).unwrap();
        std::fs::write(candidates.join("0123abc.md"), "update-test passed x\n").unwrap();
        record(&ask, &ran).unwrap();
        let line = std::fs::read_to_string(candidates.join("0123abc.md")).unwrap();
        assert_eq!(
            line,
            "update-test passed x\nprovider-check not run docs/results/2026-12-11-provider-check.md\n"
        );
        // The second run of the day is added below the first, not over it.
        let text = std::fs::read_to_string(dir.0.join("docs/results/2026-12-11-provider-check.md"))
            .unwrap();
        assert_eq!(text.matches("Commit: 0123abc").count(), 2);
        assert_eq!(text.matches("# Provider check").count(), 1);
        assert_eq!(verdict(&[], true), "not run");
    }

    /// A key for every provider the whole plan names.
    fn all_keys() -> Keys {
        let config = Config::default();
        let accounts: Vec<String> = plan(&config, &[])
            .iter()
            .map(|p| config.key_account(&p.provider).to_owned())
            .collect();
        Keys::with(&accounts.iter().map(String::as_str).collect::<Vec<_>>())
    }

    /// AC-13, AC-14: each provider is called with the catalogue's endpoint for that provider,
    /// so its key goes to its own host and never to the default provider's, and cleanup with a
    /// reasoning effort its model takes. A whole run where every provider passed is "passed".
    #[tokio::test]
    async fn ac13_each_provider_gets_its_own_endpoint_and_an_effort_it_takes() {
        let dir = TempDir::new("endpoint");
        let config = Config::default();
        let stand_in = StandIn::default();
        let ran = run(
            &config,
            &all_keys().dev(),
            &stand_in,
            &no_ci(),
            &ask(&[], 100.0, &PCM, &dir.0),
        )
        .await
        .unwrap();
        assert!(ran.iter().all(|r| r.result == Outcome::Passed), "{ran:?}");
        assert_eq!(verdict(&ran, true), "passed");
        // The same whole run with one provider short of a key is "not run".
        let mut short = all_keys();
        short.0.remove(config.key_account("groq"));
        let ran_short = run(
            &config,
            &short.dev(),
            &StandIn::default(),
            &no_ci(),
            &ask(&[], 100.0, &PCM, &dir.0),
        )
        .await
        .unwrap();
        assert_eq!(verdict(&ran_short, true), "not run");
        let configs = stand_in.configs.lock().unwrap().clone();
        let planned = plan(&config, &[]);
        assert!(planned.iter().filter(|p| p.provider != "groq").count() >= 4);
        assert_eq!(
            configs.len(),
            planned.iter().map(|p| p.calls).sum::<usize>()
        );
        for p in &planned {
            let entry = own_entry(config.provider(&p.provider).unwrap());
            let seen: Vec<_> = configs
                .iter()
                .filter(|c| c.provider == p.provider && c.role == p.role)
                .collect();
            // Exactly the planned calls, each with the planned model: the estimate holds.
            assert_eq!(seen.len(), p.calls, "{}", p.provider);
            for call in seen {
                assert_eq!(call.model, p.model, "{}", p.provider);
                assert_eq!(call.endpoint, entry.endpoint, "{}", p.provider);
                if p.role == Role::Cleanup {
                    assert_eq!(call.cap, Some(OUTPUT_CAP));
                    let model = entry.models.iter().find(|m| m.id == p.model).unwrap();
                    let effort = &call.effort;
                    assert!(
                        model.reasoning_effort.contains(effort)
                            || (model.reasoning_effort.is_empty() && effort == "off"),
                        "{} `{}`: {effort}",
                        p.provider,
                        p.model
                    );
                }
            }
        }
    }

    /// AC-14: inside a CI job the run refuses before any key is read or any call made, and a
    /// key in the environment is never used: keys come only from the store it is given.
    #[tokio::test]
    async fn ac14_run_refuses_in_ci_and_never_takes_a_key_from_the_environment() {
        let dir = TempDir::new("ci");
        let config = Config::default();
        let stand_in = StandIn::default();
        let refused = run(
            &config,
            &Keys::with(&["groq"]).dev(),
            &stand_in,
            &Env { ci: true },
            &ask(&["groq"], 100.0, &PCM, &dir.0),
        )
        .await;
        assert!(refused.unwrap_err().contains("CI job"));
        assert!(stand_in.seen().is_empty());

        // An empty store: whatever the environment holds, the provider has no key.
        let ran = run(
            &config,
            &Keys::default().dev(),
            &stand_in,
            &no_ci(),
            &ask(&["groq"], 100.0, &PCM, &dir.0),
        )
        .await
        .unwrap();
        assert_eq!(ran[0].result, Outcome::NoKey);
        assert!(stand_in.seen().is_empty());
    }

    /// AC-14: `CI` or `GITHUB_ACTIONS`, when set to anything, marks a CI job; an empty value
    /// or neither does not.
    #[test]
    fn ac14_ci_is_read_from_ci_or_github_actions() {
        let with = |pairs: &'static [(&'static str, &'static str)]| {
            Env::from_lookup(move |name| {
                pairs
                    .iter()
                    .find(|(n, _)| *n == name)
                    .map(|(_, v)| (*v).to_owned())
            })
            .ci
        };
        assert!(with(&[("CI", "true")]));
        assert!(with(&[("GITHUB_ACTIONS", "true")]));
        assert!(!with(&[("CI", "")]));
        assert!(!with(&[]));
    }

    /// AC-14: the keys `main` hands `cli` are the dev copy's `HyperMe Dev`, read-only; never
    /// the installed app's `HyperMe`. `run` takes only a `DevKeys`, which nothing outside its
    /// module can build from another store. Elsewhere than a Mac there are none.
    #[test]
    fn ac14_mains_keys_are_the_dev_copys_service_read_only() {
        let keys = main_keys();
        #[cfg(target_os = "macos")]
        {
            let keys = keys.expect("the dev copy's keys on a Mac");
            assert_eq!(keys.service(), "HyperMe Dev");
            assert!(keys.is_read_only());
        }
        #[cfg(not(target_os = "macos"))]
        assert!(keys.is_none());
    }

    /// AC-13, AC-14 through `cli`: a missing clip or a clip in the wrong format is "not run"
    /// (3), a refusal is 3, a failed provider is 1, and a run without a store (not a Mac)
    /// refuses.
    #[tokio::test]
    async fn ac13_exit_codes_through_cli() {
        let dir = TempDir::new("cli");
        let clip = dir.0.join("clip.wav");
        let mut wav = b"RIFF\0\0\0\0WAVEfmt ".to_vec();
        wav.extend_from_slice(&16u32.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes());
        wav.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
        wav.extend_from_slice(&(SAMPLE_RATE * 2).to_le_bytes());
        wav.extend_from_slice(&2u16.to_le_bytes());
        wav.extend_from_slice(&16u16.to_le_bytes());
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&4u32.to_le_bytes());
        wav.extend_from_slice(&[1, 0, 255, 255]);
        std::fs::write(&clip, &wav).unwrap();
        assert_eq!(read_wav(&wav).unwrap(), [1, -1]);
        let args = |extra: &[&str]| -> Vec<String> {
            let mut a = vec![
                "run",
                "--yes-cost",
                "100",
                "--clip",
                clip.to_str().unwrap(),
                "--commit",
                COMMIT,
                "--root",
                dir.0.to_str().unwrap(),
            ];
            a.extend_from_slice(extra);
            a.into_iter().map(str::to_owned).collect()
        };
        let keys = Keys::with(&["groq"]).dev();
        let ok = StandIn::default();
        let (code, words) = cli(
            &args(&["--only", "groq"]),
            &no_ci(),
            Some(&keys),
            &ok,
            "2026-12-11",
        )
        .await
        .unwrap_err();
        assert_eq!(code, NOT_RUN);
        assert!(words.ends_with("result: not run"), "{words}");
        let all = all_keys().dev();
        let lines = cli(&args(&[]), &no_ci(), Some(&all), &ok, "2026-12-11")
            .await
            .unwrap();
        assert_eq!(lines.last().unwrap(), "result: passed");
        assert_eq!(lines[0], "keys: stand-in, read-only");
        // A misspelt flag is refused, never read as "no --only" (the whole catalogue).
        let (code, _) = cli(&args(&["--onyl", "groq"]), &no_ci(), Some(&all), &ok, "d")
            .await
            .unwrap_err();
        assert_eq!(code, 2);
        // The commit names a file: only a full hash.
        for bad in [
            "0123abc",
            "../../../x/0123456789abcdef0123456789abcde",
            "g123456789abcdef0123456789abcdef01234567",
        ] {
            let mut a = args(&[]);
            a[6] = bad.to_owned();
            let (code, _) = cli(&a, &no_ci(), Some(&all), &ok, "d").await.unwrap_err();
            assert_eq!(code, 2, "{bad}");
        }
        // A results file that cannot be written fails the run (1): the root is a file.
        let blocked = dir.0.join("blocked");
        std::fs::write(&blocked, b"").unwrap();
        let mut a = args(&[]);
        a[8] = blocked.to_str().unwrap().to_owned();
        let (code, words) = cli(&a, &no_ci(), Some(&all), &ok, "d").await.unwrap_err();
        assert_eq!(code, 1);
        assert!(words.contains("could not be written"), "{words}");
        for bad in ["NaN", "inf", "-1"] {
            let mut a = args(&[]);
            a[2] = bad.to_owned();
            let (code, _) = cli(&a, &no_ci(), Some(&all), &ok, "d").await.unwrap_err();
            assert_eq!(code, 2, "{bad}");
        }
        let failing = StandIn {
            failing: vec!["groq"],
            ..StandIn::default()
        };
        let (code, _) = cli(
            &args(&["--only", "groq"]),
            &no_ci(),
            Some(&keys),
            &failing,
            "d",
        )
        .await
        .unwrap_err();
        assert_eq!(code, 1);
        let (code, _) = cli(
            &args(&["--only", "groq"]),
            &Env { ci: true },
            Some(&keys),
            &ok,
            "d",
        )
        .await
        .unwrap_err();
        assert_eq!(code, NOT_RUN);
        let (code, _) = cli(&args(&["--only", "groq"]), &no_ci(), None, &ok, "d")
            .await
            .unwrap_err();
        assert_eq!(code, NOT_RUN);
        std::fs::write(&clip, b"RIFF\0\0\0\0WAVEjunk").unwrap();
        let (code, _) = cli(&args(&["--only", "groq"]), &no_ci(), Some(&keys), &ok, "d")
            .await
            .unwrap_err();
        assert_eq!(code, NOT_RUN);
        let (code, _) = cli(&args(&["--only"]), &no_ci(), Some(&keys), &ok, "d")
            .await
            .unwrap_err();
        assert_eq!(code, 2);
    }

    /// AC-13: the WAV reader takes 16-bit mono PCM at the speech clients' rate only.
    #[test]
    fn ac13_the_clip_must_be_16_bit_mono_at_24_khz() {
        let wav = |channels: u16, rate: u32, bits: u16| {
            let mut w = b"RIFF\0\0\0\0WAVEfmt ".to_vec();
            w.extend_from_slice(&16u32.to_le_bytes());
            w.extend_from_slice(&1u16.to_le_bytes());
            w.extend_from_slice(&channels.to_le_bytes());
            w.extend_from_slice(&rate.to_le_bytes());
            w.extend_from_slice(&(rate * 2).to_le_bytes());
            w.extend_from_slice(&2u16.to_le_bytes());
            w.extend_from_slice(&bits.to_le_bytes());
            w.extend_from_slice(b"data");
            w.extend_from_slice(&2u32.to_le_bytes());
            w.extend_from_slice(&[7, 0]);
            w
        };
        assert_eq!(read_wav(&wav(1, SAMPLE_RATE, 16)).unwrap(), [7]);
        assert!(read_wav(&wav(2, SAMPLE_RATE, 16)).is_err());
        assert!(read_wav(&wav(1, 16_000, 16)).is_err());
        assert!(read_wav(&wav(1, SAMPLE_RATE, 8)).is_err());
        assert!(read_wav(b"not a wav").is_err());
    }

    /// AC-13: `scripts/provider-check.sh --run` refuses (3) when anything under `crates/` or
    /// the workspace's Cargo files is changed or untracked, before making a clip or building;
    /// a clean tree passes that step. Run on a scratch repository with only `git` and the
    /// shell's own tools on the path, so nothing past the refusals can run.
    #[cfg(unix)]
    #[test]
    fn ac13_the_script_refuses_uncommitted_changes_under_crates() {
        use std::process::Command;
        let dir = TempDir::new("script");
        let repo = dir.0.join("repo");
        let crate_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
        std::fs::create_dir_all(repo.join("scripts")).unwrap();
        std::fs::create_dir_all(repo.join("crates/a")).unwrap();
        std::fs::copy(
            crate_dir.join("../../scripts/provider-check.sh"),
            repo.join("scripts/provider-check.sh"),
        )
        .unwrap();
        std::fs::write(repo.join("crates/a/lib.rs"), "// invented\n").unwrap();
        std::fs::write(repo.join("README.md"), "invented\n").unwrap();
        // A path with git and the few tools the script uses before its refusals, and no `say`.
        let bin = dir.0.join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        for tool in ["git", "dirname", "mktemp", "rm"] {
            let found = Command::new("sh")
                .args(["-c", &format!("command -v {tool}")])
                .output()
                .unwrap();
            let path = String::from_utf8(found.stdout).unwrap();
            std::os::unix::fs::symlink(path.trim(), bin.join(tool)).unwrap();
        }
        let git = |args: &[&str]| {
            let ok = Command::new("git")
                .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"])
                .args(["-c", "commit.gpgsign=false", "-C"])
                .arg(&repo)
                .args(args)
                .output()
                .unwrap()
                .status
                .success();
            assert!(ok, "git {args:?}");
        };
        git(&["init", "-q"]);
        git(&["add", "."]);
        git(&["commit", "-q", "-m", "invented"]);
        let script = || {
            let out = Command::new("/bin/sh")
                .arg(repo.join("scripts/provider-check.sh"))
                .args(["--run", "--yes-cost", "1"])
                .env("PATH", &bin)
                .output()
                .unwrap();
            (
                out.status.code(),
                String::from_utf8_lossy(&out.stderr).into_owned(),
            )
        };
        // Clean: past the check, stopped at the next refusal (no `say` on this path).
        let (code, words) = script();
        assert_eq!(code, Some(3), "{words}");
        assert!(
            words.contains("needs macOS's say") && !words.contains("uncommitted"),
            "{words}"
        );
        // A change outside crates/ does not count.
        std::fs::write(repo.join("README.md"), "changed\n").unwrap();
        assert!(!script().1.contains("uncommitted"));
        // A tracked change under crates/.
        std::fs::write(repo.join("crates/a/lib.rs"), "// changed\n").unwrap();
        let (code, words) = script();
        assert_eq!(code, Some(3));
        assert!(
            words.contains("uncommitted changes under crates/"),
            "{words}"
        );
        git(&["checkout", "-q", "--", "crates"]);
        assert!(!script().1.contains("uncommitted"));
        // An untracked file under crates/, and a changed Cargo.lock.
        std::fs::write(repo.join("crates/a/new.rs"), "// new\n").unwrap();
        assert!(script().1.contains("uncommitted"));
        std::fs::remove_file(repo.join("crates/a/new.rs")).unwrap();
        std::fs::write(repo.join("Cargo.lock"), "# invented\n").unwrap();
        assert!(script().1.contains("uncommitted"));
    }

    /// AC-13: the real cleanup call sends the check's output cap in its request body (here on
    /// the chat-completions protocol, as `max_tokens`), against a local stand-in server: the
    /// bound `--plan` states holds on the wire, not only in the stand-ins.
    #[tokio::test]
    async fn ac13_the_real_cleanup_request_carries_the_cap() {
        use crate::chat_server;
        let (base, requests) = chat_server::serve(
            chat_server::models(),
            chat_server::streamed(&["Invented ", "answer."]),
        )
        .await;
        let model = &plan(&Config::default(), &["groq".to_owned()])[0].model;
        let mut config = config_for(Role::Cleanup, "groq", model).unwrap();
        config.cleanup.endpoint = base;
        let keys = Keys::with(&["groq"]);
        let answer = Real.cleanup(&config, &keys, &texts()[0], 1_234).await;
        assert_eq!(answer.as_deref(), Ok("Invented answer."));
        let seen = requests.lock().unwrap().clone();
        let chat = seen
            .iter()
            .find(|r| r.starts_with("POST /v1/chat/completions"))
            .expect("a chat request");
        let body: serde_json::Value =
            serde_json::from_str(chat.split("\r\n\r\n").nth(1).unwrap()).unwrap();
        assert_eq!(body["max_tokens"], 1_234, "{body}");
        assert_eq!(body["model"], model.as_str());
    }

    /// AC-16: `scripts/provider-files.txt` classifies every file under
    /// `crates/hyperme-providers/src/` as provider or connector, exactly once, and names no
    /// file that is gone.
    #[test]
    fn ac16_every_source_file_is_classified_once() {
        let crate_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
        let list = std::fs::read_to_string(crate_dir.join("../../scripts/provider-files.txt"))
            .expect("scripts/provider-files.txt");
        let rules: Vec<(&str, &str)> = list
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .map(|l| l.split_once(' ').expect("`provider|connector <path>`"))
            .collect();
        for (kind, _) in &rules {
            assert!(matches!(*kind, "provider" | "connector"), "{kind}");
        }
        fn files(dir: &Path, base: &Path, out: &mut Vec<String>) {
            for entry in std::fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    files(&path, base, out);
                } else {
                    out.push(
                        path.strip_prefix(base)
                            .unwrap()
                            .to_string_lossy()
                            .replace('\\', "/"),
                    );
                }
            }
        }
        let src = crate_dir.join("src");
        let mut all = Vec::new();
        files(&src, &src, &mut all);
        assert!(all.len() > 10);
        let covers = |rule: &str, file: &str| match rule.strip_suffix('/') {
            Some(dir) => file.starts_with(&format!("{dir}/")),
            None => rule == file,
        };
        for file in &all {
            let n = rules.iter().filter(|(_, r)| covers(r, file)).count();
            assert_eq!(
                n, 1,
                "src/{file} is classified {n} times in scripts/provider-files.txt"
            );
        }
        for (_, rule) in &rules {
            assert!(all.iter().any(|f| covers(rule, f)), "{rule} names no file");
        }
    }
}
