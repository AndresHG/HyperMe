//! flowbench: the Phase 0 speed test for HyperMe.
//!
//! Measures the time from key release to cleaned text for two pipelines, on recorded samples or
//! on the live microphone. The plan is `docs/SPEED_TEST.md`.

mod agent_check;
mod allowance;
mod audio;
mod cleanup;
mod commands;
mod door_check;
mod fake;
mod http;
mod split;
mod stage2;
// The Spanish-or-English check lives in the core, where mail drafts name the thread's language
// (spec 381 R-16); the spike reads the same file, so there is one copy.
#[path = "../../../crates/hyperme-core/src/lang.rs"]
mod lang;
mod mail;
mod mic;
mod net;
mod orproxy;
mod pipeline;
mod quality;
mod replay;
mod report;
mod speechscore;
mod stats;
mod stt;
#[cfg(test)]
mod testserver;
mod vocab;

use std::future::Future;
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, Result, bail};
use clap::{Parser, ValueEnum};
use tokio::time::Instant;

use crate::allowance::Allowance;
use crate::audio::Clip;
use crate::cleanup::{ChatCleanup, CleanupProvider};
use crate::fake::{FakeCleanup, FakeSpeech};
use crate::lang::Lang;
use crate::report::RunInfo;
use crate::stt::SpeechProvider;
use crate::stt::assemblyai::{self, AssemblyAiSpeech};
use crate::stt::deepgram::{self, DeepgramSpeech};
use crate::stt::gemini::{self, GeminiSpeech};
use crate::stt::openai::{self, OpenAiSpeech};
use crate::stt::soniox::{self, SonioxSpeech};
use crate::stt::speechmatics::{self, SpeechmaticsSpeech};

#[derive(Clone, Copy, PartialEq, Eq, ValueEnum)]
enum SttProvider {
    Openai,
    /// Streaming only (pipeline B); EU host by default
    Speechmatics,
    /// Streaming only (pipeline B); EU host by default
    Deepgram,
    /// Streaming only (pipeline B)
    Soniox,
    /// Streaming only (pipeline B); Gemini Live API, 16 kHz
    Gemini,
    /// Streaming only (pipeline B); EU host by default
    Assemblyai,
    /// Offline: canned text and simulated timings. Needs no key and no samples.
    Fake,
}

impl SttProvider {
    /// The streaming model when `--stt-live-model` is not given.
    fn default_live_model(self) -> &'static str {
        match self {
            SttProvider::Openai | SttProvider::Fake => "gpt-live-transcribe",
            SttProvider::Speechmatics => speechmatics::DEFAULT_MODEL,
            SttProvider::Deepgram => deepgram::DEFAULT_MODEL,
            SttProvider::Soniox => soniox::DEFAULT_MODEL,
            SttProvider::Gemini => gemini::DEFAULT_MODEL,
            SttProvider::Assemblyai => assemblyai::DEFAULT_MODEL,
        }
    }

    /// The streaming URL when `--realtime-url` is not given.
    fn default_url(self) -> &'static str {
        match self {
            SttProvider::Openai | SttProvider::Fake => {
                "wss://api.openai.com/v1/realtime?intent=transcription"
            }
            SttProvider::Speechmatics => speechmatics::DEFAULT_URL,
            SttProvider::Deepgram => deepgram::DEFAULT_URL,
            SttProvider::Soniox => soniox::DEFAULT_URL,
            SttProvider::Gemini => gemini::DEFAULT_URL,
            SttProvider::Assemblyai => assemblyai::DEFAULT_URL,
        }
    }
}

/// Phase 0 speed test: key release to cleaned text, upload against streaming.
///
/// With no arguments it runs every WAV in samples/ through both pipelines and writes
/// docs/results/speed-test-YYYY-MM-DD.md. Model names and URLs are configuration: the defaults
/// below are the ones in docs/SPEED_TEST.md.
#[derive(Parser)]
struct Args {
    /// Speech provider
    #[arg(long, value_enum, default_value = "openai")]
    stt_provider: SttProvider,

    /// Speech model for streaming (pipeline B). Default: gpt-live-transcribe (OpenAI),
    /// melia-1 (Speechmatics), nova-3 (Deepgram)
    #[arg(long)]
    stt_live_model: Option<String>,

    /// Speech model for file upload (pipeline A)
    #[arg(long, default_value = "gpt-transcribe")]
    stt_file_model: String,

    /// Cleanup model
    #[arg(long, default_value = "gpt-6-luna")]
    llm_model: String,

    /// Base URL of an OpenAI-compatible chat API for the cleanup
    #[arg(long, default_value = "https://api.openai.com/v1")]
    llm_base_url: String,

    /// Environment variable that holds the cleanup key
    #[arg(long, default_value = openai::KEY_ENV)]
    llm_key_env: String,

    /// Cleanup deadline in ms; after it the raw transcript is used and counted as a fallback
    #[arg(long, default_value_t = 1500)]
    llm_deadline_ms: u64,

    /// Reasoning effort for the cleanup model; `off` leaves the field out
    #[arg(long, default_value = "none")]
    reasoning_effort: String,

    /// Cleanup prompt: v1 (the runs of 25 November), v2 (fillers named, examples), v3 (strict:
    /// change as little as possible), v4 (v3 plus dictionary terms), or a file
    #[arg(long, default_value = "v1")]
    prompt: String,

    /// The user's dictionary: one term per line, optionally `Term: sounds, like`. Sent to
    /// Speechmatics as additional_vocab and added to the cleanup prompt
    #[arg(long)]
    vocab: Option<PathBuf>,

    /// Replace the dictionary's sound-alikes in the raw transcript before the cleanup: on or off
    #[arg(long, default_value = "on", value_parser = ["on", "off"])]
    vocab_replace: String,

    /// WebSocket URL for streaming transcription. Default: the provider's (EU for Speechmatics
    /// and Deepgram)
    #[arg(long)]
    realtime_url: Option<String>,

    /// How many times to run the whole sample set
    #[arg(long, default_value_t = 1)]
    runs: u32,

    /// Live microphone instead of samples: Enter to start, Enter to stop
    #[arg(long)]
    mic: bool,

    /// Language hints for the speech models, the same for every dictation; `off` sends none
    #[arg(long, default_value = "es,en")]
    languages: String,

    /// OpenAI: the live model's delay (minimal, low, medium, high, xhigh). Speechmatics:
    /// max_delay in seconds (0.7 to 4). Default: not sent
    #[arg(long)]
    stt_delay: Option<String>,

    /// Deepgram: end the dictation on the Finalize reply instead of waiting for CloseStream to
    /// process all audio. Faster, but lost final words in the first real run
    #[arg(long)]
    deepgram_finalize_only: bool,

    /// Print the TCP round trip to each speech and cleanup host, then stop. No key needed
    #[arg(long)]
    net: bool,

    /// Hosts for --net, instead of the built-in list; repeat the flag for several
    #[arg(long, value_name = "HOST")]
    net_host: Vec<String>,

    /// Replay saved raw transcripts through the cleanup only: no speaking, no speech provider
    #[arg(long)]
    replay: bool,

    /// Transcripts for --replay: a JSON file, or a results file that still has its texts
    #[arg(long, value_name = "PATH")]
    transcripts: Option<PathBuf>,

    /// The owner's corrected texts, for zero-edit scoring in --replay
    #[arg(long, value_name = "PATH")]
    gold: Option<PathBuf>,

    /// Record one sample from the microphone to samples/NAME.wav, for example es-01
    #[arg(long, value_name = "NAME")]
    record: Option<String>,

    /// Run the cases in commands.json through the app's command stages and score each stage 3
    /// model: right tool, right day, misses and times (spec 27). Real paid calls: a few cents
    /// per run
    #[arg(long)]
    commands: bool,

    /// --commands inside Groq's free plan (specs/1291-alerts, AC-26): the default classifier's
    /// model for both stages and no other, requests spaced, and a clean stop when the allowance
    /// is used up. Started again, it goes on from there. Cases: --commands-file, else
    /// remind.json and commands.json
    #[arg(
        long,
        requires = "commands",
        conflicts_with_all = ["classifier", "fields", "runs", "pace_ms", "openrouter_route"]
    )]
    free_plan: bool,

    /// Command cases for --commands, --stage2 and --split; repeat for several files (--commands
    /// reads the first)
    #[arg(long, value_name = "PATH")]
    commands_file: Vec<PathBuf>,

    /// Check the case files with no call: each loads, and stage 1 leaves it to stage 2. Prints
    /// the cases stage 1 decides, and fails if there are any
    #[arg(long)]
    check_cases: bool,

    /// --split and --stage2: the cases are said inside a mail thread in Chat, where the
    /// draft_reply row is offered too (spec 381, R-23); a joined call's prompt then carries the
    /// app's thread line (spec 1037, R-1b)
    #[arg(long)]
    in_mail: bool,

    /// --split: ask every setup twice, without the knowledge base's `remember` tool (arm A) and
    /// with it (arm C), every case in every run (specs/12-knowledge-base/remember-or-todo.md)
    #[arg(long, requires = "split")]
    remember: bool,

    /// --split: a dictionary file in the app's format (one term a line, `written: heard, …`);
    /// each case's context carries the app's dictionary line from it, with the built-in name
    /// "Hyper" as the app adds (#1037, AC-14's second thread run). Default: the app's line for
    /// an empty dictionary, the name alone
    #[arg(long, value_name = "PATH")]
    dictionary: Option<PathBuf>,

    /// --split: stop asking once the calls' price, at the catalogue's prices, passes this many
    /// USD (AC-14's paid run, a hard stop); every setup must have a price. Default: no cap
    #[arg(long, value_name = "USD")]
    cap_usd: Option<f64>,

    /// Stage 2 model for --commands, as provider:model[:effort]; default: the app's cleanup
    #[arg(long, default_value = "groq:openai/gpt-oss-20b:low")]
    classifier: String,

    /// Stage 3 model for --commands, as provider:model[:effort]; repeat to compare. Providers
    /// openai-responses and anthropic-messages run it on the APIs that reason with tools
    #[arg(long, default_value = "openai:gpt-6-luna:none")]
    fields: Vec<String>,

    /// Score stage 2 alone (issue #567): every case through each classifier, as
    /// provider:model[:effort] (words, the app's prompt), groq-structured:model[:effort] (strict
    /// enum) or openai-decisions:gpt-6-luna (OpenAI's
    /// Decisions API); repeat to compare. Real paid calls
    #[arg(long, value_name = "MODEL")]
    stage2: Vec<String>,

    /// How to split command stages 2 and 3 (issue #1037): sep:CLASSIFIER+FIELDS (CLASSIFIER a
    /// model in words, openai-decisions:MODEL, or same) or joined:FIELDS; repeat to compare.
    /// Real paid calls
    #[arg(long, value_name = "SETUP")]
    split: Vec<String>,

    /// OpenRouter host for a model, MODEL=HOST (for example openai/gpt-oss-20b=groq); repeat
    /// per model. Starts a relay on loopback that pins each request to that host with no
    /// fallback and logs its cost and host (#1074)
    #[arg(long, value_name = "MODEL=HOST")]
    openrouter_route: Vec<String>,

    /// The relay stops forwarding once OpenRouter's reported costs reach this many USD
    #[arg(long, default_value_t = 7.5)]
    openrouter_cap_usd: f64,

    /// Start only the relay, print its URL and keep it running, for another tool such as
    /// hyperme-quality (its config's cleanup endpoint is the URL)
    #[arg(long, requires = "openrouter_route")]
    relay_only: bool,

    /// Where the relay writes one JSON line per request
    #[arg(
        long,
        value_name = "PATH",
        default_value = "target/openrouter-calls.jsonl"
    )]
    openrouter_log: PathBuf,

    /// Pause between commands in --commands and --stage2, to stay under per-minute rate limits
    #[arg(long, default_value_t = 1500)]
    pace_ms: u64,

    /// --mail: least time between two Groq requests; Groq's quota also feeds the app's cleanup
    #[arg(long, default_value_t = 20_000)]
    groq_gap_ms: u64,

    /// --mail: tokens the run may spend on each Groq model before it stops (Groq sends no
    /// daily-token header)
    #[arg(long, default_value_t = 60_000)]
    groq_token_cap: u64,

    /// --mail: stop a Groq model when fewer requests than this are left today
    #[arg(long, default_value_t = 300)]
    groq_min_requests_left: u64,

    /// The 0.1 speech times (key release to final transcript) to add for release to card,
    /// comma-separated ms
    #[arg(long, value_delimiter = ',', default_value = "200")]
    stt_ms: Vec<u64>,

    /// The frontmost app named in the stage 3 request
    #[arg(long, default_value = "Slack")]
    app: String,

    /// Time the mail draft and summary requests on the invented threads (spec 381, slice 1).
    /// Real paid calls
    #[arg(long)]
    mail: bool,

    /// Thread set for --mail
    #[arg(long, value_name = "PATH")]
    mail_file: Option<PathBuf>,

    /// Answers model for --mail, as provider:model[:effort]; repeat to compare
    #[arg(long, default_value = "groq:openai/gpt-oss-20b:low")]
    mail_model: Vec<String>,

    /// Folder of samples (WAV, gold.json, transcripts) instead of samples/ here. It must be
    /// outside the repository or git-ignored: it holds speech
    #[arg(long, value_name = "DIR")]
    samples_dir: Option<PathBuf>,

    /// Speech only: no cleanup call; the raw transcript is the result. The results file goes
    /// to the samples folder, not docs/results/
    #[arg(long)]
    no_cleanup: bool,

    /// Which pipelines to run: a (upload), b (stream) or both
    #[arg(long, default_value = "both", value_parser = ["a", "b", "both"])]
    pipelines: String,

    /// Soniox: restrict recognition to --languages (language_hints_strict)
    #[arg(long)]
    soniox_strict: bool,

    /// AssemblyAI: wait for each session's Termination before the next clip (for checking the
    /// account's limit on sessions in a row; its times include the wait)
    #[arg(long)]
    assemblyai_wait_close: bool,

    /// Also write one JSON line per sample (raw text, languages, times) to this file, for
    /// --score-speech. It holds transcripts: keep it out of the repository
    #[arg(long, value_name = "PATH")]
    speech_json: Option<PathBuf>,

    /// Score speech runs: each FILE is a --speech-json output, scored against the samples
    /// folder's gold.json and names.txt. Numbers only, to stdout and --out
    #[arg(long, value_name = "FILE")]
    score_speech: Vec<PathBuf>,

    /// Score cleanup outputs: each FILE is a `hyperme-quality run --pasted` file, scored
    /// against the samples folder's gold.json. Numbers only, to stdout and --out
    #[arg(long, value_name = "FILE")]
    score_cleanup: Vec<PathBuf>,

    /// Score command routing: each FILE is a --speech-json output; every clip whose gold text
    /// the app routes as a command is put through the app's dictionary, router and stage 1, as
    /// the gold text is. Free: no model is called. Numbers only, to stdout and --out
    #[arg(long, value_name = "FILE")]
    score_routing: Vec<PathBuf>,

    /// With --score-speech or --score-cleanup: also write one JSON line of counts per clip and
    /// run (numbers only), for paired statistics
    #[arg(long, value_name = "PATH")]
    per_clip: Option<PathBuf>,

    /// Where --score-speech, --score-cleanup or --score-routing writes its table
    #[arg(long, value_name = "PATH")]
    out: Option<PathBuf>,

    /// Whether Hyper's agent works with its real model (spec 922): the invented requests of
    /// agent-check.json through the app's own agent, with the marks, the prices and the stop written
    /// there. Real paid calls to Anthropic. What it finds goes to a new folder in DIR
    #[arg(long, value_name = "DIR")]
    agent_check: Option<PathBuf>,

    /// Whether offering the agent makes the ready commands worse (spec 922, AC-10): every command case
    /// with the door and without, and the requests meant for the agent. Marks, prices and stop are in
    /// door-check.json. Real paid calls to Anthropic. What it finds goes to a new folder in DIR
    #[arg(long, value_name = "DIR", conflicts_with = "agent_check")]
    door_check: Option<PathBuf>,

    /// With --door-check, the owner's own texts from FILE in place of the invented ones. The file and DIR
    /// stay out of the repository; door_real.py judges the answers of the door
    #[arg(long, value_name = "FILE", requires = "door_check")]
    real: Option<PathBuf>,

    /// With --door-check, another question in place of the door: whether the words are for Hyper or for
    /// somebody else. second_question.py judges the answers, and with --real second_question_real.py
    #[arg(long, requires = "door_check")]
    second_question: bool,

    /// --agent-check or --door-check with good answers in place of a model: no key, no money
    #[arg(long)]
    rehearse: bool,

    /// Sample names to run, for example es-01 en-01; default: every WAV in samples/
    samples: Vec<String>,
}

/// No single HTTP request may hang the run.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(60);
const FAKE_BANNER: &str =
    "FAKE PROVIDERS: every number and text here is simulated. This is not a measurement.";

fn crate_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// Set once from `--samples-dir` before anything reads samples.
static SAMPLES_DIR: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

fn samples_dir() -> PathBuf {
    SAMPLES_DIR
        .get()
        .cloned()
        .unwrap_or_else(|| crate_dir().join("samples"))
}

#[tokio::main]
async fn main() -> Result<()> {
    let args = Args::parse();
    refuse_closed_on_openrouter(&args)?;
    if let Some(dir) = &args.samples_dir {
        SAMPLES_DIR.set(dir.clone()).expect("set once");
    }
    if let Some(dir) = &args.agent_check {
        return agent_check::run(dir, args.rehearse).await;
    }
    if let Some(dir) = &args.door_check {
        return door_check::run(
            dir,
            args.rehearse,
            args.real.as_deref(),
            args.second_question,
        )
        .await;
    }
    if args.rehearse {
        bail!("--rehearse goes with --agent-check or --door-check");
    }
    if !args.score_cleanup.is_empty() {
        return speechscore::run_cleanup(
            &args.score_cleanup,
            &samples_dir(),
            args.out.as_deref(),
            args.per_clip.as_deref(),
        );
    }
    if !args.score_routing.is_empty() {
        return speechscore::run_routing(&args.score_routing, &samples_dir(), args.out.as_deref());
    }
    if !args.score_speech.is_empty() {
        return speechscore::run(
            &args.score_speech,
            &samples_dir(),
            args.out.as_deref(),
            args.per_clip.as_deref(),
        );
    }
    if let Some(name) = &args.record {
        return mic::record(name, &samples_dir()).await;
    }
    if args.net {
        let hosts: Vec<String> = if args.net_host.is_empty() {
            net::DEFAULT_HOSTS.iter().map(|h| (*h).to_owned()).collect()
        } else {
            args.net_host.clone()
        };
        print!("{}", net::report(&hosts).await);
        return Ok(());
    }
    if args.check_cases {
        return check_cases(&args);
    }
    if !args.openrouter_route.is_empty() {
        let routes = args
            .openrouter_route
            .iter()
            .map(|r| orproxy::parse_route(r))
            .collect::<Result<_>>()?;
        let relay = orproxy::Relay {
            routes,
            cap_usd: args.openrouter_cap_usd,
            log: args.openrouter_log.clone(),
        };
        let base = orproxy::start(relay, http_client()?, orproxy::UPSTREAM.to_owned()).await?;
        if args.relay_only {
            println!("relay {base}");
            loop {
                tokio::time::sleep(Duration::from_secs(3600)).await;
            }
        }
        commands::OPENROUTER_BASE
            .set(base)
            .map_err(|_| anyhow::anyhow!("relay started twice"))?;
    }
    if !args.split.is_empty() {
        return split_run(&args).await;
    }
    if !args.stage2.is_empty() {
        return stage2_run(&args).await;
    }
    if args.free_plan {
        return free_plan_run(&args).await;
    }
    if args.commands {
        return commands_run(&args).await;
    }
    if args.mail {
        return mail_run(&args).await;
    }
    if args.replay {
        let saved = replay::load_transcripts(
            &args
                .transcripts
                .clone()
                .unwrap_or_else(|| samples_dir().join("transcripts.json")),
        )?;
        let saved = only_named(saved, &args.samples)?;
        if args.stt_provider == SttProvider::Fake {
            return replay_run(&args, &saved, &replacing(&args, FakeCleanup)?).await;
        }
        let llm = replacing(&args, chat_cleanup(&args, http_client()?)?)?;
        return replay_run(&args, &saved, &llm).await;
    }
    // Samples are read before any key is read and before anything touches the network.
    let clips = match (args.mic, args.stt_provider) {
        (true, _) => Vec::new(),
        (false, SttProvider::Fake) => fake::clips(),
        (false, _) => audio::load_clips(&samples_dir(), &args.samples)?,
    };
    if args.stt_provider == SttProvider::Fake {
        return run(&args, clips, &FakeSpeech, &replacing(&args, FakeCleanup)?).await;
    }
    // One client for the upload and the cleanup, so both use the same warm connection.
    let http = http_client()?;
    let languages = match args.languages.as_str() {
        "off" => Vec::new(),
        list => list.split(',').map(|code| code.trim().to_owned()).collect(),
    };
    let trace = std::env::var_os("FLOWBENCH_TRACE").is_some();
    let live_model = live_model(&args);
    let url = realtime_url(&args);
    match args.stt_provider {
        SttProvider::Openai => {
            let stt = OpenAiSpeech {
                http: http.clone(),
                key: http::key_from_env(openai::KEY_ENV)?,
                file_url: openai::FILE_URL.to_owned(),
                realtime_url: url,
                file_model: args.stt_file_model.clone(),
                live_model,
                languages,
                delay: args.stt_delay.clone(),
                trace,
            };
            run_speech(&args, clips, &stt, &http).await
        }
        SttProvider::Speechmatics => {
            let max_delay = args
                .stt_delay
                .as_deref()
                .map(|d| d.parse::<f64>())
                .transpose()
                .context("--stt-delay for Speechmatics is max_delay in seconds, such as 0.7")?;
            let vocab = vocab_terms(&args)?;
            if !vocab.is_empty() && !speechmatics::takes_vocab(&live_model) {
                eprintln!(
                    "Speechmatics {live_model} refuses additional_vocab; the dictionary goes only \
                     to the cleanup prompt"
                );
            }
            let stt = SpeechmaticsSpeech {
                key: http::key_from_env(speechmatics::KEY_ENV)?,
                url,
                model: live_model,
                languages,
                max_delay,
                vocab,
                trace,
            };
            run_speech(&args, clips, &stt, &http).await
        }
        SttProvider::Deepgram => {
            if args.stt_delay.is_some() {
                bail!("--stt-delay has no meaning for Deepgram");
            }
            let stt = DeepgramSpeech {
                key: http::key_from_env(deepgram::KEY_ENV)?,
                url,
                model: live_model,
                languages,
                wait_for_close: !args.deepgram_finalize_only,
                terms: vocab_terms(&args)?.into_iter().map(|t| t.written).collect(),
                trace,
            };
            run_speech(&args, clips, &stt, &http).await
        }
        SttProvider::Soniox => {
            if args.stt_delay.is_some() {
                bail!("--stt-delay has no meaning for Soniox");
            }
            let stt = SonioxSpeech {
                key: http::key_from_env(soniox::KEY_ENV)?,
                url,
                model: live_model,
                languages,
                terms: vocab_terms(&args)?.into_iter().map(|t| t.written).collect(),
                strict: args.soniox_strict,
                trace,
            };
            run_speech(&args, clips, &stt, &http).await
        }
        SttProvider::Assemblyai => {
            if args.stt_delay.is_some() {
                bail!("--stt-delay has no meaning for AssemblyAI");
            }
            let stt = AssemblyAiSpeech {
                key: http::key_from_env(assemblyai::KEY_ENV)?,
                url,
                model: live_model,
                terms: vocab_terms(&args)?.into_iter().map(|t| t.written).collect(),
                trace,
                wait_close: args.assemblyai_wait_close,
            };
            run_speech(&args, clips, &stt, &http).await
        }
        SttProvider::Gemini => {
            if args.stt_delay.is_some() {
                bail!("--stt-delay has no meaning for Gemini");
            }
            let stt = GeminiSpeech {
                key: http::key_from_env(gemini::KEY_ENV)?,
                url,
                model: live_model,
                terms: vocab_terms(&args)?.into_iter().map(|t| t.written).collect(),
                trace,
            };
            run_speech(&args, clips, &stt, &http).await
        }
        SttProvider::Fake => unreachable!("handled above"),
    }
}

/// `--commands`: the cases through the app's command stages, per stage 3 model; the report goes
/// to target/.
async fn commands_run(args: &Args) -> Result<()> {
    let world = commands::World::new()?;
    let file = args
        .commands_file
        .first()
        .cloned()
        .unwrap_or_else(|| crate_dir().join("commands.json"));
    score_commands(args, &world, &file, None).await?;
    Ok(())
}

/// `--commands --free-plan`: says what it will ask, then asks what is left of each file.
async fn free_plan_run(args: &Args) -> Result<()> {
    let world = commands::World::new()?;
    let files = if args.commands_file.is_empty() {
        vec![
            crate_dir().join("remind.json"),
            crate_dir().join("commands.json"),
        ]
    } else {
        args.commands_file.clone()
    };
    // Answers of another commit are not mixed in.
    let commit = report::commit().replace(|c: char| !c.is_ascii_alphanumeric(), "-");
    let target = crate_dir().join("target");
    let mut todo = Vec::new();
    for file in files {
        let kept = target.join(format!("free-plan-{}-{commit}.jsonl", stem(&file)));
        let calls = commands::calls_left(&world, &commands::load(&file, &world)?, &kept)?;
        println!("{}: about {calls} calls left", file.display());
        if calls > 0 {
            todo.push((file, kept, calls));
        }
    }
    let calls: usize = todo.iter().map(|(_, _, calls)| calls).sum();
    if calls == 0 {
        println!(
            "Nothing left to ask. The answers are in {}",
            target.display()
        );
        return Ok(());
    }
    let most = allowance::MOST as usize;
    let gap = allowance::GAP.as_secs();
    println!(
        "Only {}, for both stages.\n\
About {calls} calls, and one more for each invalid answer. This start makes {most} at most, one \
every {gap} s: about {} minutes.\n\
The key must be from a Groq account on the FREE plan. flowbench cannot tell: on a paid plan \
these calls are charged.\n\
The first call goes in {gap} s. Ctrl-C stops the run; the answers so far are kept.\n",
        args.classifier,
        (calls.min(most) as u64 * gap).div_ceil(60),
    );
    let allowance = Allowance::new(allowance::GAP, allowance::WAIT, allowance::MOST);
    let mut left = 0;
    for (file, kept, calls) in &todo {
        if allowance.over().is_some() {
            left += calls;
            continue;
        }
        let free = commands::Free {
            allowance: &allowance,
            kept,
        };
        let ran = score_commands(args, &world, file, Some(free)).await?;
        if ran.left > 0 {
            left += commands::calls_left(&world, &commands::load(file, &world)?, kept)?;
        } else {
            // All that the build before a change has to be asked: a case that is right is no worse.
            let missed = target.join(format!("free-plan-{}-missed.json", stem(file)));
            std::fs::write(&missed, commands::only(file, &ran.missed)?)?;
            println!("{} not right: {}", ran.missed.len(), missed.display());
        }
    }
    println!("{} calls answered in this start.", allowance.answered());
    if let Some(why) = allowance.over() {
        println!("Stopped: {why}.");
    }
    if left > 0 {
        println!(
            "About {left} calls are left. The answers so far are kept: the same command, a day \
later and on the same commit, goes on from there."
        );
    }
    Ok(())
}

/// A file's name without its extension.
fn stem(file: &Path) -> String {
    let stem = file.file_stem().unwrap_or_default();
    stem.to_string_lossy().into_owned()
}

/// Scores the cases of `file`, and writes the report.
async fn score_commands(
    args: &Args,
    world: &commands::World,
    file: &Path,
    free: Option<commands::Free<'_>>,
) -> Result<commands::Ran> {
    let fixtures = commands::load(file, world)?;
    let now = match commands::said_at(file)? {
        Some(now) => now,
        None => commands::parse_now(&report_command("date", &["+%Y-%m-%d %H:%M"]))?,
    };
    let classifier = commands::chat_model(&args.classifier)?;
    let specs = match free {
        Some(_) => std::slice::from_ref(&args.classifier),
        None => &args.fields[..],
    };
    let (fields, skipped) = commands::candidates(specs)?;
    for line in &skipped {
        println!("Not run: {line}");
    }
    let prices = commands::load_prices(&crate_dir().join("prices.json"))?;
    let header = commands::header()?;
    let ran = commands::run(commands::Options {
        world,
        fixtures: &fixtures,
        classifier: &classifier,
        fields: &fields,
        prices: &prices,
        skipped: &skipped,
        runs: if free.is_some() { 1 } else { args.runs },
        pace: match free {
            Some(_) => Duration::ZERO,
            None => Duration::from_millis(args.pace_ms),
        },
        free,
        stt_ms: &args.stt_ms,
        now,
        time_zone: time_zone(),
        app: args.app.clone(),
        // The app's line for an empty personal dictionary.
        dictionary: String::new(),
    })
    .await?;
    let content = header + &ran.report;
    println!("\n{content}");
    let name = match free {
        Some(_) => format!("free-plan-{}", stem(file)),
        None => "command-models".to_owned(),
    };
    let path = report::write_new(&crate_dir().join("target"), &name, &content)?;
    println!("Written to {}", path.display());
    Ok(ran)
}

/// `--check-cases`: every case loads and reaches stage 2; no request is sent.
fn check_cases(args: &Args) -> Result<()> {
    let world = stage2::owner_world_in(args.in_mail)?;
    let fixtures = stage2::cases(&world, &case_files(args))?;
    let decided: Vec<&commands::Fixture> = fixtures
        .iter()
        .filter(|f| !stage2::routed(&world, f))
        .collect();
    for f in &decided {
        println!("decided by stage 1: {} {}", f.id, f.text);
    }
    println!(
        "{} cases, {} reach stage 2, {} decided by stage 1",
        fixtures.len(),
        fixtures.len() - decided.len(),
        decided.len()
    );
    if !decided.is_empty() {
        bail!("{} cases do not reach stage 2", decided.len());
    }
    Ok(())
}

/// The case files of --stage2 and --split: those given, else commands.json and routing.json.
fn case_files(args: &Args) -> Vec<PathBuf> {
    if args.commands_file.is_empty() {
        vec![
            crate_dir().join("commands.json"),
            crate_dir().join("routing.json"),
        ]
    } else {
        args.commands_file.clone()
    }
}

/// `--split`: the ways to split command stages 2 and 3 (issue #1037); the report and the calls
/// for the judge go to target/.
async fn split_run(args: &Args) -> Result<()> {
    let world = stage2::owner_world_in(args.in_mail)?;
    let files = case_files(args);
    let remember_world = match args.remember {
        true => Some(stage2::owner_world_in(args.in_mail)?.with_remember()),
        false => None,
    };
    let fixtures = stage2::cases(remember_world.as_ref().unwrap_or(&world), &files)?;
    let (mut setups, skipped) = split::setups(&args.split, &http_client()?)?;
    if args.remember {
        let (with, _) = split::setups(&args.split, &http_client()?)?;
        let without = setups.into_iter().map(|s| s.in_arm(false));
        setups = without
            .chain(with.into_iter().map(|s| s.in_arm(true)))
            .collect();
    }
    if args.in_mail {
        for setup in setups
            .iter_mut()
            .filter(|s| s.label.starts_with("joined: "))
        {
            setup.label.push_str(", thread line");
        }
    }
    for line in &skipped {
        println!("Not run: {line}");
    }
    let prices = commands::load_prices(&crate_dir().join("prices.json"))?;
    let text = args
        .dictionary
        .as_ref()
        .map(std::fs::read_to_string)
        .transpose()?;
    let (dictionary, dictionary_terms) = split::dictionary_line(text.as_deref())?;
    let (body, calls) = split::run(split::Options {
        world: &world,
        remember_world: remember_world.as_ref(),
        fixtures: &fixtures,
        setups: &setups,
        skipped: &skipped,
        prices: &prices,
        runs: args.runs,
        pace: Duration::from_millis(args.pace_ms),
        stt_ms: args.stt_ms.iter().copied().max().unwrap_or(0),
        now: commands::parse_now(&report_command("date", &["+%Y-%m-%d %H:%M"]))?,
        time_zone: time_zone(),
        app: args.app.clone(),
        dictionary,
        dictionary_terms,
        cap_usd: args.cap_usd,
    })
    .await?;
    let content = commands::header()?
        .replace("# Command models", "# Splitting command stages 2 and 3")
        + &body;
    println!("\n{content}");
    let dir = crate_dir().join("target");
    let path = report::write_new(&dir, "split", &content)?;
    // The calls beside the report, for judge/fields_judge.py: synthetic cases only.
    let calls_path = path.with_extension("jsonl");
    std::fs::write(&calls_path, calls)?;
    println!("Written to {} and {}", path.display(), calls_path.display());
    Ok(())
}

/// `--stage2`: stage 2 alone, per classifier; the report goes to target/.
async fn stage2_run(args: &Args) -> Result<()> {
    let world = stage2::owner_world_in(args.in_mail)?;
    let files = case_files(args);
    let fixtures = stage2::cases(&world, &files)?;
    let candidates = stage2::candidates(&args.stage2, &http_client()?)?;
    let prices = commands::load_prices(&crate_dir().join("prices.json"))?;
    let body = stage2::run(stage2::Options {
        world: &world,
        fixtures: &fixtures,
        candidates: &candidates,
        prices: &prices,
        runs: args.runs,
        pace: Duration::from_millis(args.pace_ms),
    })
    .await?;
    let content = commands::header()?.replace("# Command models", "# Stage 2 classifiers") + &body;
    println!("\n{content}");
    let path = report::write_new(&crate_dir().join("target"), "stage2-classifiers", &content)?;
    println!("Written to {}", path.display());
    Ok(())
}

/// `--mail`: drafts and summaries on the invented threads; the reports go to target/.
async fn mail_run(args: &Args) -> Result<()> {
    let set = mail::load(&args.mail_file.clone().unwrap_or_else(|| {
        crate_dir().join("../../crates/hyperme-quality/sets/mail/threads.json")
    }))?;
    let http = http_client()?;
    let endpoints = args
        .mail_model
        .iter()
        .map(|spec| commands::Endpoint::parse(spec, http.clone()))
        .collect::<Result<Vec<_>>>()?;
    let guards: Vec<Option<mail::Guard>> = endpoints
        .iter()
        .map(|e| {
            (net::host_of(&e.base_url) == Some("api.groq.com")).then(|| mail::Guard {
                gap: Duration::from_millis(args.groq_gap_ms),
                token_cap: args.groq_token_cap,
                min_requests_left: args.groq_min_requests_left,
            })
        })
        .collect();
    let (records, spend) = mail::run(&mail::Options {
        set: &set,
        endpoints: &endpoints,
        guards: &guards,
        runs: args.runs,
        pace: Duration::from_millis(args.pace_ms),
    })
    .await?;
    let (date, clock) = report::today()?;
    let content = format!(
        "# Mail drafts and summaries, {date}\n\n| Item | Value |\n| --- | --- |\n| Date | {date}, {clock} |\n\
| Machine | {} |\n| Network | {} |\n| Commit | {} |\n| Runs | {} |\n\n{}",
        report::machine(),
        report::network_interface(),
        report::commit(),
        args.runs,
        mail::markdown(&set, &endpoints, &records) + &mail::spend_table(&endpoints, &spend)
    );
    println!("\n{content}");
    let target = crate_dir().join("target");
    let path = report::write_new(&target, "mail-bench", &content)?;
    let texts = report::write_new(
        &target,
        "mail-answers",
        &mail::texts(&set, &endpoints, &records),
    )?;
    println!("Written to {} and {}", path.display(), texts.display());
    Ok(())
}

fn report_command(program: &str, args: &[&str]) -> String {
    std::process::Command::new(program)
        .args(args)
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
        .unwrap_or_default()
}

/// The Mac's time zone name, such as Europe/Madrid, from the /etc/localtime link.
fn time_zone() -> String {
    std::fs::read_link("/etc/localtime")
        .ok()
        .and_then(|p| {
            let p = p.to_string_lossy().into_owned();
            p.split_once("zoneinfo/").map(|(_, zone)| zone.to_owned())
        })
        .unwrap_or_else(|| "UTC".to_owned())
}

fn live_model(args: &Args) -> String {
    args.stt_live_model
        .clone()
        .unwrap_or_else(|| args.stt_provider.default_live_model().to_owned())
}

/// Our runs send only open-weight models through OpenRouter (`hyperme_core::own_runs`): checked
/// for every flag that can name one, before the run reads a key or starts the relay.
fn refuse_closed_on_openrouter(args: &Args) -> Result<()> {
    let specs = [&args.split, &args.stage2, &args.fields, &args.mail_model]
        .into_iter()
        .flatten()
        .chain([&args.classifier]);
    commands::check_openrouter_specs(specs.map(String::as_str))?;
    for route in &args.openrouter_route {
        orproxy::parse_route(route)?;
    }
    hyperme_core::own_runs::check_endpoint(&args.llm_base_url, &args.llm_model)
        .map_err(|e| anyhow::anyhow!(e))
}

fn realtime_url(args: &Args) -> String {
    args.realtime_url
        .clone()
        .unwrap_or_else(|| args.stt_provider.default_url().to_owned())
}

fn http_client() -> Result<reqwest::Client> {
    reqwest::Client::builder()
        .timeout(REQUEST_TIMEOUT)
        .build()
        .context("creating the HTTP client")
}

fn chat_cleanup(args: &Args, http: reqwest::Client) -> Result<ChatCleanup> {
    Ok(ChatCleanup {
        http,
        base_url: args.llm_base_url.trim_end_matches('/').to_owned(),
        key: http::key_from_env(&args.llm_key_env)?,
        key_env: args.llm_key_env.clone(),
        model: args.llm_model.clone(),
        reasoning_effort: (args.reasoning_effort != "off").then(|| args.reasoning_effort.clone()),
        prompt: cleanup::prompt_named(&args.prompt)? + &vocab::prompt_line(&vocab_terms(args)?),
    })
}

/// The terms for the substitution step: none with `--vocab-replace off`.
fn replace_terms(args: &Args) -> Result<Vec<vocab::Term>> {
    if args.vocab_replace == "off" {
        return Ok(Vec::new());
    }
    vocab_terms(args)
}

fn replacing<C>(args: &Args, inner: C) -> Result<vocab::Replacing<C>> {
    Ok(vocab::Replacing {
        inner,
        terms: replace_terms(args)?,
    })
}

fn vocab_terms(args: &Args) -> Result<Vec<vocab::Term>> {
    args.vocab
        .as_deref()
        .map(vocab::load)
        .transpose()
        .map(Option::unwrap_or_default)
}

/// Keeps the named samples, in the order given; all when no name is given.
fn only_named(saved: Vec<replay::Saved>, names: &[String]) -> Result<Vec<replay::Saved>> {
    if names.is_empty() {
        return Ok(saved);
    }
    names
        .iter()
        .map(|name| {
            saved
                .iter()
                .find(|s| &s.sample == name)
                .cloned()
                .with_context(|| format!("no saved transcript for {name}"))
        })
        .collect()
}

/// `--replay`: the transcripts through the cleanup, then the table and two files: numbers in
/// docs/results/, texts in samples/.
async fn replay_run<C: CleanupProvider>(
    args: &Args,
    saved: &[replay::Saved],
    llm: &C,
) -> Result<()> {
    let fake = args.stt_provider == SttProvider::Fake;
    if fake {
        println!("{FAKE_BANNER}\n");
    }
    llm.warm()
        .await
        .context("the cleanup connection could not be opened")?;
    let gold_path = args
        .gold
        .clone()
        .unwrap_or_else(|| samples_dir().join("gold.json"));
    let gold = replay::load_gold(&gold_path)?;
    println!(
        "Replaying {} transcript(s), {} run(s), through {} at {} with prompt {}.\n\
         Times in ms from the moment the request is sent.\n",
        saved.len(),
        args.runs,
        args.llm_model,
        args.llm_base_url,
        args.prompt
    );
    let deadline = Duration::from_millis(args.llm_deadline_ms);
    let results = replay::run_all(llm, saved, args.runs, deadline).await;
    let rows = replay::summarise(&results, &gold);
    println!("\n{}", replay::table(&rows));

    let (date, clock) = report::today()?;
    let mut settings = vec![
        ("Machine", report::machine()),
        ("Transcripts", saved.len().to_string()),
        ("Runs", args.runs.to_string()),
        ("Cleanup deadline", format!("{} ms", args.llm_deadline_ms)),
        ("Prompt", format!("`{}`", args.prompt)),
        (
            "Tool",
            format!("`spikes/flowbench` at {}", report::commit()),
        ),
    ];
    if !fake {
        let host = net::host_of(&args.llm_base_url).unwrap_or("the cleanup host");
        settings.extend([
            (
                "Cleanup",
                format!("`{}` at `{}`", args.llm_model, args.llm_base_url),
            ),
            ("Reasoning effort", args.reasoning_effort.clone()),
            (
                "Network",
                format!(
                    "{}; TCP round trip {}",
                    report::network_interface(),
                    net::summary(host).await
                ),
            ),
        ]);
    }
    let markdown = replay::markdown((&date, &clock), &settings, &rows, !gold.is_empty());
    let slug: String = args
        .llm_model
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let title = format!(
        "Replay {date}, {} with prompt {}",
        args.llm_model, args.prompt
    );
    let texts = replay::texts(&results, &gold, &title);
    if fake {
        let dir = crate_dir().join("target");
        std::fs::create_dir_all(&dir)?;
        std::fs::write(dir.join("replay-fake.md"), &markdown)?;
        println!(
            "\nResults written to {}",
            dir.join("replay-fake.md").display()
        );
        return Ok(());
    }
    let numbers = report::write_new(
        &crate_dir().join("../../docs/results"),
        &format!("replay-{date}"),
        &markdown,
    )?;
    let private = report::write_new(&samples_dir(), &format!("replay-{date}-{slug}"), &texts)?;
    println!("\nNumbers written to {}", numbers.display());
    println!(
        "Texts written to {} (not in the repository)",
        private.display()
    );
    if gold.is_empty() {
        let draft = samples_dir().join("gold-draft.json");
        std::fs::write(&draft, replay::gold_draft(&results))?;
        println!(
            "No gold texts yet. Correct {} to what you would send, save it as {}, and the \
             next replay scores zero-edit rate.",
            draft.display(),
            gold_path.display()
        );
    }
    Ok(())
}

async fn timed(work: impl Future<Output = Result<()>>) -> Result<u128> {
    let start = Instant::now();
    work.await?;
    Ok(start.elapsed().as_millis())
}

/// The speech run with the cleanup the arguments ask for: none with `--no-cleanup`.
async fn run_speech<S: SpeechProvider>(
    args: &Args,
    clips: Vec<Clip>,
    stt: &S,
    http: &reqwest::Client,
) -> Result<()> {
    if args.no_cleanup {
        return run(args, clips, stt, &cleanup::PassThrough).await;
    }
    let llm = replacing(args, chat_cleanup(args, http.clone())?)?;
    run(args, clips, stt, &llm).await
}

async fn run<S: SpeechProvider, C: CleanupProvider>(
    args: &Args,
    clips: Vec<Clip>,
    stt: &S,
    llm: &C,
) -> Result<()> {
    let fake = args.stt_provider == SttProvider::Fake;
    let deadline = Duration::from_millis(args.llm_deadline_ms);
    if fake {
        println!("{FAKE_BANNER}\n");
    }

    // Before any audio is sent: check the cleanup key and URL, and time the connection.
    let cold_ms = timed(llm.warm())
        .await
        .context("the cleanup connection could not be opened")?;
    let warm_ms = timed(llm.warm()).await?;

    if args.mic {
        return mic::dictate(stt, llm, deadline).await;
    }
    let count = |lang| clips.iter().filter(|c| c.lang == Some(lang)).count();
    let samples = format!("{} Spanish, {} English", count(Lang::Es), count(Lang::En));
    println!(
        "{samples}; {} run(s); both pipelines. Times in ms from key release.\n",
        args.runs
    );

    let pipelines = match args.pipelines.as_str() {
        "a" => vec![pipeline::Pipeline::A],
        "b" => vec![pipeline::Pipeline::B],
        _ => vec![pipeline::Pipeline::A, pipeline::Pipeline::B],
    };
    let results = pipeline::run_all(stt, llm, &clips, args.runs, deadline, &pipelines).await;
    if let Some(path) = &args.speech_json {
        speechscore::write_lines(path, &results)?;
        println!(
            "Speech lines written to {} (not in the repository)",
            path.display()
        );
    }
    let rows = stats::aggregate(&results);
    println!("\n{}", report::console_texts(&results));
    println!("{}", report::console_table(&rows));
    if fake {
        println!("{FAKE_BANNER}");
    }
    for line in report::gate_lines(&rows, &results) {
        println!("{line}");
    }

    let (date, clock) = report::today()?;
    let mut network = format!(
        "{}; cold HTTPS request to the cleanup host {cold_ms} ms, warm round trip {warm_ms} ms",
        report::network_interface()
    );
    if !fake {
        let speech_url = realtime_url(args);
        let mut hosts = vec![net::host_of(&speech_url), net::host_of(&args.llm_base_url)];
        hosts.dedup();
        let trips: Vec<String> =
            futures_util::future::join_all(hosts.into_iter().flatten().map(net::summary)).await;
        network.push_str(&format!("; TCP round trip {}", trips.join(", ")));
    }
    let mut settings = vec![
        ("Samples", samples),
        ("Runs", args.runs.to_string()),
        ("Cleanup deadline", format!("{} ms", args.llm_deadline_ms)),
    ];
    if !fake {
        settings.extend([
            (
                "Speech, streaming (B)",
                format!("`{}` at `{}`", live_model(args), realtime_url(args)),
            ),
            (
                "Speech, upload (A)",
                if args.stt_provider == SttProvider::Openai {
                    format!("`{}`", args.stt_file_model)
                } else {
                    "not run: this provider only streams".to_owned()
                },
            ),
            ("Language hints", args.languages.clone()),
            (
                "Live model delay",
                args.stt_delay.clone().unwrap_or("not sent".to_owned()),
            ),
            ("Prompt", format!("`{}`", args.prompt)),
            (
                "Dictionary",
                match vocab_terms(args) {
                    Ok(terms) if !terms.is_empty() => format!("{} terms", terms.len()),
                    _ => "none".to_owned(),
                },
            ),
            (
                "Cleanup",
                format!("`{}` at `{}`", args.llm_model, args.llm_base_url),
            ),
            ("Reasoning effort", args.reasoning_effort.clone()),
        ]);
    }
    let info = RunInfo {
        date,
        clock,
        fake,
        machine: report::machine(),
        network: if fake { "not used".to_owned() } else { network },
        commit: report::commit(),
        settings,
    };
    let markdown = report::markdown(&info, &rows, &results);
    let path = if fake {
        // Simulated numbers never go into docs/results/.
        let path = crate_dir().join("target").join("speed-test-fake.md");
        std::fs::create_dir_all(crate_dir().join("target"))?;
        std::fs::write(&path, markdown).with_context(|| format!("writing {}", path.display()))?;
        path
    } else if args.no_cleanup {
        // A speech-only run's file is not a speed test; its numbers come from --score-speech.
        report::write_new(
            &samples_dir(),
            &format!("speech-run-{}", info.date),
            &markdown,
        )?
    } else {
        let dir = crate_dir().join("../../docs/results");
        report::write_new(&dir, &format!("speed-test-{}", info.date), &markdown)?
    };
    println!("\nResults written to {}", path.display());
    if !fake {
        let saved = samples_dir().join("transcripts.json");
        let count = replay::save_transcripts(&saved, &results)?;
        println!(
            "Raw transcripts of {count} sample(s) saved to {} for --replay (not in the repository)",
            saved.display()
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Issue 34, AC-4: the substitution step is on by default and `--vocab-replace off` turns it
    /// off, while the dictionary still reaches the prompt.
    #[test]
    fn vocab_replace_can_be_turned_off() {
        let dir = std::env::temp_dir().join(format!("flowbench-vocab-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("vocab.txt");
        std::fs::write(&file, "Zentrix: zen trix\n").unwrap();
        let path = file.to_str().unwrap();

        let on = Args::try_parse_from(["flowbench", "--vocab", path]).unwrap();
        assert_eq!(replace_terms(&on).unwrap().len(), 1);
        let off =
            Args::try_parse_from(["flowbench", "--vocab", path, "--vocab-replace", "off"]).unwrap();
        assert!(replace_terms(&off).unwrap().is_empty());
        assert_eq!(vocab_terms(&off).unwrap().len(), 1);
        assert!(Args::try_parse_from(["flowbench", "--vocab-replace", "maybe"]).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Owner's rule of 24 December 2026: every flag that can name an OpenRouter model is checked
    /// before the run starts.
    #[test]
    fn every_model_flag_refuses_a_closed_model_on_openrouter() {
        let refused = |flags: &[&str]| {
            let args = Args::try_parse_from([&["flowbench"], flags].concat()).unwrap();
            refuse_closed_on_openrouter(&args).is_err()
        };
        let closed = "openrouter:openai/gpt-6-luna:none";
        for flag in ["--stage2", "--classifier", "--fields", "--mail-model"] {
            assert!(refused(&[flag, closed]), "{flag}");
        }
        assert!(refused(&[
            "--split",
            "joined:openrouter:openai/gpt-6-luna:none"
        ]));
        assert!(refused(&["--openrouter-route", "openai/gpt-6-luna=openai"]));
        let base = "https://openrouter.ai/api/v1";
        assert!(refused(&["--llm-base-url", base]));
        assert!(!refused(&[
            "--llm-base-url",
            base,
            "--llm-model",
            "openai/gpt-oss-20b"
        ]));
        assert!(!refused(&[]));
    }
}
