//! Spec 381 slice 4 (#444), the write: a reply draft is saved only after ↵ on its card,
//! exactly once, through `actions::gate`; the card shows even when `create_draft` is set to
//! Read; Esc and a refusal create nothing; a timeout after ↵ says to check Gmail and pauses
//! while Gmail's approval card is open. Tests cite AC-6, AC-8, AC-13 and AC-17a. Against the
//! fake MCP server, which counts the calls. No test reaches Google or needs a token.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use hyperme_core::actions::Preview;
use hyperme_core::approval::{Approval, ApprovalAsk, ApprovalFuture, Approver, Unattended};
use hyperme_core::config::Connectors;
use hyperme_core::connector_settings::{self as cs, AccountEntry};
use hyperme_core::connectors::MemoryRequestLog;
use hyperme_core::mail::draft::{self, ReplyFields};
use hyperme_core::registry::{Registry, ToolLists};
use hyperme_core::secrets::{MemorySecretStore, SecretStore};
use hyperme_providers::actions::{
    ActionError, Confirmer, DRAFT_MAY_HAVE_SAVED, Decision, DraftEnd, StillAllowed, run_draft,
};
use hyperme_providers::mcp::{AccountAuth, RemoteServer};
use hyperme_standin::{FakeMcp, WRITE_TOOL};
use serde_json::{Value, json};

struct Card {
    decision: Decision,
    shown: Mutex<Vec<Preview>>,
}

impl Confirmer for Card {
    async fn confirm(&self, preview: &Preview) -> Decision {
        self.shown.lock().unwrap().push(preview.clone());
        self.decision
    }
}

fn card(decision: Decision) -> Card {
    Card {
        decision,
        shown: Mutex::new(Vec::new()),
    }
}

fn account() -> AccountEntry {
    AccountEntry {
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
    }
}

fn registry(create_draft: Option<&str>) -> Registry {
    let mut lists = ToolLists::default();
    match create_draft {
        Some("read") => lists.read.push(WRITE_TOOL.to_owned()),
        Some("off") => lists.off.push(WRITE_TOOL.to_owned()),
        _ => {}
    }
    let connectors = Connectors {
        tools: [("google".to_owned(), lists)].into(),
        ..Connectors::default()
    };
    cs::registry(None, &connectors).unwrap()
}

async fn world() -> (FakeMcp, RemoteServer) {
    let mcp = FakeMcp::start_stateless(Arc::new(|_| true)).await;
    let store: Arc<dyn SecretStore + Send + Sync> = Arc::new(MemorySecretStore::default());
    store.set("google:personal", "fake-token").unwrap();
    let server = RemoteServer::new(
        "gmail",
        mcp.url(),
        Arc::new(AccountAuth::stored(store, "google:personal", None)),
        Arc::new(MemoryRequestLog::default()),
        Arc::new(|| time::Date::from_calendar_date(2026, time::Month::December, 4).unwrap()),
    );
    (mcp, server)
}

fn args(to: &[&str]) -> Value {
    draft::arguments(
        &ReplyFields {
            to: to.iter().map(|s| (*s).to_owned()).collect(),
            subject: "Re: Invoice 1042".to_owned(),
            reply_to_message_id: Some("m-2".to_owned()),
            reply_to_differs: None,
        },
        "Hi Alex,\n\nWe will pay on [date].",
    )
}

async fn run(
    server: &RemoteServer,
    registry: &Registry,
    to: &[&str],
    card: &Card,
    approver: Arc<dyn Approver>,
    limit: Duration,
) -> Result<DraftEnd, ActionError> {
    run_checked(
        server,
        registry,
        to,
        card,
        approver,
        limit,
        Arc::new(|| Ok(())),
    )
    .await
}

async fn run_checked(
    server: &RemoteServer,
    registry: &Registry,
    to: &[&str],
    card: &Card,
    approver: Arc<dyn Approver>,
    limit: Duration,
    still: StillAllowed,
) -> Result<DraftEnd, ActionError> {
    run_draft(
        server,
        registry.get("google").unwrap(),
        &account(),
        args(to),
        card,
        approver,
        limit,
        still,
    )
    .await
}

/// AC-6 (R-18, R-20): Esc creates nothing; the card shows the account, To, subject and text.
#[tokio::test]
async fn ac6_esc_creates_nothing() {
    let (mcp, server) = world().await;
    let card = card(Decision::Esc);
    let end = run(
        &server,
        &registry(None),
        &["alex@example.test"],
        &card,
        Arc::new(Unattended),
        Duration::from_secs(5),
    )
    .await
    .unwrap();
    assert_eq!(end, DraftEnd::Dropped);
    assert!(mcp.tool_calls().is_empty());
    let shown = card.shown.lock().unwrap()[0].clone();
    assert_eq!(shown.title, "New draft in Google · personal");
    assert_eq!(shown.enter, "Save draft");
    let lines: Vec<(&str, &str)> = shown
        .lines
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    assert_eq!(
        lines,
        [
            ("To", "alex@example.test"),
            ("Subject", "Re: Invoice 1042"),
            ("Text", "Hi Alex,\n\nWe will pay on [date]."),
        ]
    );
}

/// AC-6, AC-13 (R-17, R-20): ↵ sends exactly one create_draft, linked to the last message with
/// Gmail's signature; the done card gets Gmail's link; nothing is deleted.
#[tokio::test]
async fn ac6_enter_saves_exactly_one_draft() {
    let (mcp, server) = world().await;
    mcp.answer_tool(
        WRITE_TOOL,
        &json!({"id": "d-1", "threadId": "t9", "viewUrl": "https://mail.google.com/mail/#drafts/d-1"})
            .to_string(),
    );
    let card = card(Decision::Enter);
    let end = run(
        &server,
        &registry(None),
        &["alex@example.test"],
        &card,
        Arc::new(Unattended),
        Duration::from_secs(5),
    )
    .await
    .unwrap();
    assert_eq!(
        end,
        DraftEnd::Saved {
            link: Some("https://mail.google.com/mail/#drafts/d-1".to_owned())
        }
    );
    let calls = mcp.tool_calls();
    assert_eq!(calls.len(), 1, "{calls:?}");
    assert_eq!(calls[0]["name"], "create_draft");
    let sent = &calls[0]["arguments"];
    // What Gmail gets is what the preview holds (spec 922, R-32).
    assert_eq!(sent, card.shown.lock().unwrap()[0].arguments());
    assert_eq!(sent["replyToMessageId"], "m-2");
    assert_eq!(sent["includeSignature"], true);
    assert_eq!(sent["to"], json!(["alex@example.test"]));
    assert!(sent.get("cc").is_none());
    assert!(!mcp.calls().iter().any(|c| c.starts_with("delete")));
}

/// A link outside Gmail's web app is never offered.
#[tokio::test]
async fn a_link_outside_gmail_is_dropped() {
    let (mcp, server) = world().await;
    mcp.answer_tool(
        WRITE_TOOL,
        &json!({"viewUrl": "https://evil.example/x"}).to_string(),
    );
    let end = run(
        &server,
        &registry(None),
        &["alex@example.test"],
        &card(Decision::Enter),
        Arc::new(Unattended),
        Duration::from_secs(5),
    )
    .await
    .unwrap();
    assert_eq!(end, DraftEnd::Saved { link: None });
}

/// AC-8, AC-17a (R-20, R-20a): with create_draft set to Read the card still shows and Esc
/// creates nothing; set to Off it is refused before the card and nothing is created.
#[tokio::test]
async fn ac8_read_still_shows_the_card_and_off_refuses() {
    let (mcp, server) = world().await;
    let shown = card(Decision::Esc);
    let end = run(
        &server,
        &registry(Some("read")),
        &["alex@example.test"],
        &shown,
        Arc::new(Unattended),
        Duration::from_secs(5),
    )
    .await
    .unwrap();
    assert_eq!(end, DraftEnd::Dropped);
    assert_eq!(shown.shown.lock().unwrap().len(), 1);
    let never = card(Decision::Enter);
    let error = run(
        &server,
        &registry(Some("off")),
        &["alex@example.test"],
        &never,
        Arc::new(Unattended),
        Duration::from_secs(5),
    )
    .await
    .unwrap_err();
    assert!(matches!(error, ActionError::Refused(_)), "{error:?}");
    assert!(never.shown.lock().unwrap().is_empty());
    assert!(mcp.tool_calls().is_empty());
}

/// AC-9 (R-17): an empty To is refused even past the card.
#[tokio::test]
async fn ac9_an_empty_to_saves_nothing() {
    let (mcp, server) = world().await;
    let error = run(
        &server,
        &registry(None),
        &[],
        &card(Decision::Enter),
        Arc::new(Unattended),
        Duration::from_secs(5),
    )
    .await
    .unwrap_err();
    assert!(error.to_string().contains("To is empty"), "{error}");
    assert!(mcp.tool_calls().is_empty());
}

/// AC-6, R-30: a write Gmail refuses is reported in the app's words, not the server's, and is
/// not sent again.
#[tokio::test]
async fn a_refused_write_is_not_retried_and_holds_no_server_words() {
    let (mcp, server) = world().await;
    mcp.script(vec![json!({
        "resultType": "complete", "isError": true,
        "content": [{"type": "text", "text": "bad draft quillfeather-7731"}],
    })]);
    let error = run(
        &server,
        &registry(None),
        &["alex@example.test"],
        &card(Decision::Enter),
        Arc::new(Unattended),
        Duration::from_secs(5),
    )
    .await
    .unwrap_err();
    assert!(!error.to_string().contains("quillfeather"), "{error}");
    assert_eq!(mcp.tool_calls().len(), 1);
}

/// Google's approval form for the draft write.
fn asking() -> Value {
    json!({
        "resultType": "input_required",
        "inputRequests": {"approval_choice": {
            "method": "elicitation/create",
            "params": {
                "mode": "form",
                "message": "HyperMe wants to create a draft.",
                "requestedSchema": {
                    "type": "object",
                    "required": ["approval_choice"],
                    "properties": {"approval_choice": {
                        "type": "string",
                        "title": "Allow HyperMe to use create_draft?",
                        "enum": ["ALLOW_ONCE", "DENY_ONCE"],
                        "enumNames": ["Allow once", "Don't allow"],
                    }},
                },
            }
        }},
        "requestState": "state-1",
    })
}

fn saved() -> Value {
    json!({"resultType": "complete", "content": [{"type": "text", "text": "{\"id\": \"d-1\"}"}]})
}

/// An approver that keeps Gmail's card open for `open`, then allows once.
struct Slow(Duration);

impl Approver for Slow {
    fn answer(&self, _ask: ApprovalAsk) -> ApprovalFuture<'_> {
        Box::pin(async move {
            tokio::time::sleep(self.0).await;
            Approval::Choice("ALLOW_ONCE".to_owned())
        })
    }
}

/// AC-17a (R-20): the time limit after ↵ pauses while Gmail's approval card is open: a card
/// open longer than the limit still ends in one saved draft.
#[tokio::test]
async fn ac17a_the_write_limit_pauses_while_gmail_asks() {
    let (mcp, server) = world().await;
    mcp.script(vec![asking(), saved()]);
    let end = run(
        &server,
        &registry(None),
        &["alex@example.test"],
        &card(Decision::Enter),
        Arc::new(Slow(Duration::from_millis(1500))),
        Duration::from_millis(600),
    )
    .await
    .unwrap();
    assert_eq!(end, DraftEnd::Saved { link: None });
    // The first call, and the one answer sent back with the approval: one draft.
    assert_eq!(mcp.tool_calls().len(), 2);
}

/// A server that never answers.
async fn hung() -> RemoteServer {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/mcp", listener.local_addr().unwrap());
    tokio::spawn(async move {
        let mut held = Vec::new();
        while let Ok((socket, _)) = listener.accept().await {
            held.push(socket);
        }
    });
    let store: Arc<dyn SecretStore + Send + Sync> = Arc::new(MemorySecretStore::default());
    store.set("google:personal", "fake-token").unwrap();
    RemoteServer::new(
        "gmail",
        &url,
        Arc::new(AccountAuth::stored(store, "google:personal", None)),
        Arc::new(MemoryRequestLog::default()),
        Arc::new(|| time::Date::from_calendar_date(2026, time::Month::December, 4).unwrap()),
    )
}

/// AC-6, AC-17a (R-20): a write with no answer in time says "May have been saved: check
/// Drafts in Gmail", and is not sent again.
#[tokio::test]
async fn ac17a_a_timeout_after_enter_says_to_check_gmail() {
    let server = hung().await;
    let error = run(
        &server,
        &registry(None),
        &["alex@example.test"],
        &card(Decision::Enter),
        Arc::new(Unattended),
        Duration::from_millis(300),
    )
    .await
    .unwrap_err();
    assert!(matches!(error, ActionError::TimedOut(_)), "{error:?}");
    assert_eq!(error.to_string(), DRAFT_MAY_HAVE_SAVED);
}

/// Drafts off for the account, as the app's settings answer it.
fn drafts_off(off: &Arc<std::sync::atomic::AtomicBool>) -> StillAllowed {
    let off = off.clone();
    Arc::new(move || {
        if off.load(std::sync::atomic::Ordering::SeqCst) {
            Err("Drafts are off for personal: nothing was saved".to_owned())
        } else {
            Ok(())
        }
    })
}

/// Issue 639 (verifier of PR 822): drafts switched off after ↵ and before the write goes: no
/// call reaches Gmail's server, and the card says why.
#[tokio::test]
async fn issue639_drafts_off_before_the_write_sends_nothing() {
    let (mcp, server) = world().await;
    let off = Arc::new(std::sync::atomic::AtomicBool::new(true));
    let error = run_checked(
        &server,
        &registry(None),
        &["alex@example.test"],
        &card(Decision::Enter),
        Arc::new(Unattended),
        Duration::from_secs(5),
        drafts_off(&off),
    )
    .await
    .unwrap_err();
    assert!(matches!(error, ActionError::Refused(_)), "{error:?}");
    assert_eq!(
        error.to_string(),
        "Drafts are off for personal: nothing was saved"
    );
    assert!(mcp.tool_calls().is_empty(), "no call reached the server");
}

/// The user switches drafts off while Gmail's approval card is open, then allows once.
struct SwitchesOffThenAllows(Arc<std::sync::atomic::AtomicBool>);

impl Approver for SwitchesOffThenAllows {
    fn answer(&self, _ask: ApprovalAsk) -> ApprovalFuture<'_> {
        Box::pin(async move {
            self.0.store(true, std::sync::atomic::Ordering::SeqCst);
            Approval::Choice("ALLOW_ONCE".to_owned())
        })
    }
}

/// Issue 639 (verifier of PR 822): Save pressed, Gmail's approval pending, drafts switched off
/// in Settings, approval given: the approval is never sent, so Gmail creates no draft (only the
/// first call, which asked, reached it), and the card says why.
#[tokio::test]
async fn issue639_drafts_off_while_gmail_asks_sends_no_approval() {
    let (mcp, server) = world().await;
    mcp.script(vec![asking(), saved()]);
    let off = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let error = run_checked(
        &server,
        &registry(None),
        &["alex@example.test"],
        &card(Decision::Enter),
        Arc::new(SwitchesOffThenAllows(off.clone())),
        Duration::from_secs(5),
        drafts_off(&off),
    )
    .await
    .unwrap_err();
    assert!(matches!(error, ActionError::Refused(_)), "{error:?}");
    assert_eq!(
        error.to_string(),
        "Drafts are off for personal: nothing was saved"
    );
    let calls = mcp.tool_calls();
    assert_eq!(
        calls.len(),
        1,
        "the call that asked, and no approval after it: {calls:?}"
    );
}
