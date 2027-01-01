//! Spec 27 slice 7 (#282), AC-8: a ticket is created only after ↵ on its card, exactly once;
//! Esc creates nothing, and a failed write is not retried. Against the fake MCP server, which
//! counts the calls. No test reaches GitHub or needs a token.

use std::path::Path;
use std::sync::{Arc, Mutex};

use hyperme_core::actions::Preview;
use hyperme_core::commands::ticket::{self, TicketPlan};
use hyperme_core::config::Config;
use hyperme_core::connector_settings as cs;
use hyperme_core::connectors::MemoryRequestLog;
use hyperme_core::secrets::{MemorySecretStore, SecretStore};
use hyperme_providers::actions::{
    ActionError, Confirmer, Decision, TicketEnd, run_ticket, run_ticket_within,
};
use hyperme_providers::mcp::{AccountAuth, RemoteServer};
use hyperme_standin::FakeMcp;
use serde_json::json;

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

fn plan() -> TicketPlan {
    let text = format!(
        "{}\n[[connectors.accounts]]\nconnector = \"github\"\nlabel = \"work\"\ndefault_repo = \"AndresHG/HyperMe\"\n",
        include_str!("../../hyperme-core/src/config/default-config.toml")
    );
    let connectors = Config::parse(&text, Path::new("config.toml"))
        .unwrap()
        .connectors;
    let registry = cs::registry(None, &connectors).unwrap();
    ticket::plan(&json!({"title": "Crash on wake"}), &registry, &connectors).unwrap()
}

fn server(mcp: &FakeMcp) -> RemoteServer {
    let store: Arc<dyn SecretStore + Send + Sync> = Arc::new(MemorySecretStore::default());
    store.set("github:work", "fake-gh-token").unwrap();
    RemoteServer::new(
        "issues",
        mcp.url(),
        Arc::new(AccountAuth::stored(store, "github:work", None)),
        Arc::new(MemoryRequestLog::default()),
        Arc::new(|| time::Date::from_calendar_date(2026, time::Month::November, 29).unwrap()),
    )
}

/// AC-8, R-19: Esc on the card creates nothing.
#[tokio::test]
async fn esc_creates_nothing() {
    let mcp = FakeMcp::start(Arc::new(|_| true)).await;
    let card = card(Decision::Esc);
    let end = run_ticket(
        &server(&mcp),
        &plan(),
        &card,
        std::sync::Arc::new(|| Ok(())),
    )
    .await
    .unwrap();
    assert_eq!(end, TicketEnd::Dropped);
    assert_eq!(
        card.shown.lock().unwrap()[0].title,
        "New issue in GitHub · work"
    );
    assert!(mcp.tool_calls().is_empty());
}

/// AC-8: ↵ sends exactly one write with the plan's arguments, those of the preview on the card
/// (spec 922, R-32), and the done card gets the link.
#[tokio::test]
async fn enter_creates_exactly_one() {
    let mcp = FakeMcp::start(Arc::new(|_| true)).await;
    let card = card(Decision::Enter);
    let end = run_ticket(
        &server(&mcp),
        &plan(),
        &card,
        std::sync::Arc::new(|| Ok(())),
    )
    .await
    .unwrap();
    let calls = mcp.tool_calls();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0]["name"], "issue_write");
    assert_eq!(calls[0]["arguments"]["method"], "create");
    assert_eq!(calls[0]["arguments"]["repo"], "HyperMe");
    let shown = card.shown.lock().unwrap();
    assert_eq!(&calls[0]["arguments"], shown[0].arguments());
    // The fake answers a tool it does not know with plain text, so there is no link to read;
    // reading one is `created` in hyperme-core's commands_ticket tests.
    assert_eq!(end, TicketEnd::Made);
}

/// AC-8, R-16: a write that fails after ↵ is reported, never sent again.
#[tokio::test]
async fn a_failed_write_is_not_retried() {
    let mcp = FakeMcp::start(Arc::new(|_| true)).await;
    mcp.fail_next(1);
    let error = run_ticket(
        &server(&mcp),
        &plan(),
        &card(Decision::Enter),
        std::sync::Arc::new(|| Ok(())),
    )
    .await
    .unwrap_err();
    assert!(matches!(error, ActionError::Connector(_)), "{error:?}");
    assert!(
        mcp.tool_calls().is_empty(),
        "the failed write was sent again"
    );
}

/// Coordinator's review of PR 345: a server that never answers ends the write with a clear
/// message after the limit, and nothing is sent again.
#[tokio::test]
async fn a_hung_write_ends_after_the_limit() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/mcp", listener.local_addr().unwrap());
    let accepted = Arc::new(Mutex::new(0usize));
    let count = accepted.clone();
    tokio::spawn(async move {
        let mut held = Vec::new();
        while let Ok((stream, _)) = listener.accept().await {
            *count.lock().unwrap() += 1;
            held.push(stream); // Never answers.
        }
    });
    let store: Arc<dyn SecretStore + Send + Sync> = Arc::new(MemorySecretStore::default());
    store.set("github:work", "fake-gh-token").unwrap();
    let server = RemoteServer::new(
        "issues",
        &url,
        Arc::new(AccountAuth::stored(store, "github:work", None)),
        Arc::new(MemoryRequestLog::default()),
        Arc::new(|| time::Date::from_calendar_date(2026, time::Month::November, 29).unwrap()),
    );
    let error = run_ticket_within(
        &server,
        &plan(),
        &card(Decision::Enter),
        std::time::Duration::from_millis(300),
        std::sync::Arc::new(|| Ok(())),
    )
    .await
    .unwrap_err();
    assert!(matches!(error, ActionError::TimedOut(_)), "{error:?}");
    assert!(error.to_string().contains("check"), "{error}");
    assert_eq!(*accepted.lock().unwrap(), 1, "the write was sent again");
}

/// Issue 639 (verifier of PR 822): the settings are asked again right before the one write;
/// a ticket whose account or tool was switched off after ↵ sends nothing and says why.
#[tokio::test]
async fn issue639_a_switch_off_after_enter_sends_nothing() {
    let mcp = FakeMcp::start(Arc::new(|_| true)).await;
    let error = run_ticket(
        &server(&mcp),
        &plan(),
        &card(Decision::Enter),
        Arc::new(|| Err("GitHub · work is switched off".to_owned())),
    )
    .await
    .unwrap_err();
    assert!(matches!(error, ActionError::Refused(_)), "{error:?}");
    assert_eq!(error.to_string(), "GitHub · work is switched off");
    assert!(mcp.tool_calls().is_empty());
}
