//! Spec 381 slice 6, "Privacy, history and traces" (`specs/381-mail-triage/spec.md`, AC-17;
//! R-14, R-24, R-30, R-32, R-33): the marker-word test. Invented marker words sit only in a
//! synthetic thread's body after its preview line, in its subject, in the fake draft and summary
//! texts and in the error bodies of a failing `get_thread` and a failing model. A Draft, a failed
//! Draft of each kind, a summary, a follow-up and a failed summary then run through the app's
//! own code paths (`draft::prepare` under the Draft's root span, `chats::run_turn`, the command
//! log rows of `voice_commands::log_row`) with the real trace store, command log, warnings file
//! and timing log in a temporary folder. Then every file is read back byte by byte, and a Report
//! a problem bundle is built from them, and no marker may be there.
//!
//! The timing log writes only pasted dictations, so a Draft or a summary leaves it empty by
//! construction (its sink is wired in anyway); crash files are not made here: a panic's file
//! holds the panic's message and place, and no mail path panics with mail in its message.
//!
//! The summary and its follow-up are kept in their Chat thread by design (R-31), so the summary
//! marker is checked everywhere but there; the body, draft and error markers nowhere at all.
//! Synthetic data only: no network, no key, nothing of the owner's folders.

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use hyperme_core::chat::{AnswerEvent, AnswerModel, Message, ToolRunner};
use hyperme_core::commands::tools::Tool;
use hyperme_core::config::{Config, Retention};
use hyperme_core::mail::draft::{self, AboutUser, Inputs};
use hyperme_core::mail::summary::{Kind, SUMMARIZE_MAIL};
use hyperme_core::sync::{SyncError, ToolCaller};
use hyperme_core::traits::{Error, ErrorKind};
use hyperme_platform::history::{HistorySettings, MailRef, SqliteHistory};
use hyperme_platform::trace_store::{TraceSettings, TraceStore};
use serde_json::{Value, json};
use tokio::sync::mpsc::UnboundedSender;
use tracing::Instrument;
use tracing::instrument::WithSubscriber;

use crate::chats::{MailTurn, Setup};
use crate::voice_commands::{End, Said};

/// In the thread's body, after its preview line.
const BODY: &str = "quillfeather";
/// In the thread's subject: never in the command log, a trace or a log (R-32).
const SUBJECT: &str = "saffronwick";
/// In the fake draft the model writes.
const DRAFT: &str = "marrowlight";
/// In the fake summary and follow-up answers.
const SUMMARY: &str = "tinselgrove";
/// In the error bodies of the failing read and the failing model.
const ERROR: &str = "brackenfold";

/// The markers that may be in no file at all.
const NOWHERE: &[&str] = &[BODY, DRAFT, ERROR];

/// A thread of two messages; the second's first line is its preview, the markers come after.
fn thread() -> Value {
    json!({"messages": [
        {"id": "m-1", "sender": "Me <me@example.test>", "toRecipients": ["alex@example.test"],
         "subject": format!("Invoice {SUBJECT}"), "plaintextBody": "Here is the invoice.",
         "labelIds": ["SENT"]},
        {"id": "m-2", "sender": "Alex Rivera <alex@example.test>",
         "toRecipients": ["me@example.test"], "subject": format!("Re: Invoice {SUBJECT}"),
         "plaintextBody": format!("Could you confirm the payment date?\nThe code is {BODY}-4471 \
                                   and the {BODY} account is closed."),
         "labelIds": ["INBOX"]},
    ]})
}

/// Gmail's `get_thread`: the thread above, or a failure whose body quotes the mail.
enum Gmail {
    Reads,
    Fails,
}

impl ToolCaller for Gmail {
    async fn call(&self, _: &str, tool: &str, _: Value) -> Result<Value, SyncError> {
        assert_eq!(tool, "get_thread");
        match self {
            Gmail::Reads => Ok(thread()),
            Gmail::Fails => Err(SyncError::Failed(format!(
                "HTTP 500: {{\"error\": \"{ERROR}-9 near {BODY}\"}}"
            ))),
        }
    }
}

/// The answers model: answers `text` with its token counts, or fails with a body that quotes
/// the request.
struct Model {
    text: Option<String>,
}

impl AnswerModel for &Model {
    fn model(&self) -> &str {
        "fake-answers"
    }

    async fn stream(
        &self,
        _: &[Message],
        _: &[&Tool],
        events: UnboundedSender<AnswerEvent>,
    ) -> Result<(), Error> {
        match &self.text {
            Some(text) => {
                let _ = events.send(AnswerEvent::Text(text.clone()));
                let _ = events.send(AnswerEvent::Usage {
                    tokens_in: 1500,
                    tokens_out: 150,
                });
                Ok(())
            }
            None => Err(Error {
                kind: ErrorKind::Busy,
                message: format!("groq: HTTP 429: {{\"error\": \"{ERROR}-3 in {BODY}\"}}"),
            }),
        }
    }
}

struct NoTools;

impl ToolRunner for NoTools {
    async fn run(&self, _: &str, _: &Value) -> Result<String, String> {
        Err("none".to_owned())
    }
}

fn answers(text: &str) -> Model {
    Model {
        text: Some(text.to_owned()),
    }
}

fn failing() -> Model {
    Model { text: None }
}

fn mail_pull() -> hyperme_core::registry::Pull {
    let registry = hyperme_core::connector_settings::registry(None, &Default::default()).unwrap();
    registry
        .get("google")
        .unwrap()
        .pulls
        .iter()
        .find(|p| p.into == "mail" && p.thread.is_some())
        .unwrap()
        .clone()
}

fn inputs() -> Inputs<'static> {
    Inputs {
        thread: "t-1042",
        fallback_subject: "Invoice",
        cached: &[],
        today: time::macros::date!(2026 - 12 - 05),
        about: AboutUser {
            email_style: draft::EMAIL_STYLE,
        },
        words: None,
        earlier: &[],
        last_draft: None,
    }
}

/// A Draft as the app runs it: `draft::prepare` inside the Draft's root span.
async fn draft(gmail: &Gmail, model: &Model) -> Result<draft::Prepared, draft::PrepareError> {
    // Chats tests beside this one register the same call sites with no subscriber.
    tracing::callsite::rebuild_interest_cache();
    let root = crate::mail_draft::draft_root();
    root.record("answers_provider", "fake");
    draft::prepare(gmail, &model, &mail_pull(), inputs())
        .instrument(root)
        .await
}

fn setup(model: &Model) -> Result<Setup<&Model>, String> {
    let config = Config::default();
    Ok(Setup {
        model,
        provider: "fake".to_owned(),
        rows: hyperme_core::commands::day::DayRows::new(&config.commands.day),
        context: hyperme_core::commands::stages::Context {
            now: time::macros::datetime!(2026-12-05 09:00),
            rules: hyperme_core::tasks::DayRules::default(),
            time_zone: "Europe/Madrid".to_owned(),
            app: None,
            dictionary: String::new(),
            selection: None,
        },
        deadline: Duration::from_secs(6),
        idle: Duration::from_secs(6),
    })
}

/// A summary's or follow-up's turn about the thread, read through `gmail` as the app reads it.
fn mail_turn(kind: Kind, tie: bool, gmail: &Gmail) -> MailTurn<'_> {
    MailTurn {
        kind,
        tie: tie.then(|| {
            (
                MailRef {
                    account: "google:personal".to_owned(),
                    thread: "t-1042".to_owned(),
                },
                "Alex Rivera · Invoice".to_owned(),
            )
        }),
        read: Box::pin(async move {
            hyperme_core::sync::read_thread(gmail, &mail_pull(), "t-1042")
                .await
                .map_err(|error| crate::mail_summary::read_failure(error, "personal"))
        }),
        today: time::macros::date!(2026 - 12 - 05),
    }
}

/// What the command log keeps of a summary said aloud (R-32): the words, the label, the account
/// and the outcome's step, as `mail_summary` sets them.
fn summary_said(steps: Vec<String>) -> Said {
    Said {
        words: "summarize the mail from Alex".to_owned(),
        pid: None,
        dictation: None,
        tool: SUMMARIZE_MAIL.to_owned(),
        text: "summarize the mail from Alex".to_owned(),
        label: crate::voice_commands::label_of(SUMMARIZE_MAIL),
        class: "read",
        fields: Some(json!({"from": "Alex"}).to_string()),
        field: None,
        steps,
        link: None,
        trace_key: None,
        retry_of: None,
        account: Some("google:personal".to_owned()),
    }
}

/// Every file under `dir`, with its bytes as text (lossy: a marker is plain ASCII).
fn files(dir: &Path) -> Vec<(PathBuf, String)> {
    let mut out = Vec::new();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return out;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            out.extend(files(&path));
        } else if let Ok(bytes) = std::fs::read(&path) {
            out.push((path, String::from_utf8_lossy(&bytes).into_owned()));
        }
    }
    out
}

fn assert_none(place: &str, text: &str, markers: &[&str]) {
    for marker in markers {
        assert!(
            !text.contains(marker),
            "{place} holds the marker {marker}:\n{text}"
        );
    }
}

/// AC-17 (R-14, R-24, R-30, R-32, R-33): after a Draft, a summary with a follow-up, and their
/// failures, no file under the data folder or the log folder, nor a report bundle built after,
/// holds a body, draft or error marker; the logs hold the failures by kind; the command log rows
/// hold the words or the button, the label, the account and the outcome, and no subject; the
/// traces hold the Draft's and the summary's read, answer, tokens and outcome.
#[test]
fn spec381_ac17_no_mail_word_reaches_the_disk() {
    let root =
        std::env::temp_dir().join(format!("hyperme-app-mail-privacy-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let data = root.join("data");
    let logs = root.join("Logs").join("HyperMe");
    std::fs::create_dir_all(&logs).unwrap();

    // The app's stores and logs, as `runtime::start` makes them, in the temporary folder.
    let history_dir = data.join("history");
    let history = Mutex::new(
        SqliteHistory::open(
            &history_dir,
            HistorySettings {
                enabled: true,
                retention: Retention::Days(30),
                size_limit_bytes: 1 << 30,
            },
        )
        .unwrap(),
    );
    let traces = Arc::new(
        TraceStore::open(
            &history_dir.join("history.sqlite3"),
            TraceSettings {
                keep: true,
                history: true,
                retention: Retention::Days(30),
            },
        )
        .unwrap(),
    );
    let timing = Arc::new(hyperme_core::trace::TimingSink::new(
        Arc::new(AtomicBool::new(true)),
        hyperme_platform::timing::FileTimingLog::new(
            logs.join("timing.tsv"),
            hyperme_platform::timing::Names {
                speech_provider: "fake".to_owned(),
                speech_model: "fake".to_owned(),
                cleanup_provider: "fake".to_owned(),
                cleanup_model: "fake".to_owned(),
            },
        ),
    ));
    let warnings_path = logs.join("warnings.log");
    let warnings = hyperme_core::warnings::WarningsLayer::new(
        Arc::new(hyperme_platform::log_file::RotatingFile::new(
            warnings_path.clone(),
            hyperme_platform::log_file::LIMIT,
        )),
        None,
    );
    let sinks: Vec<Arc<dyn hyperme_core::trace::TraceSink>> = vec![traces.clone(), timing];
    let dispatch = hyperme_core::trace::subscriber_with(sinks, warnings);

    let log = |end: End, said: &Said| {
        let row = crate::voice_commands::log_row(end, said, None);
        history.lock().unwrap().log_command(row).unwrap();
    };
    let target = crate::mail_draft::Target {
        account: "google:personal".to_owned(),
        thread: "t-1042".to_owned(),
        chat: None,
    };

    let run = async {
        // Another test thread may have cached "no subscriber wants this" for the call sites.
        tracing::callsite::rebuild_interest_cache();

        // A Draft that reaches its card, then ↵ saves it.
        let ready = draft(
            &Gmail::Reads,
            &answers(&format!("Hi Alex,\n\n{DRAFT} works.")),
        )
        .await
        .unwrap();
        assert!(ready.body.contains(DRAFT), "the fake's draft is used");
        let mut said = crate::mail_draft::said(&target);
        said.steps.push("Saved after ↵".to_owned());
        said.link = Some("https://mail.google.com/mail/#drafts?compose=r-1".to_owned());
        log(End::Confirmed, &said);

        // A Draft whose read fails, and one whose model fails, each with mail in its error.
        for (gmail, model) in [(Gmail::Fails, answers("unused")), (Gmail::Reads, failing())] {
            let error = draft(&gmail, &model).await.unwrap_err();
            assert_none("the Draft's card line", &error.words("personal"), NOWHERE);
            let mut said = crate::mail_draft::said(&target);
            said.steps.push("Not saved".to_owned());
            log(End::Failed, &said);
        }

        // A summary, then a follow-up in its thread.
        let summary = answers(&format!("Alex asks to confirm the date; {SUMMARY} noted."));
        // Again before each Chat turn: the chats tests running beside this one register the same
        // call sites with no subscriber, and the question spans were lost without it.
        tracing::callsite::rebuild_interest_cache();
        let (thread, _) = crate::chats::run_turn(
            &history,
            || setup(&summary),
            None,
            None,
            "summarize the mail from Alex",
            None,
            &NoTools,
            Some(mail_turn(Kind::Summary, true, &Gmail::Reads)),
            |_| {},
            |_| {},
        )
        .await
        .unwrap();
        log(End::Done, &summary_said(vec!["Summary shown".to_owned()]));
        let follow = answers(&format!("Friday, as in {SUMMARY}."));
        tracing::callsite::rebuild_interest_cache();
        crate::chats::run_turn(
            &history,
            || setup(&follow),
            Some(thread),
            None,
            "what date did she ask for?",
            None,
            &NoTools,
            Some(mail_turn(Kind::FollowUp, false, &Gmail::Reads)),
            |_| {},
            |_| {},
        )
        .await
        .unwrap();

        // A summary whose read fails, and one whose model fails.
        for (gmail, model) in [(Gmail::Fails, answers("unused")), (Gmail::Reads, failing())] {
            tracing::callsite::rebuild_interest_cache();
            let (_, outcome) = crate::chats::run_turn(
                &history,
                || setup(&model),
                None,
                None,
                "summarize the mail from Alex",
                None,
                &NoTools,
                Some(mail_turn(Kind::Summary, true, &gmail)),
                |_| {},
                |_| {},
            )
            .await
            .unwrap();
            let hyperme_core::chat::AnswerOutcome::Failed(error) = outcome else {
                panic!("a failure");
            };
            let why = crate::chats::short_failure(&error.message);
            log(
                End::Failed,
                &summary_said(vec![format!("No summary: {why}")]),
            );
        }
    };
    tauri::async_runtime::block_on(run.with_subscriber(dispatch));
    traces.flush();

    // Every file the app keeps, in both folders.
    let all = [files(&data), files(&root.join("Logs"))].concat();
    assert!(
        all.iter().any(|(p, _)| p.ends_with("warnings.log")),
        "the warnings file was written: {all:?}"
    );
    for (path, text) in &all {
        assert_none(&path.display().to_string(), text, NOWHERE);
    }
    for (path, text) in all.iter().filter(|(p, _)| p.starts_with(root.join("Logs"))) {
        assert_none(&path.display().to_string(), text, &[SUMMARY, SUBJECT]);
    }

    // The warnings file holds each failure by its kind and nothing of the mail (R-30).
    let warned = std::fs::read_to_string(&warnings_path).unwrap();
    assert!(warned.contains("draft: read"), "{warned}");
    assert!(warned.contains("draft: model_busy"), "{warned}");
    assert!(warned.contains("mail summary: read"), "{warned}");
    assert!(warned.contains("mail summary: model_busy"), "{warned}");

    // The command log: the words or the button, the label, the account and the outcome (R-32).
    let rows = history
        .lock()
        .unwrap()
        .commands(
            None,
            50,
            hyperme_platform::history::CommandGroup::All,
            "",
            i64::MAX,
        )
        .unwrap();
    assert_eq!(rows.len(), 6, "one row per command");
    for row in &rows {
        let text = format!("{row:?}");
        assert_none(
            "a command log row",
            &text,
            &[BODY, DRAFT, ERROR, SUMMARY, SUBJECT],
        );
        assert!(!text.contains("alex@example.test"), "no recipient: {text}");
        assert!(["Draft reply", "Mail summary"].contains(&row.label.as_str()));
        assert!(row.outcome.is_some(), "{text}");
    }
    let said: Vec<_> = rows.iter().filter_map(|r| r.said.as_deref()).collect();
    assert!(said.contains(&"Draft") && said.contains(&"summarize the mail from Alex"));

    // The traces: the Draft's and the summary's read, answer, tokens and outcome (R-33), and no
    // mail word or subject in any of them.
    let stored = traces.traces_since(i64::MIN, 100).unwrap();
    let text = format!("{stored:?}");
    assert_none(
        "the trace store",
        &text,
        &[BODY, DRAFT, ERROR, SUMMARY, SUBJECT],
    );
    let drafts: Vec<_> = stored
        .iter()
        .filter(|t| t.spans[0].name == "draft")
        .collect();
    assert_eq!(drafts.len(), 3, "{text}");
    let card = drafts.iter().find(|t| t.outcome == "card").expect("a card");
    let names: Vec<&str> = card.spans.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["draft", "mail_read", "answer"], "{text}");
    let answer = &card.spans[2];
    assert_eq!(answer.fields.get("tokens_in"), Some(&json!(1500)), "{text}");
    assert_eq!(answer.fields.get("tokens_out"), Some(&json!(150)), "{text}");
    assert_eq!(card.spans[1].fields.get("messages"), Some(&json!(2)));
    let root_fields = &card.spans[0].fields;
    assert_eq!(
        root_fields.get("answers_model"),
        Some(&json!("fake-answers"))
    );
    assert_eq!(root_fields.get("answers_provider"), Some(&json!("fake")));
    let kinds: Vec<_> = drafts
        .iter()
        .filter_map(|t| t.spans[0].fields.get("error_kind"))
        .collect();
    assert_eq!(kinds.len(), 2, "{text}");
    let questions: Vec<_> = stored
        .iter()
        .filter(|t| t.spans[0].name == "question")
        .collect();
    assert_eq!(questions.len(), 4, "{text}");
    assert!(
        questions
            .iter()
            .any(|t| t.spans.iter().any(|s| s.name == "mail_read")),
        "{text}"
    );

    // A Report a problem bundle built afterwards, from those traces and that file (spec 200).
    let rows: Vec<_> = stored.iter().map(|t| t.row()).collect();
    let warnings = hyperme_platform::log_file::last_lines(&warnings_path, 200);
    let config = hyperme_core::report::config_table("");
    let parts = hyperme_core::report::Parts {
        created: "2026-12-05 09:00 +01:00".to_owned(),
        now_ms: i64::MAX / 2,
        description: String::new(),
        system: hyperme_core::report::System {
            version: "0.3.0".to_owned(),
            build: "test".to_owned(),
            os: "macOS".to_owned(),
            chip: "Apple".to_owned(),
            memory_gb: 16,
        },
        config: &config,
        traces: &rows,
        warnings: &warnings,
        crashes: &[],
        reports: &[],
        home: None,
    };
    let view = hyperme_core::diagnostics::compute(&rows, i64::MAX / 2);
    let bundle = hyperme_core::report::build(&parts, &view);
    assert!(bundle.text.contains("draft: read"), "{}", bundle.text);
    assert_none(
        "the report bundle",
        &bundle.text,
        &[BODY, DRAFT, ERROR, SUMMARY, SUBJECT],
    );

    drop(history);
    let _ = std::fs::remove_dir_all(&root);
}
