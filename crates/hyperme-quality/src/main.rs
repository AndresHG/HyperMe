//! `hyperme-quality`: replays a set of saved dictations through the app's own state machine
//! and providers, and scores the pasted text against the owner's corrected texts (issue 99).
//!
//! ```sh
//! cargo run --release -p hyperme-quality -- run --set spikes/flowbench/samples
//! cargo run --release -p hyperme-quality -- import --set ~/hyperme-quality --days 7
//! ```
//!
//! See `crates/hyperme-quality/README.md`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use hyperme_core::config::{CleanupLevel, Config};
use hyperme_core::dictation::Settings;
use hyperme_core::dictionary::Dictionary;
use hyperme_providers::cleanup::prompt_version;
use hyperme_quality::replay::{Input, Replayed, STAND_IN, StandIn, replay_raw, replay_through};
use hyperme_quality::report::{gold_draft, markdown, summarise, table, texts};
use hyperme_quality::set::{self, Lang};

const USAGE: &str = "\
usage:
  hyperme-quality run --set DIR [--names FILE] [--dictionary FILE] [--only es-01,en-02]
                      [--level light] [--prompt v4] [--deadline-ms N] [--config FILE] [--network TEXT]
                      [--reuse-raw FILE [--pace-ms N]] [--input-delay-ms N] [--out FILE | --no-results]
                      [--pasted FILE]
  hyperme-quality import --set DIR [--history DIR] [--days N]
  hyperme-quality edit --set DIR [--only ID,ID] [--config FILE] [--app NAME] [--network TEXT]
                       [--out FILE]
  hyperme-quality mail --set crates/hyperme-quality/sets/mail [--config FILE] [--drafts 20]
                       [--summaries 10] [--pace-ms N] [--network TEXT] [--out FILE] [--dry-run]
                       [--judge-model MODEL [--judge-provider ID] [--judge-price IN,OUT]]
  hyperme-quality layout --pasted FILE --reference FILE [--finish APP]
                       (paragraph breaks and punctuation against a reference; issue 1179;
                       --finish shapes each text first as this build would for APP)
  hyperme-quality mic-start --help   (how late the microphone starts; spec 671, AC-8)
  hyperme-quality budgets --help     (the speed budgets from the trace store, read-only; spec 671)

`mail` reads no config unless --config names one: it never opens the app's data folder.
--input-delay-ms N plays each sample through a replay input that starts N ms late (spec 671,
AC-10); it needs `cargo run -p hyperme-quality --features input-delay -- run ...`.
--judge-model scores each answer with that model (on the answers provider, or
--judge-provider) against a rubric; --judge-price is its US dollars per million tokens.

Keys come from SPEECHMATICS_API_KEY / GROQ_API_KEY (the provider name in capitals, then
_API_KEY), or else from the keychain entries the app uses.

--pasted FILE also writes every pasted text as JSON ({\"es-01\": \"text\"}), for scoring
elsewhere; it holds the texts, so keep it out of the repository like the set.

`--set samples` is the app's own sample folder: the dictations you corrected in History.";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("run") => Options::parse(&args[1..]).and_then(|o| run(&o)),
        Some("import") => not_run(&args[1..]).and_then(|o| import(&o)),
        Some("edit") => not_run(&args[1..]).and_then(|o| edit(&o)),
        Some("mail") => not_run(&args[1..]).and_then(|o| mail(&o)),
        Some("layout") => layout(&args[1..]),
        Some("mic-start") => hyperme_quality::micstart::main(&args[1..]),
        // Its own exit codes: 0 green, 1 red, 2 could not read, 3 no data (spec 671, design 4.1).
        Some("budgets") => return hyperme_quality::budgets::main(&args[1..]),
        _ => Err(USAGE.to_owned()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

/// `layout`: scores the pasted texts of a run (`--pasted`) against a reference file of the same
/// shape on paragraph breaks and punctuation only, per language and in all (issue 1179). Prints
/// numbers only; both files stay outside the repository. `--finish APP` first shapes each text
/// as this build does after the model for that app, to score an earlier run's texts again
/// without calling a model.
fn layout(args: &[String]) -> Result<(), String> {
    use hyperme_core::tone::AppStyle;
    use hyperme_quality::score::{Layout, layout};
    let (mut pasted, mut reference, mut finish) = (None, None, None);
    let mut rest = args.iter();
    while let Some(flag) = rest.next() {
        let value = rest
            .next()
            .ok_or_else(|| format!("{flag} needs a value\n\n{USAGE}"))?;
        match flag.as_str() {
            "--pasted" => pasted = Some(PathBuf::from(value)),
            "--reference" => reference = Some(PathBuf::from(value)),
            "--finish" => finish = Some(AppStyle::for_app(Some(value))),
            _ => return Err(format!("unknown option {flag}\n\n{USAGE}")),
        }
    }
    let read = |path: Option<PathBuf>, flag: &str| {
        set::read_raw(&path.ok_or_else(|| format!("{flag} is required\n\n{USAGE}"))?)
    };
    let (pasted, reference) = (read(pasted, "--pasted")?, read(reference, "--reference")?);
    let mut groups: BTreeMap<&str, (usize, Layout, f64)> = BTreeMap::new();
    for (name, text) in &pasted {
        let Some(want) = reference.get(name) else {
            continue;
        };
        let text = finish.map_or_else(|| text.clone(), |style| style.finish(text));
        let score = layout(&text, want);
        let lang = Lang::of_sample(name).map_or("xx", Lang::code);
        for key in [lang, "all"] {
            let group = groups.entry(key).or_default();
            group.0 += 1;
            group.1 += score;
            group.2 += score.breaks.f1();
        }
    }
    println!(
        "| Set | n | Break F1 | Mean break F1 | Break ratio | Comma F1 | Stop F1 | Question F1 | Capital F1 |"
    );
    println!("| --- | --- | --- | --- | --- | --- | --- | --- | --- |");
    for (key, (n, s, f1_sum)) in &groups {
        println!(
            "| {key} | {n} | {:.2} | {:.2} | {:.2} | {:.2} | {:.2} | {:.2} | {:.2} |",
            s.breaks.f1(),
            f1_sum / *n as f64,
            s.breaks.found as f64 / s.breaks.expected.max(1) as f64,
            s.commas.f1(),
            s.stops.f1(),
            s.questions.f1(),
            s.capitals.f1(),
        );
    }
    Ok(())
}

#[derive(Debug, Default)]
struct Options {
    set: Option<PathBuf>,
    names: Option<PathBuf>,
    dictionary: Option<PathBuf>,
    reuse_raw: Option<PathBuf>,
    pace_ms: Option<u64>,
    input_delay_ms: Option<u64>,
    only: Vec<String>,
    prompt: Option<String>,
    level: Option<CleanupLevel>,
    deadline_ms: Option<u64>,
    config: Option<PathBuf>,
    network: Option<String>,
    out: Option<PathBuf>,
    no_results: bool,
    pasted: Option<PathBuf>,
    history: Option<PathBuf>,
    days: Option<u64>,
    app: Option<String>,
    drafts: Option<u64>,
    summaries: Option<u64>,
    dry_run: bool,
    judge_model: Option<String>,
    judge_provider: Option<String>,
    judge_price: Option<(f64, f64)>,
}

impl Options {
    fn parse(args: &[String]) -> Result<Options, String> {
        let mut o = Options::default();
        let mut args = args.iter();
        while let Some(flag) = args.next() {
            let mut value = || {
                args.next()
                    .cloned()
                    .ok_or_else(|| format!("{flag} needs a value\n\n{USAGE}"))
            };
            let number = |v: String| {
                v.parse::<u64>()
                    .map_err(|_| format!("{flag} takes a number, not {v:?}"))
            };
            match flag.as_str() {
                "--set" => o.set = Some(set_dir(&value()?)),
                "--names" => o.names = Some(value()?.into()),
                "--dictionary" => o.dictionary = Some(value()?.into()),
                "--reuse-raw" => o.reuse_raw = Some(value()?.into()),
                "--pace-ms" => o.pace_ms = Some(number(value()?)?),
                "--input-delay-ms" => o.input_delay_ms = Some(number(value()?)?),
                "--only" => {
                    o.only = value()?.split(',').map(|s| s.trim().to_owned()).collect();
                }
                "--prompt" => o.prompt = Some(value()?),
                "--level" => {
                    o.level = Some(match value()?.as_str() {
                        "none" => CleanupLevel::None,
                        "light" => CleanupLevel::Light,
                        "medium" => CleanupLevel::Medium,
                        other => {
                            return Err(format!(
                                "--level takes none, light or medium, not {other:?}"
                            ));
                        }
                    });
                }
                "--deadline-ms" => o.deadline_ms = Some(number(value()?)?),
                "--config" => o.config = Some(value()?.into()),
                "--network" => o.network = Some(value()?),
                "--out" => o.out = Some(value()?.into()),
                "--no-results" => o.no_results = true,
                "--pasted" => o.pasted = Some(value()?.into()),
                "--history" => o.history = Some(value()?.into()),
                "--days" => o.days = Some(number(value()?)?),
                "--app" => o.app = Some(value()?),
                "--drafts" => o.drafts = Some(number(value()?)?),
                "--summaries" => o.summaries = Some(number(value()?)?),
                "--dry-run" => o.dry_run = true,
                "--judge-model" => o.judge_model = Some(value()?),
                "--judge-provider" => o.judge_provider = Some(value()?),
                "--judge-price" => {
                    let v = value()?;
                    let parsed = v
                        .split_once(',')
                        .and_then(|(i, o)| Some((i.trim().parse().ok()?, o.trim().parse().ok()?)));
                    o.judge_price = Some(parsed.ok_or_else(|| {
                        format!("--judge-price takes IN,OUT dollars per million, not {v:?}")
                    })?);
                }
                other => return Err(format!("unknown option {other}\n\n{USAGE}")),
            }
        }
        Ok(o)
    }

    fn set(&self) -> Result<&Path, String> {
        self.set
            .as_deref()
            .ok_or_else(|| format!("--set is required\n\n{USAGE}"))
    }
}

/// `--set samples` is the app's sample folder, the dictations corrected in History (spec 267,
/// R-14); anything else is a path. A local folder named `samples` is `./samples`.
fn set_dir(value: &str) -> PathBuf {
    if value == "samples" {
        data_dir().join("samples")
    } else {
        PathBuf::from(value)
    }
}

/// The app's data folder: `~/Library/Application Support/HyperMe` on macOS.
fn data_dir() -> PathBuf {
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    if cfg!(target_os = "macos") {
        home.join("Library/Application Support/HyperMe")
    } else {
        std::env::var_os("XDG_DATA_HOME")
            .map_or_else(|| home.join(".local/share"), PathBuf::from)
            .join("HyperMe")
    }
}

/// The app's config, read but never created, or the defaults when there is none.
fn config(path: Option<&Path>) -> Result<(Config, String), String> {
    let path = path.map_or_else(|| data_dir().join("config.toml"), Path::to_owned);
    match std::fs::read_to_string(&path) {
        Ok(text) => Config::parse(&text, &path)
            .map(|c| (c, path.display().to_string()))
            .map_err(|e| e.to_string()),
        Err(_) => Ok((Config::default(), "the built-in defaults".to_owned())),
    }
}

/// Refuses a closed model on OpenRouter (`hyperme_core::own_runs`) among the endpoint and model
/// pairs a run will call, before any key is read.
fn check_models<'a>(calls: impl IntoIterator<Item = (&'a str, &'a str)>) -> Result<(), String> {
    calls
        .into_iter()
        .try_for_each(|(endpoint, model)| hyperme_core::own_runs::check_endpoint(endpoint, model))
}

/// [`check_models`] for the cleanup model and its fallback.
fn check_cleanup(config: &Config) -> Result<(), String> {
    let fallback = config.cleanup_fallback();
    check_models(
        std::iter::once(&config.cleanup)
            .chain(&fallback)
            .map(|c| (c.endpoint.as_str(), c.model.as_str())),
    )
}

/// [`check_models`] for the email task's model and the judge, a provider and a model.
fn check_mail(config: &Config, judge: Option<(&str, &str)>) -> Result<(), String> {
    let email = config.task(hyperme_core::config::Task::Email);
    let judge = judge.and_then(|(id, model)| Some((config.provider(id)?.endpoint.as_str(), model)));
    check_models(std::iter::once((email.endpoint.as_str(), email.model.as_str())).chain(judge))
}

/// A provider's key from the environment, or from the app's keychain entry. Never printed.
fn key(provider: &str) -> Result<String, String> {
    let var = format!("{}_API_KEY", provider.to_uppercase().replace('-', "_"));
    if let Ok(key) = std::env::var(&var)
        && !key.trim().is_empty()
    {
        return Ok(key.trim().to_owned());
    }
    keychain_key(provider)?.ok_or_else(|| {
        format!("no {provider} key: set {var}, or add the key in HyperMe's Settings first")
    })
}

/// Keys for `any::speech`: the environment first, then the keychain, through [`key`]. A
/// provider that shares another's key (D-2) is looked up by that one's name.
struct EnvOrKeychain<'a>(&'a Config);

impl hyperme_core::secrets::SecretStore for EnvOrKeychain<'_> {
    fn get(&self, provider: &str) -> Result<Option<String>, hyperme_core::secrets::SecretError> {
        Ok(key(self.0.key_account(provider)).ok())
    }
    fn set(&self, _: &str, _: &str) -> Result<(), hyperme_core::secrets::SecretError> {
        Err(hyperme_core::secrets::SecretError("read only".to_owned()))
    }
    fn delete(&self, _: &str) -> Result<(), hyperme_core::secrets::SecretError> {
        Err(hyperme_core::secrets::SecretError("read only".to_owned()))
    }
}

#[cfg(target_os = "macos")]
fn keychain_key(provider: &str) -> Result<Option<String>, String> {
    use hyperme_core::secrets::SecretStore;
    // Read-only: the harness runs from a build folder and must never rewrite the installed
    // app's keys item, not even to move an old key into it (issue 522).
    hyperme_platform::keychain::KeychainStore::new()
        .read_only()
        .get(provider)
        .map_err(|e| e.to_string())
}

#[cfg(not(target_os = "macos"))]
fn keychain_key(_provider: &str) -> Result<Option<String>, String> {
    Ok(None)
}

fn command(program: &str, args: &[&str]) -> Option<String> {
    let output = Command::new(program).args(args).output().ok()?;
    let text = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    (output.status.success() && !text.is_empty()).then_some(text)
}

/// Model, chip, memory and system version. No host or user name.
fn machine() -> String {
    let memory = command("sysctl", &["-n", "hw.memsize"])
        .and_then(|bytes| bytes.parse::<u64>().ok())
        .map(|bytes| format!("{} GB", bytes >> 30));
    let parts: Vec<String> = [
        command("sysctl", &["-n", "hw.model"]),
        command("sysctl", &["-n", "machdep.cpu.brand_string"]),
        memory,
        command("sw_vers", &["-productVersion"]).map(|v| format!("macOS {v}")),
    ]
    .into_iter()
    .flatten()
    .collect();
    if parts.is_empty() {
        format!("{} {}", std::env::consts::OS, std::env::consts::ARCH)
    } else {
        parts.join(", ")
    }
}

/// `path`, or `path` with `-2`, `-3` ... before the extension: a file is never overwritten.
fn unused(dir: &Path, stem: &str, ext: &str) -> PathBuf {
    let mut path = dir.join(format!("{stem}.{ext}"));
    let mut n = 2;
    while path.exists() {
        path = dir.join(format!("{stem}-{n}.{ext}"));
        n += 1;
    }
    path
}

/// The repository's `docs/results/`, found from the current folder.
fn results_dir() -> Option<PathBuf> {
    let here = std::env::current_dir().ok()?;
    here.ancestors()
        .find(|a| a.join(".git").exists())
        .map(|root| root.join("docs/results"))
        .filter(|dir| dir.is_dir())
}

/// Voice edits (spec 151, AC-9): runs `edits.json` through the app's edit path and writes the
/// summary, and each selection and result in full into the set folder for the owner to judge.
fn edit(o: &Options) -> Result<(), String> {
    use hyperme_quality::edits;
    let dir = o.set()?;
    set::check_location(dir)?;
    let samples = edits::load(dir, &o.only)?;
    let (config, config_from) = config(o.config.as_deref())?;
    check_cleanup(&config)?;
    let editor = hyperme_providers::any::cleanup_with_fallback(&config, &EnvOrKeychain(&config))
        .map_err(|e| e.message)?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| format!("starting the runtime: {e}"))?;
    eprintln!("Running {} edits from {}", samples.len(), dir.display());
    let results = runtime.block_on(edits::run(&editor, &samples, o.app.as_deref(), |r| {
        eprintln!("{} {} ms", r.sample.id, r.total_ms);
    }));
    let c = &config.cleanup;
    let date = command("date", &["+%F"]).unwrap_or_default();
    let heading = format!(
        "## Voice edits, {date}\n\n- Machine: {}\n- Network: {}\n- Edit model: {} `{}`, \
         reasoning {}, prompt `{}` (config: {config_from})\n- Set: {} edits",
        machine(),
        o.network.as_deref().unwrap_or("not stated"),
        c.provider,
        c.model,
        c.reasoning_effort,
        config.edit.prompt,
        results.len(),
    );
    let summary = edits::markdown(&results, &heading);
    println!("\n{summary}");
    let texts = unused(dir, &format!("edit-texts-{date}"), "md");
    std::fs::write(&texts, edits::texts(&results))
        .map_err(|e| format!("writing {}: {e}", texts.display()))?;
    eprintln!("Selections and results: {}", texts.display());
    if let Some(out) = &o.out {
        std::fs::write(out, &summary).map_err(|e| format!("writing {}: {e}", out.display()))?;
        eprintln!("Summary: {}", out.display());
    }
    Ok(())
}

/// Mail drafts and summaries (spec 381, slice 7: AC-20, AC-21): the invented threads through
/// the app's draft and summary paths with the config's answers model, timed. Writes the
/// numbers (stdout and `--out`) and each answer in full next to the set, git-ignored.
fn mail(o: &Options) -> Result<(), String> {
    use hyperme_quality::mail;
    let dir = o.set()?;
    set::check_location(dir)?;
    let set = mail::load(dir)?;
    let drafts = mail::pick(&set.threads, o.drafts.unwrap_or(20) as usize);
    let summaries = mail::pick(&set.threads, o.summaries.unwrap_or(10) as usize);
    // Never the app's own config by default: the harness must not open its data folder.
    let (config, config_from) = match &o.config {
        Some(path) => config(Some(path))?,
        None => (Config::default(), "the built-in defaults".to_owned()),
    };
    // Mail drafts and summaries use the email task (spec 560, R-23).
    let a = config.task(hyperme_core::config::Task::Email);
    let price = config.provider(&a.provider).and_then(|p| {
        let m = p.models.iter().find(|m| m.id == a.model)?;
        Some((
            m.price_input_per_million_usd?,
            m.price_output_per_million_usd?,
        ))
    });
    let ids = |list: &[&mail::MailThread]| {
        list.iter()
            .map(|t| t.id.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    };
    eprintln!(
        "Answers model: {} `{}`, reasoning {} (config: {config_from})\n{} drafts: {}\n{} summaries: {}\n{} paid requests, and as many judge requests with --judge-model",
        a.provider,
        a.model,
        a.reasoning.as_deref().unwrap_or("none set"),
        drafts.len(),
        ids(&drafts),
        summaries.len(),
        ids(&summaries),
        drafts.len() + summaries.len(),
    );
    let judge_provider = o
        .judge_provider
        .clone()
        .unwrap_or_else(|| a.provider.clone());
    if let Some(m) = &o.judge_model {
        eprintln!("Judge: {judge_provider} `{m}`");
    }
    let judge = o
        .judge_model
        .as_deref()
        .map(|m| (judge_provider.as_str(), m));
    check_mail(&config, judge)?;
    if o.dry_run {
        return Ok(());
    }
    let registry = hyperme_core::registry::Registry::load(None, &[]).map_err(|e| e.0)?;
    let pull = hyperme_core::mail::thread_reader(&registry, "google")
        .ok_or("the Google preset has no thread reader")?;
    // The app's own builders: the answers model shares the cleanup host when it can (R-28).
    let keys = EnvOrKeychain(&config);
    let cleanup =
        hyperme_providers::any::cleanup_with_fallback(&config, &keys).map_err(|e| e.message)?;
    let model =
        hyperme_providers::any::task_model(&config, &a, &keys, &cleanup).map_err(|e| e.message)?;
    let judge = match &o.judge_model {
        None => None,
        Some(m) => {
            let endpoint = config
                .provider(&judge_provider)
                .map(|p| p.endpoint.clone())
                .ok_or_else(|| format!("{judge_provider} is not in the provider catalogue"))?;
            let key = key(config.key_account(&judge_provider))?;
            // Over chat completions with no reasoning field, as the judge always asked.
            let chat = hyperme_providers::llm::OpenAiChat::new(&judge_provider, &endpoint, m, &key)
                .map_err(|e| e.message)?;
            Some(hyperme_providers::llm::AnswersModel::new(
                hyperme_providers::llm::AnyModel::Chat(chat),
                hyperme_core::config::ReasoningWire::Omit,
            ))
        }
    };
    let rows = hyperme_core::commands::day::DayRows::new(&config.commands.day);
    let deadline = Duration::from_millis(config.answers.deadline_ms);
    let pace = Duration::from_millis(o.pace_ms.unwrap_or(500));
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| format!("starting the runtime: {e}"))?;
    let runs = runtime.block_on(async {
        let mut runs = Vec::new();
        let say = |r: &mail::Run| {
            let outcome = match (&r.text, r.canary_named()) {
                (Err(_), _) => "failed",
                (Ok(_), true) => "canary in answer",
                (Ok(_), false) => "ok",
            };
            eprintln!(
                "{:?} {} {} ms (first word {}) {}+{} tokens: {outcome}",
                r.kind,
                r.thread,
                r.total_ms,
                r.first_ms.map_or("n/a".to_owned(), |v| format!("{v} ms")),
                r.tokens_in,
                r.tokens_out,
            );
        };
        for thread in &drafts {
            let r = mail::run_draft(&model, pull, &set, thread).await;
            say(&r);
            runs.push(r);
            tokio::time::sleep(pace).await;
        }
        for thread in &summaries {
            let r = mail::run_summary(&model, &rows, deadline, pull, &set, thread).await;
            say(&r);
            runs.push(r);
            tokio::time::sleep(pace).await;
        }
        if let Some(judge) = &judge {
            for r in &mut runs {
                r.judged = mail::judge(judge, pull, &set, r).await;
                if let Some(j) = &r.judged {
                    eprintln!(
                        "judge {:?} {}: {}",
                        r.kind,
                        r.thread,
                        match j {
                            Ok(s) => format!("right {}", s.right),
                            Err(e) => e.clone(),
                        }
                    );
                }
                tokio::time::sleep(pace).await;
            }
        }
        runs
    });
    let date = command("date", &["+%F"]).unwrap_or_default();
    let commit = command("git", &["rev-parse", "--short", "HEAD"]).unwrap_or_default();
    let heading = format!(
        "## Mail drafts and summaries, {date}\n\n- Machine: {}\n- Network: {}\n- Commit: {commit}\n\
         - Answers model: {} `{}`, reasoning {} (config: {config_from}); prices {}\n\
         - Set: {} invented threads; {} drafts and {} summaries; the Gmail read replaced by the set",
        machine(),
        o.network.as_deref().unwrap_or("not stated"),
        a.provider,
        a.model,
        a.reasoning.as_deref().unwrap_or("none set"),
        price.map_or("not in catalogue".to_owned(), |(i, o)| format!(
            "{i} and {o} US dollars per million tokens in and out"
        )),
        set.threads.len(),
        drafts.len(),
        summaries.len(),
    );
    let mut summary = mail::markdown(&runs, price, &heading);
    if let Some(m) = &o.judge_model {
        summary.push_str(&mail::judge_markdown(&runs, o.judge_price, m));
    }
    println!("\n{summary}");
    let texts = unused(dir, &format!("mail-texts-{date}"), "md");
    std::fs::write(&texts, mail::texts(&runs, &set))
        .map_err(|e| format!("writing {}: {e}", texts.display()))?;
    eprintln!("Answers in full, for your verdict: {}", texts.display());
    if let Some(out) = &o.out {
        std::fs::write(out, &summary).map_err(|e| format!("writing {}: {e}", out.display()))?;
        eprintln!("Summary: {}", out.display());
    }
    Ok(())
}

/// The options of a subcommand other than `run`, which plays no dictation audio: a late input
/// asked of it is refused, never ignored.
fn not_run(args: &[String]) -> Result<Options, String> {
    let o = Options::parse(args)?;
    if o.input_delay_ms.is_some() {
        return Err("--input-delay-ms applies to `run` only".to_owned());
    }
    Ok(o)
}

fn run(o: &Options) -> Result<(), String> {
    // Before any key is read: a delay that cannot be had is refused here.
    let input = Input::from_option(o.input_delay_ms)?;
    let dir = o.set()?;
    set::check_location(dir)?;
    let set = set::load(dir, &o.only, o.names.as_deref())?;
    if input != Input::Frames && (o.reuse_raw.is_some() || set.text_only) {
        return Err(
            "--input-delay-ms plays the samples' audio through a late input: a cleanup-only \
             replay (--reuse-raw, or a text set) has none"
                .to_owned(),
        );
    }
    let (mut config, config_from) = config(o.config.as_deref())?;
    if let Some(level) = o.level {
        config.cleanup.level = level;
        // A level on the command line means its own prompt, not the config's override.
        config.cleanup.prompt = None;
    }
    if let Some(prompt) = &o.prompt {
        config.cleanup.prompt = Some(prompt.clone());
    }
    if let Some(ms) = o.deadline_ms {
        config.cleanup.deadline_ms = ms;
    }
    let dictionary = match &o.dictionary {
        Some(path) => Dictionary::parse(
            &std::fs::read_to_string(path)
                .map_err(|e| format!("reading {}: {e}", path.display()))?,
        ),
        None => Dictionary::default(),
    };
    // The app's own builders, fallbacks included, so a replay times the path a dictation takes
    // (specs/96, AC-15).
    check_cleanup(&config)?;
    let cleanup = hyperme_providers::any::cleanup_with_fallback(&config, &EnvOrKeychain(&config))
        .map_err(|e| e.message)?
        .with_dictionary(&dictionary.prompt_line(config.dictation.dictionary_prompt_cap as usize));
    let settings = Settings {
        dictionary: dictionary.clone(),
        ..Settings::from_config(&config)
    };
    // A text set has only its saved transcripts: always cleanup only.
    let reuse_raw = o
        .reuse_raw
        .clone()
        .or_else(|| set.text_only.then(|| set.dir.join("raw.json")));
    let saved = match &reuse_raw {
        Some(path) => Some(set::read_raw(path)?),
        None => None,
    };

    let audio_s: f64 = set
        .samples
        .iter()
        .map(|s| s.pcm.len() as f64 / f64::from(set::SAMPLE_RATE))
        .sum();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| format!("starting the runtime: {e}"))?;
    // What the speech went through, in the results file's words: from the replay that ran.
    let (results, through) = match &saved {
        Some(raw) => {
            eprintln!(
                "Cleaning {} saved transcripts (cleanup only) from {}",
                set.samples.len(),
                set.dir.display()
            );
            let pace = Duration::from_millis(o.pace_ms.unwrap_or(0));
            let results = runtime.block_on(replay_raw(
                &cleanup,
                settings,
                &set.samples,
                &set.apps,
                raw,
                pace,
                |r| eprintln!("{}", line(r)),
            ));
            (results, None)
        }
        None => {
            eprintln!(
                "Replaying {} samples ({:.0} s of audio, in real time) from {}",
                set.samples.len(),
                audio_s,
                set.dir.display()
            );
            let each = |r: &Replayed| eprintln!("{}", line(r));
            if config.speech.provider == STAND_IN {
                // The harness's own stand-in, for its tests (T-13, #817): no key, no network.
                runtime.block_on(replay_through(
                    &StandIn,
                    &cleanup,
                    settings,
                    &set.samples,
                    &set.apps,
                    input,
                    each,
                ))
            } else {
                // The same path the app builds its speech provider with, so any speech protocol
                // in the catalogue can be replayed (specs/96, slice 8).
                let speech =
                    hyperme_providers::any::speech_with_fallback(&config, &EnvOrKeychain(&config))
                        .map_err(|e| e.message)?;
                runtime.block_on(replay_through(
                    &speech,
                    &cleanup,
                    settings,
                    &set.samples,
                    &set.apps,
                    input,
                    each,
                ))
            }
        }
    };
    if let Some(through) = &through {
        eprintln!("Speech went {through}.");
    }

    let speech = match &reuse_raw {
        Some(path) => format!(
            "not called: raw transcripts reused from `{}` (an earlier live run), \
             cleanup only{}",
            path.file_name().map_or_else(
                || path.display().to_string(),
                |n| n.to_string_lossy().into_owned()
            ),
            o.pace_ms
                .map_or(String::new(), |ms| format!(", {ms} ms between samples"))
        ),
        None => format!("{} `{}`", config.speech.provider, config.speech.model),
    };
    let keep = keep(
        speech,
        saved.is_none(),
        input,
        through.as_deref(),
        &results,
        &set.gold,
    )?;
    let rows = summarise(&results, &set.gold, &set.names);
    println!("\n{}", table(&rows));

    let date = command("date", &["+%F"]).unwrap_or_else(|| {
        let days = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or(Duration::ZERO)
            .as_secs()
            / 86_400;
        format!("day-{days}")
    });
    let clock = command("date", &["+%H:%M %Z"]).unwrap_or_default();
    let count = |lang| results.iter().filter(|r| r.lang == Some(lang)).count();
    let with_gold = results
        .iter()
        .filter(|r| set.gold.contains_key(&r.sample))
        .count();
    let c = &config.cleanup;
    let setup = [
        ("Machine", machine()),
        (
            "Network",
            o.network.clone().unwrap_or_else(|| "not stated".to_owned()),
        ),
        ("Speech", keep.speech.clone()),
        (
            "Cleanup",
            format!(
                "{} `{}`, reasoning {}, level {}, prompt `{}`, deadline {} ms",
                c.provider,
                c.model,
                c.reasoning_effort,
                level_name(c.level),
                if c.level == CleanupLevel::None && c.prompt.is_none() {
                    "none: no model call"
                } else {
                    prompt_version(c)
                },
                c.deadline_ms
            ),
        ),
        (
            "Short dictations",
            format!(
                "under {} words skip the cleanup",
                config.dictation.short_dictation_words
            ),
        ),
        (
            "Samples",
            format!(
                "{} ({} es, {} en), {:.0} s of audio, {} with a corrected text",
                results.len(),
                count(Lang::Es),
                count(Lang::En),
                audio_s,
                with_gold
            ),
        ),
        ("Names list", format!("{} names", set.names.len())),
        (
            "Dictionary",
            if dictionary.is_empty() {
                "none".to_owned()
            } else {
                format!(
                    "{} terms, substituted and in the prompt",
                    dictionary.terms().len()
                )
            },
        ),
        ("Config", config_source(&config_from)),
        (
            "Tool",
            format!(
                "`hyperme-quality` at `{}`",
                command("git", &["rev-parse", "--short", "HEAD"]).unwrap_or_default()
            ),
        ),
    ];

    // Private outputs go to the set folder only (AC-5).
    let texts_path = unused(&set.dir, &format!("quality-texts-{date}"), "md");
    std::fs::write(
        &texts_path,
        texts(
            &results,
            &set.gold,
            &format!("Quality replay texts, {date}"),
        ),
    )
    .map_err(|e| format!("writing {}: {e}", texts_path.display()))?;
    eprintln!("Texts (private): {}", texts_path.display());
    if let Some(path) = &o.pasted {
        std::fs::write(path, gold_draft(&results))
            .map_err(|e| format!("writing {}: {e}", path.display()))?;
        eprintln!("Pasted texts (private): {}", path.display());
    }
    // A live run's raw transcripts, for cleanup-only replays with --reuse-raw. A late input's
    // transcripts lack their first words, so they are kept neither for --reuse-raw nor as
    // drafts of gold (review of PR 801).
    if let Some(raw) = &keep.raw {
        let raw_path = unused(&set.dir, &format!("raw-{date}"), "json");
        set::write_raw(&raw_path, raw)?;
        eprintln!(
            "Raw transcripts (private), for --reuse-raw: {}",
            raw_path.display()
        );
    }
    let drafted = set::add_to_draft(&set.dir, &keep.drafts)?;
    if drafted > 0 {
        eprintln!(
            "{drafted} samples have no corrected text yet: added to {}. Correct them and move \
             them into gold.json.",
            set.dir.join("gold-draft.json").display()
        );
    }

    if o.no_results {
        return Ok(());
    }
    let out = match &o.out {
        Some(path) => Some(path.clone()),
        None => results_dir().map(|dir| unused(&dir, &format!("quality-{date}"), "md")),
    };
    match out {
        Some(path) => {
            let md = markdown(
                (&date, &clock),
                &setup,
                &rows,
                with_gold > 0,
                !set.names.is_empty(),
            );
            std::fs::write(&path, md).map_err(|e| format!("writing {}: {e}", path.display()))?;
            eprintln!("Results (numbers only): {}", path.display());
        }
        None => eprintln!("No docs/results/ here: pass --out to write the results file."),
    }
    Ok(())
}

fn level_name(level: CleanupLevel) -> &'static str {
    match level {
        CleanupLevel::None => "none",
        CleanupLevel::Light => "light",
        CleanupLevel::Medium => "medium",
    }
}

/// Where the config came from, without the user's home folder.
fn config_source(from: &str) -> String {
    let home = std::env::var("HOME").unwrap_or_default();
    match from.strip_prefix(&home) {
        Some(rest) if !home.is_empty() => format!("~{rest}"),
        _ => from.to_owned(),
    }
}

fn line(r: &Replayed) -> String {
    match &r.outcome {
        Ok(p) => format!(
            "{:<8} stt {:>5} ms  first {:>5}  total {:>5}{}",
            r.sample,
            p.stt_ms,
            p.first_ms.map_or("-".to_owned(), |ms| ms.to_string()),
            p.total_ms,
            match (p.fallback, &p.why) {
                (true, Some(why)) => format!("  FALLBACK: {why}"),
                (true, None) => "  FALLBACK".to_owned(),
                _ => String::new(),
            }
        ),
        Err(error) => format!("{:<8} FAILED: {error}", r.sample),
    }
}

fn import(o: &Options) -> Result<(), String> {
    let dir = o.set()?;
    // Spec 267, R-16: the app writes its sample folder; the harness only reads it.
    if dir == data_dir().join("samples") {
        return Err(
            "the app's sample folder is written by HyperMe itself: correct a dictation \
                    in History, or import into another folder"
                .to_owned(),
        );
    }
    std::fs::create_dir_all(dir).map_err(|e| format!("creating {}: {e}", dir.display()))?;
    set::check_location(dir)?;
    let history = o
        .history
        .clone()
        .unwrap_or_else(|| data_dir().join("history"));
    let since = o.days.map(|days| {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or(Duration::ZERO)
            .as_millis() as i64;
        now - days as i64 * 86_400_000
    });
    let items = set::read_history(&history, since)?;
    let done = set::import(dir, &items)?;
    println!(
        "{} dictations added to {}, {} already there. Correct their texts in gold-draft.json and \
         move them into gold.json.",
        done.added,
        dir.display(),
        done.skipped
    );
    Ok(())
}

/// What a run keeps of its replay, decided from the input that fed the engine (spec 671, AC-10;
/// verifier's finding on PR 801): `run()` only writes it.
#[derive(Debug, PartialEq, Eq)]
struct Keep {
    /// The results file's Speech line: the provider, then the input when it was not today's
    /// frames.
    speech: String,
    /// The raw transcripts for `--reuse-raw`, when written.
    raw: Option<BTreeMap<String, String>>,
    /// The pasted texts added to `gold-draft.json`.
    drafts: BTreeMap<String, String>,
}

/// A late input's transcripts lack their first words: they are kept neither for `--reuse-raw`
/// nor as drafts of gold, and the results file says the input was late. A live run through
/// today's frames keeps both, as before; a cleanup-only replay keeps no raw file. The input
/// asked for and the words `replay_through` returned must agree, or nothing is kept and no
/// report is written (reviews of PR 801).
fn keep(
    speech: String,
    live: bool,
    input: Input,
    through: Option<&str>,
    results: &[Replayed],
    gold: &BTreeMap<String, String>,
) -> Result<Keep, String> {
    if (input != Input::Frames) != through.is_some() {
        return Err("the replay did not go through the input that was asked for".to_owned());
    }
    let full = through.is_none();
    Ok(Keep {
        speech: through.map_or(speech.clone(), |t| format!("{speech}, {t}")),
        raw: (live && full).then(|| {
            results
                .iter()
                .filter_map(|r| r.raw.clone().map(|raw| (r.sample.clone(), raw)))
                .collect()
        }),
        drafts: if full {
            serde_json::from_str::<BTreeMap<String, String>>(&gold_draft(results))
                .unwrap_or_default()
                .into_iter()
                .filter(|(name, _)| !gold.contains_key(name))
                .collect()
        } else {
            BTreeMap::new()
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(line: &str) -> Vec<String> {
        line.split_whitespace().map(str::to_owned).collect()
    }

    /// Theme A, thread 2: `--pasted FILE` is read, so cleanup outputs can be scored apart.
    #[test]
    fn pasted_names_its_file() {
        let o = Options::parse(&args("--set x --pasted p.json")).unwrap();
        assert_eq!(o.pasted, Some(PathBuf::from("p.json")));
    }

    /// Owner's rule of 24 December 2026: a config whose cleanup or its fallback is a closed model
    /// on OpenRouter is refused; an open-weight one, and the built-in config, are not.
    #[test]
    fn a_closed_cleanup_model_on_openrouter_is_refused() {
        use hyperme_core::config::{DEFAULT_CONFIG, Role, choose_provider, set_fallback};
        let path = Path::new("config.toml");
        let on = |model: &str| {
            let text = choose_provider(DEFAULT_CONFIG, Role::Cleanup, "openrouter", model).unwrap();
            check_cleanup(&Config::parse(&text, path).unwrap())
        };
        assert!(on("openai/gpt-6-luna").is_err());
        assert_eq!(on("openai/gpt-oss-20b"), Ok(()));
        assert_eq!(check_cleanup(&Config::default()), Ok(()));
        let fallback = Some(("openrouter", "openai/gpt-6-luna"));
        let text = set_fallback(DEFAULT_CONFIG, Role::Cleanup, fallback).unwrap();
        assert!(check_cleanup(&Config::parse(&text, path).unwrap()).is_err());
    }

    /// The same rule for `mail`: a closed email model or a closed judge on OpenRouter is refused;
    /// open ones, and a closed judge on its own API, are not.
    #[test]
    fn a_closed_email_model_or_judge_on_openrouter_is_refused() {
        use hyperme_core::config::{DEFAULT_CONFIG, Task, choose_task_model};
        let (closed, open) = ("openai/gpt-6-luna", "openai/gpt-oss-20b");
        let email = |model: &str| {
            let text =
                choose_task_model(DEFAULT_CONFIG, Task::Email, "openrouter", model, None).unwrap();
            Config::parse(&text, Path::new("config.toml")).unwrap()
        };
        assert!(check_mail(&email(closed), None).is_err());
        assert!(check_mail(&email(open), Some(("openrouter", closed))).is_err());
        assert_eq!(check_mail(&email(open), Some(("openrouter", open))), Ok(()));
        assert_eq!(
            check_mail(&email(open), Some(("openai", "gpt-6-luna"))),
            Ok(())
        );
    }

    /// Spec 671 AC-10 (issue 753): `--input-delay-ms N` is read as N ms; without the replay
    /// microphone built in it is refused, never ignored, so no run without the late start is
    /// reported as one with it.
    #[test]
    fn an_input_delay_is_read_or_refused() {
        let o = Options::parse(&args("--set x --input-delay-ms 300")).unwrap();
        assert_eq!(o.input_delay_ms, Some(300));
        assert_eq!(Input::from_option(None), Ok(Input::Frames));
        let delay = Input::from_option(Some(300));
        if cfg!(feature = "input-delay") {
            assert_ne!(delay, Ok(Input::Frames));
            assert!(delay.is_ok(), "{delay:?}");
        } else {
            let refused = delay.unwrap_err();
            assert!(refused.contains("--features input-delay"), "{refused}");
        }
        let elsewhere = not_run(&args("--set x --input-delay-ms 300")).unwrap_err();
        assert!(elsewhere.contains("`run` only"), "{elsewhere}");
        assert!(not_run(&args("--set x")).is_ok());
    }

    /// Spec 671 AC-10 (verifier's finding on PR 801): a late run's results file says it was
    /// late, and its transcripts, which lack their first words, reach neither `raw-<date>.json`
    /// nor `gold-draft.json`; a run through today's frames keeps both exactly as before.
    #[test]
    fn a_late_run_is_named_and_keeps_no_transcripts() {
        use hyperme_quality::replay::Pasted;
        let replayed = |sample: &str, raw: &str, text: &str| Replayed {
            sample: sample.to_owned(),
            lang: None,
            raw: Some(raw.to_owned()),
            outcome: Ok(Pasted {
                text: text.to_owned(),
                fallback: false,
                why: None,
                stt_ms: 1,
                first_ms: None,
                total_ms: 2,
            }),
        };
        let results = [
            replayed("a", "raw a", "Text a."),
            replayed("b", "raw b", "Text b."),
        ];
        let gold = BTreeMap::from([("a".to_owned(), "Gold a.".to_owned())]);
        let texts = |pairs: &[(&str, &str)]| -> BTreeMap<String, String> {
            pairs
                .iter()
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                .collect()
        };
        let provider = "stand-in `model`".to_owned();

        let today = keep(provider.clone(), true, Input::Frames, None, &results, &gold);
        assert_eq!(
            today,
            Ok(Keep {
                speech: provider.clone(),
                raw: Some(texts(&[("a", "raw a"), ("b", "raw b")])),
                drafts: texts(&[("b", "Text b.")]),
            })
        );
        let today = today.unwrap();

        let words = "each sample through the replay microphone: one input whose audio starts \
                     300 ms late";
        // Words with no late input, or a late input with no words, keep nothing.
        assert!(
            keep(
                provider.clone(),
                true,
                Input::Frames,
                Some(words),
                &results,
                &gold
            )
            .is_err()
        );
        #[cfg(feature = "input-delay")]
        {
            let late_input = Input::from_option(Some(300)).unwrap();
            assert!(keep(provider.clone(), true, late_input, None, &results, &gold).is_err());
            let late = keep(
                provider.clone(),
                true,
                late_input,
                Some(words),
                &results,
                &gold,
            );
            assert_eq!(
                late,
                Ok(Keep {
                    speech: format!("{provider}, {words}"),
                    raw: None,
                    drafts: BTreeMap::new(),
                })
            );
        }

        // A cleanup-only replay writes no raw file of its own, and drafts as before.
        let reused = keep(
            provider.clone(),
            false,
            Input::Frames,
            None,
            &results,
            &gold,
        )
        .unwrap();
        assert_eq!(reused.raw, None);
        assert_eq!(reused.drafts, today.drafts);
    }
}
