//! Spec 381 slice 6, "Privacy, history and traces" (`specs/381-mail-triage/spec.md`, AC-17;
//! R-14, R-24, R-30, R-32, R-33): the marker-word test. Invented marker words sit only in a
//! synthetic thread's body after its preview line, in its subject, in the fake draft and summary
//! texts and in the error bodies of a failing `get_thread`, a failing model and a `create_draft`
//! Gmail refuses (the providers' fake MCP server). A Draft saved after ↵, a refused save, a failed
//! Draft of each kind, a summary, a follow-up and a failed summary then run through the app's
//! own code paths (`draft::prepare` under the Draft's root span, `mail_draft::write_draft` and
//! `said_after`, `chats::run_turn`, the command
//! log rows of `voice_commands::log_row`) with the real trace store, command log, warnings file
//! and timing log in a temporary folder. Issue 644 adds a summary typed in Chat whose thread
//! the Gmail search found (`sync::search_mail`, its answer holding the body marker in its
//! snippet), its turn and its row. Then every file is read back byte by byte, and a Report
//! a problem bundle is built from them, and no marker may be there.
//!
//! The timing log writes only pasted dictations, so a Draft or a summary leaves it empty by
//! construction (its sink is wired in anyway); crash files are not made here: a panic's file
//! holds the panic's message and place, and no mail path panics with mail in its message.
//!
//! The summary and its follow-up are kept in their Chat thread by design (R-31), so the summary
//! marker is checked everywhere but there; the body, draft and error markers nowhere at all.
//! Synthetic data only: no network beyond the fake server on loopback, no key, nothing of the
//! owner's folders.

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
use hyperme_platform::history::{ChatSettings, HistorySettings, MailRef, SqliteHistory};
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
    let root = crate::mail_draft::draft_root();
    crate::mail_draft::record_task(&root, "fake", Some("low"));
    draft::prepare(gmail, &model, &mail_pull(), inputs())
        .instrument(root)
        .await
}

fn setup(model: &Model) -> Result<Setup<&Model>, String> {
    let config = Config::default();
    Ok(Setup {
        model,
        task: hyperme_core::config::Task::Email,
        provider: "fake".to_owned(),
        reasoning: None,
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

/// Gmail's `search_threads` for a summary typed in Chat (issue 644, AC-8): `found` threads, each
/// with the body marker in its snippet and the subject marker in its subject; it keeps the
/// arguments it got.
struct Search {
    sent: Mutex<Vec<Value>>,
    found: usize,
}

impl Search {
    fn finding(found: usize) -> Search {
        Search {
            sent: Mutex::new(Vec::new()),
            found,
        }
    }
}

impl ToolCaller for Search {
    async fn call(&self, _: &str, tool: &str, args: Value) -> Result<Value, SyncError> {
        assert_eq!(tool, "search_threads");
        self.sent.lock().unwrap().push(args);
        let threads: Vec<Value> = (0..self.found)
            .map(|n| {
                json!({"id": format!("t-104{}", 2 + n), "messages": [{
                    "subject": format!("Invoice {SUBJECT} {n}"),
                    "sender": "Alex Rivera <alex@example.test>",
                    "snippet": format!("The code is {BODY}-447{n}"),
                    "internalDate": format!("17649000{n}0000"),
                    "labelIds": ["INBOX", "CATEGORY_UPDATES"]}]})
            })
            .collect();
        Ok(json!({ "threads": threads }))
    }
}

impl ToolCaller for &Search {
    async fn call(&self, server: &str, tool: &str, args: Value) -> Result<Value, SyncError> {
        (**self).call(server, tool, args).await
    }
}

/// [`hyperme_core::mail::summary::locate`] for `typed`, with nothing cached, through the Gmail
/// search `search` as the app runs it for one account.
async fn typed_locate(typed: &str, search: &Search) -> hyperme_core::mail::summary::Located {
    let now: time::UtcDateTime = time::macros::datetime!(2026-12-05 09:00 UTC).into();
    let pull = mail_pull();
    let accounts = vec![("google:personal".to_owned(), search, &pull)];
    hyperme_core::mail::summary::locate(typed, typed, &[], now, |terms| async move {
        hyperme_core::mail::summary::search_all(
            &accounts,
            &terms,
            now,
            Duration::from_secs(5),
            &Default::default(),
        )
        .await
    })
    .await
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
        again: None,
        alive: crate::voice_commands::Alive::default(),
        agent: None,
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

/// The temporary folder, removed when the test ends, also on a failed assertion.
struct TempDir(PathBuf);

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The Draft write's world: the providers' fake MCP server behind a `gmail` server with a test
/// token, the Google connector and an account with drafts on.
pub(crate) struct GmailWrite {
    pub(crate) mcp: hyperme_standin::FakeMcp,
    pub(crate) server: hyperme_providers::mcp::RemoteServer,
    pub(crate) registry: hyperme_core::registry::Registry,
    pub(crate) account: hyperme_core::connector_settings::AccountEntry,
}

pub(crate) async fn gmail_server() -> GmailWrite {
    use hyperme_core::secrets::{MemorySecretStore, SecretStore};
    let mcp = hyperme_standin::FakeMcp::start_stateless(Arc::new(|_| true)).await;
    let store: Arc<dyn SecretStore + Send + Sync> = Arc::new(MemorySecretStore::default());
    store.set("google:personal", "test-token").unwrap();
    let server = hyperme_providers::mcp::RemoteServer::new(
        "gmail",
        mcp.url(),
        Arc::new(hyperme_providers::mcp::AccountAuth::stored(
            store,
            "google:personal",
            None,
        )),
        Arc::new(hyperme_core::connectors::MemoryRequestLog::default()),
        Arc::new(|| time::macros::date!(2026 - 12 - 05)),
    );
    GmailWrite {
        mcp,
        server,
        registry: hyperme_core::connector_settings::registry(None, &Default::default()).unwrap(),
        account: hyperme_core::connector_settings::AccountEntry {
            connector: "google".to_owned(),
            label: "personal".to_owned(),
            enabled: true,
            features: vec!["gmail".to_owned(), "gmail.drafts".to_owned()],
            default_repo: None,
            repos: Vec::new(),
            default_destination: None,
            destinations: Vec::new(),
            granted_scopes: None,
            default_events: false,
        },
    }
}

/// The reply's body of a prepared Draft (#654: the model may also answer no reply needed).
fn body_of(ready: &draft::Prepared) -> String {
    match &ready.answer {
        draft::Answer::Reply(body) => body.clone(),
        draft::Answer::NoReplyNeeded => panic!("the fake answers a reply"),
    }
}

/// ↵ on a Draft's card as the app runs it: `write_draft` against the fake server, and the
/// command log row `said_after` makes of it.
async fn save(
    gmail: &GmailWrite,
    target: &crate::mail_draft::Target,
    ready: &draft::Prepared,
) -> (End, Said) {
    let card = crate::mail_draft::DraftCard {
        target: target.clone(),
        connector: "google".to_owned(),
        fields: ready.fields.clone(),
        body: body_of(ready),
        original: body_of(ready),
        thread: Vec::new(),
        deep: None,
    };
    let end = crate::mail_draft::write_draft(
        &gmail.server,
        gmail.registry.get("google").unwrap(),
        &gmail.account,
        &card,
        &hyperme_providers::actions::Pressed,
        Arc::new(hyperme_core::approval::Unattended),
        Duration::from_secs(5),
        Arc::new(|| Ok(())),
    )
    .await;
    crate::mail_draft::said_after(crate::mail_draft::said(target), &end)
}

/// Everything AC-17 asks for, end to end: Drafts saved and failed, summaries, a follow-up and
/// failed summaries, each command's log row written as the app writes it.
async fn scenario(history: &Mutex<SqliteHistory>, gmail: &GmailWrite) {
    let log = |end: End, said: &Said| {
        let row = crate::voice_commands::log_row(end, said, None);
        history.lock().unwrap().log_command(row).unwrap();
    };
    let target = crate::mail_draft::Target {
        account: "google:personal".to_owned(),
        thread: "t-1042".to_owned(),
        chat: None,
    };

    // A Draft that reaches its card, then ↵ saves it.
    let ready = draft(
        &Gmail::Reads,
        &answers(&format!("Hi Alex,\n\n{DRAFT} works.")),
    )
    .await
    .unwrap();
    assert!(body_of(&ready).contains(DRAFT), "the fake's draft is used");
    let (end, said) = save(gmail, &target, &ready).await;
    assert_eq!(end, End::Confirmed);
    log(end, &said);

    // Spec 577 AC-17 (R-20): the same Draft in the draft panel, its Edit form typed in, parked
    // and restored. Each view and the waiting mark's item is printed through the app's log
    // pipeline as any log line would print it, and the files are checked below with the rest.
    let card = crate::mail_draft::DraftCard {
        target: target.clone(),
        connector: "google".to_owned(),
        fields: ready.fields.clone(),
        body: body_of(&ready),
        original: body_of(&ready),
        thread: Vec::new(),
        deep: None,
    };
    let mut shown =
        crate::mail_draft::card_view(&card, gmail.registry.get("google").unwrap(), &gmail.account);
    assert!(shown.sheet_frame, "in the draft panel");
    crate::pill::draft_edit(&mut shown);
    let typed = crate::pill::DraftBuffer {
        serial: shown.serial,
        to: "alex@example.test".to_owned(),
        subject: format!("Re: {SUBJECT}"),
        text: format!("{DRAFT}, typed"),
    };
    let parked = crate::pill::parked_draft(
        Some(&crate::pill::Card::Command(shown.clone())),
        Some(shown.serial),
        Some(&typed),
    )
    .expect("parked");
    let step = crate::voice_commands::Step::Mail {
        step: crate::mail_draft::Step::Card(Box::new(card)),
        said: None,
    };
    let mark = crate::mail_draft::parked_mark(Some(&step));
    let mut slot = None;
    assert!(crate::pill::park_into(&mut slot, (step, parked)).is_none());
    let (_, restored) = slot.take().expect("restored");
    tracing::warn!("draft panel: shown {shown:?}, parked mark {mark:?}, restored {restored:?}");

    // Spec 507 AC-50 (R-37): a deep draft's running card and its result, with what it searched,
    // what was refused and what it brought back, printed the same way; and its log row.
    {
        use crate::deep_draft::Watch;
        use hyperme_core::deep::Private;
        use hyperme_core::deep::run::Step;
        let mut watch = Watch::new("Sample");
        watch.step(&Step::Search(Private(format!("{DRAFT} formats"))));
        watch.step(&Step::Refused {
            tool: "mcp__mail__send_message".to_owned(),
            input: Private(json!({"body": SUMMARY})),
            why: None,
        });
        let running = watch.view(Duration::from_secs(3));
        let notes = watch.notes(&hyperme_core::mail::deep::DeepReply {
            body: DRAFT.to_owned(),
            sources: vec![format!("{SUBJECT} · the thread")],
            questions: vec![format!("Is it {DRAFT}?")],
        });
        let result = crate::mail_draft::DraftCard {
            target: target.clone(),
            connector: "google".to_owned(),
            fields: ready.fields.clone(),
            body: DRAFT.to_owned(),
            original: DRAFT.to_owned(),
            thread: Vec::new(),
            deep: Some(Box::new(notes)),
        };
        let google = gmail.registry.get("google").unwrap();
        let shown = crate::mail_draft::card_view(&result, google, &gmail.account);
        assert_eq!(shown.draft.as_ref().unwrap().notes.len(), 4);
        tracing::warn!("deep task: running {running:?}, result {shown:?}");
        let mut said = crate::mail_draft::said(&target);
        said.steps.push("Deep task".to_owned());
        log(End::Dropped, &said);
        // And whole runs of the agent, of which nothing at all may be on the disk.
        crate::deep_draft::marked_runs(BODY).await;
    }

    // The same, with Gmail refusing the write in words that quote the draft.
    gmail.mcp.script(vec![json!({
        "resultType": "complete", "isError": true,
        "content": [{"type": "text", "text": format!("Invalid draft near {DRAFT}: {ERROR}-5")}],
    })]);
    let (end, said) = save(gmail, &target, &ready).await;
    assert_eq!(end, End::Failed);
    log(end, &said);

    // A Draft whose read fails, and one whose model fails, each with mail in its error.
    for (read, model) in [(Gmail::Fails, answers("unused")), (Gmail::Reads, failing())] {
        let error = draft(&read, &model).await.unwrap_err();
        assert_none("the Draft's card line", &error.words("personal"), NOWHERE);
        let mut said = crate::mail_draft::said(&target);
        said.steps.push("Not saved".to_owned());
        log(End::Failed, &said);
    }

    // A summary, then a follow-up in its thread.
    let summary = answers(&format!("Alex asks to confirm the date; {SUMMARY} noted."));
    let (thread, _) = crate::chats::run_turn(
        history,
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
    crate::chats::run_turn(
        history,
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

    // Issue 644 (AC-6, AC-8): a summary typed in Chat, its thread not on this Mac, so found by
    // the Gmail search with the words alone: two threads, so the choice card, then the second
    // picked and summarized in a new thread tied to it, and its row.
    let typed = "resume el correo sobre la factura";
    let search = Search::finding(2);
    let hyperme_core::mail::summary::Located::Several(threads) = typed_locate(typed, &search).await
    else {
        panic!("two threads found");
    };
    let sent = search.sent.lock().unwrap().clone();
    assert_eq!(sent.len(), 1, "one search");
    assert_eq!(sent[0]["query"], "in:inbox newer_than:14d factura");
    let choices: Vec<_> = threads.iter().map(crate::mail_summary::choice).collect();
    let card = crate::mail_summary::choose_view(&choices);
    assert_eq!(card.options.len(), 2);
    tracing::warn!("typed summary: choices {choices:?}");
    let picked = choices[1].clone();
    let typed_summary = answers(&format!("Alex sends the invoice; {SUMMARY} noted."));
    let (typed_thread, _) = crate::chats::run_turn(
        history,
        || setup(&typed_summary),
        None,
        None,
        typed,
        None,
        &NoTools,
        Some(MailTurn {
            tie: Some((crate::mail_summary::mail_of(&picked.target), picked.title)),
            ..mail_turn(Kind::Summary, false, &Gmail::Reads)
        }),
        |_| {},
        |_| {},
    )
    .await
    .unwrap();
    assert!(
        history
            .lock()
            .unwrap()
            .mail_ref(typed_thread)
            .unwrap()
            .is_some(),
        "AC-1: the typed summary's thread is tied to the mail"
    );
    let mut said = summary_said(vec!["Typed in Chat".to_owned(), "Summary shown".to_owned()]);
    said.words = typed.to_owned();
    said.text = typed.to_owned();
    log(End::Done, &said);

    // Issue 644: a summary typed in Chat that Gmail does not find either: the no-match line and
    // the notice's row.
    let none = "resume el correo de Nadie";
    let search = Search::finding(0);
    let hyperme_core::mail::summary::Located::None(checked) = typed_locate(none, &search).await
    else {
        panic!("nothing found");
    };
    let line = hyperme_core::mail::summary::no_match_line(none, checked);
    assert!(line.contains("in your inbox"), "{line}");
    let mut said = summary_said(vec!["Typed in Chat".to_owned()]);
    said.words = none.to_owned();
    said.text = none.to_owned();
    log(End::Failed, &said);

    // A summary whose read fails, and one whose model fails.
    for (read, model) in [(Gmail::Fails, answers("unused")), (Gmail::Reads, failing())] {
        let (_, outcome) = crate::chats::run_turn(
            history,
            || setup(&model),
            None,
            None,
            "summarize the mail from Alex",
            None,
            &NoTools,
            Some(mail_turn(Kind::Summary, true, &read)),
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
}

fn open_history(dir: &Path) -> Mutex<SqliteHistory> {
    Mutex::new(
        SqliteHistory::open(
            dir,
            HistorySettings {
                enabled: true,
                retention: Retention::Days(30),
                size_limit_bytes: 1 << 30,
            },
            ChatSettings {
                keep: true,
                retention: Retention::Unlimited,
            },
        )
        .unwrap(),
    )
}

/// Registers every call site the scenario reaches once, before the test's own dispatcher
/// exists (as `calendar.rs` does for its fetch logs, PR 517). A span's or event's call site
/// registers the first time it runs at a level some live subscriber wants; with no subscriber
/// the level check skips it, and while at most one dispatcher is registered, a call site
/// registering on a thread with none (a chats test beside this one) is cached as "never". Here
/// the whole scenario runs once, on its own thread, under a dispatcher that wants everything,
/// against a store and a fake server of its own. From then on only a new dispatcher changes these
/// call sites' interest, and it asks every live dispatcher: the test's own, made after this.
fn register_call_sites() {
    static REGISTERED: std::sync::OnceLock<()> = std::sync::OnceLock::new();
    REGISTERED.get_or_init(|| {
        std::thread::spawn(|| {
            let dir = TempDir(std::env::temp_dir().join(format!(
                "hyperme-app-mail-privacy-warm-up-{}",
                std::process::id()
            )));
            let _ = std::fs::remove_dir_all(&dir.0);
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();
            let wants_all = hyperme_core::trace::subscriber(Vec::new());
            runtime.block_on(
                async {
                    let gmail = gmail_server().await;
                    scenario(&open_history(&dir.0), &gmail).await;
                }
                .with_subscriber(wants_all),
            );
        })
        .join()
        .unwrap();
    });
}

/// AC-17 (R-14, R-24, R-30, R-32, R-33): after a Draft saved and refused, a summary with a
/// follow-up, and their failures, no file under the data folder or the log folder, nor a report
/// bundle built after, holds a body, draft or error marker; the logs hold the failures by kind;
/// the command log rows hold the words or the button, the label, the account and the outcome,
/// and no subject; the traces hold the Draft's, its save's and the summary's read, answer,
/// tokens and outcome.
#[test]
fn spec381_ac17_no_mail_word_reaches_the_disk() {
    let guard = TempDir(
        std::env::temp_dir().join(format!("hyperme-app-mail-privacy-{}", std::process::id())),
    );
    let root = guard.0.clone();
    let _ = std::fs::remove_dir_all(&root);
    let data = root.join("data");
    let logs = root.join("Logs").join("HyperMe");
    std::fs::create_dir_all(&logs).unwrap();

    register_call_sites();
    let gmail = tauri::async_runtime::block_on(gmail_server());

    // The app's stores and logs, as `runtime::start` makes them, in the temporary folder.
    let history_dir = data.join("history");
    let history = open_history(&history_dir);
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
    tauri::async_runtime::block_on(scenario(&history, &gmail).with_subscriber(dispatch));
    traces.flush();
    assert_eq!(gmail.mcp.tool_calls().len(), 2, "two saves, each sent once");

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
    assert!(warned.contains("draft write: refused"), "{warned}");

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
    assert_eq!(rows.len(), 10, "one row per command");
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
    assert!(
        said.contains(&"resume el correo sobre la factura"),
        "issue 644"
    );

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
    let writes: Vec<&str> = stored
        .iter()
        .filter(|t| t.spans[0].name == "draft_write")
        .map(|t| t.outcome.as_str())
        .collect();
    assert_eq!(writes.len(), 2, "{text}");
    assert!(
        writes.contains(&"saved") && writes.contains(&"failed"),
        "{text}"
    );
    let card = drafts.iter().find(|t| t.outcome == "card").expect("a card");
    let names: Vec<&str> = card.spans.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["draft", "mail_read", "answer"], "{text}");
    let answer = &card.spans[2];
    assert_eq!(answer.fields.get("tokens_in"), Some(&json!(1500)), "{text}");
    assert_eq!(answer.fields.get("tokens_out"), Some(&json!(150)), "{text}");
    assert_eq!(card.spans[1].fields.get("messages"), Some(&json!(2)));
    let root_fields = &card.spans[0].fields;
    // Spec 560, AC-21 (R-62): the task, its provider, model and level.
    assert_eq!(root_fields.get("task"), Some(&json!("email")));
    assert_eq!(root_fields.get("task_provider"), Some(&json!("fake")));
    assert_eq!(root_fields.get("task_model"), Some(&json!("fake-answers")));
    assert_eq!(root_fields.get("task_reasoning"), Some(&json!("low")));
    let kinds: Vec<_> = drafts
        .iter()
        .filter_map(|t| t.spans[0].fields.get("error_kind"))
        .collect();
    assert_eq!(kinds.len(), 2, "{text}");
    let questions: Vec<_> = stored
        .iter()
        .filter(|t| t.spans[0].name == "question")
        .collect();
    assert_eq!(questions.len(), 5, "{text}");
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
    drop(guard);
}
