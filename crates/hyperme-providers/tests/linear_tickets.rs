//! Spec 382 slice 5, end to end against the fakes: a Linear ticket planned from the preset and
//! the account, run through its card against the fake MCP server, signed in at the fake OAuth
//! server. AC-9 (Esc makes no call; ↵ makes one `save_issue` with `team`, `title` and
//! `description`, no `id` or `assignee`; no second call after a `5xx` or a timeout; a `401`
//! refreshes once and sends once more) and AC-11 (the identifier and link from a recorded
//! answer). The account signs in by discovery and gets its client from the Linear preset
//! (`setup::account_auth`), as in the app. No test reaches Linear or needs a token. Names are
//! invented.

mod fake_mcp;
mod fake_oauth;

use std::path::Path;
use std::sync::{Arc, Mutex};

use fake_mcp::FakeMcp;
use fake_oauth::FakeOAuth;
use hyperme_core::actions::Preview;
use hyperme_core::commands::ticket::{self, Created, TicketPlan};
use hyperme_core::config::Config;
use hyperme_core::connector_settings as cs;
use hyperme_core::connectors::MemoryRequestLog;
use hyperme_core::registry::{Auth, Registry};
use hyperme_core::secrets::{MemorySecretStore, SecretStore};
use hyperme_providers::actions::{
    ActionError, Confirmer, Decision, TicketEnd, run_ticket, run_ticket_within,
};
use hyperme_providers::mcp::{AccountAuth, RemoteServer};
use hyperme_providers::oauth::discovery::{self, DiscoveredServer};
use hyperme_providers::oauth::{Browser, DEFAULT_LISTEN_TIMEOUT};
use hyperme_providers::setup;
use serde_json::json;

const ACCOUNT: &str = "linear:test";

/// The answer `save_issue` is expected to give, shaped as `get_issue`'s (slice 1). Not checked
/// live: slice 7 records the real one and fixes this.
const SAVED: &str = r#"{"id":"MOB-42","uuid":"0b5e-uuid","title":"Crash on upload","url":"https://linear.app/example/issue/MOB-42/crash-on-upload"}"#;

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

/// "Create a ticket for this in Linear", planned as the app plans it, with GitHub beside it.
fn plan() -> TicketPlan {
    let text = include_str!("../../hyperme-core/src/config/default-config.toml");
    let text = format!(
        "{text}\n[[connectors.accounts]]\nconnector = \"github\"\nlabel = \"work\"\n\
         default_repo = \"octo-org/rocket\"\n\n[[connectors.accounts]]\nconnector = \"linear\"\n\
         label = \"test\"\nfeatures = [\"linear\", \"linear.write\"]\ndefault_destination = \"MOB\"\n\
         destinations = [{{ id = \"MOB\", name = \"Mobile\" }}]\n"
    );
    let config = Config::parse(&text, Path::new("config.toml")).unwrap();
    let registry = cs::registry(None, &config.connectors).unwrap();
    ticket::plan_with(
        &json!({"title": "Crash on upload", "body": "The sheet closes and the app quits.", "tracker": "Linear"}),
        &registry,
        &config.connectors,
        Some("github:work"), None,
    )
    .unwrap()
}

#[derive(Debug)]
struct AllowingBrowser;

impl Browser for AllowingBrowser {
    fn open(&self, url: &str) -> Result<(), String> {
        let url = url.to_owned();
        tokio::spawn(async move {
            let _ = reqwest::get(url).await;
        });
        Ok(())
    }
}

/// Both fakes and a signed-in Linear account. The MCP server accepts the access tokens the
/// OAuth server issued, except those the test refuses.
struct World {
    oauth: FakeOAuth,
    mcp: FakeMcp,
    refused: Arc<Mutex<Vec<String>>>,
    server: RemoteServer,
}

impl World {
    /// Signs in as the app does: discovery and registration at the fake OAuth server (slice 2),
    /// then the account's client built from the Linear preset by `setup::account_auth`, with
    /// the preset's pinned issuer swapped for the fake's.
    async fn new() -> Self {
        let oauth = FakeOAuth::start().await;
        oauth.require_registered_clients();
        let refused = Arc::new(Mutex::new(Vec::<String>::new()));
        let accept = {
            let (oauth, refused) = (oauth.clone(), refused.clone());
            Arc::new(move |token: &str| {
                oauth.issued_access_tokens().iter().any(|t| t == token)
                    && !refused.lock().unwrap().iter().any(|r| r == token)
            })
        };
        let mcp = FakeMcp::start(accept).await;
        mcp.answer_tool("save_issue", SAVED);
        let store: Arc<dyn SecretStore + Send + Sync> = Arc::new(MemorySecretStore::default());
        let done = discovery::sign_in(
            &DiscoveredServer {
                url: oauth.mcp_url(),
                issuer: oauth.issuer(),
            },
            &AllowingBrowser,
            &*store,
            ACCOUNT,
            &["read", "write"],
            DEFAULT_LISTEN_TIMEOUT,
        )
        .await
        .unwrap();
        let mut linear = Registry::load(None, &[])
            .unwrap()
            .get("linear")
            .cloned()
            .unwrap();
        linear.auth = Auth::Discovered {
            issuer: oauth.issuer(),
        };
        let auth = setup::account_auth(&linear, store, ACCOUNT)
            .unwrap()
            .with_token(done.signed.access);
        let server = RemoteServer::new(
            "linear",
            mcp.url(),
            Arc::new(auth),
            Arc::new(MemoryRequestLog::default()),
            Arc::new(|| time::Date::from_calendar_date(2026, time::Month::December, 3).unwrap()),
        );
        World {
            oauth,
            mcp,
            refused,
            server,
        }
    }

    fn saves(&self) -> usize {
        self.mcp
            .tool_calls()
            .iter()
            .filter(|c| c["name"] == "save_issue")
            .count()
    }
}

/// AC-9: Esc on the card makes no call; the card showed "Linear · Mobile", the title and the
/// text.
#[tokio::test]
async fn esc_makes_no_linear_issue() {
    let world = World::new().await;
    let card = card(Decision::Esc);
    let end = run_ticket(
        &world.server,
        &plan(),
        &card,
        std::sync::Arc::new(|| Ok(())),
    )
    .await
    .unwrap();
    assert_eq!(end, TicketEnd::Dropped);
    let shown = card.shown.lock().unwrap()[0].clone();
    assert_eq!(
        shown.lines,
        [
            ("Team".to_owned(), "Linear · Mobile".to_owned()),
            ("Title".to_owned(), "Crash on upload".to_owned()),
            (
                "Text".to_owned(),
                "The sheet closes and the app quits.".to_owned()
            ),
        ]
    );
    assert_eq!(world.saves(), 0);
}

/// AC-9, AC-11: ↵ makes exactly one `save_issue` with `team`, `title` and `description`, no
/// `id` and no `assignee`; the done card gets `MOB-42` and its link.
#[tokio::test]
async fn enter_makes_one_linear_issue() {
    let world = World::new().await;
    let plan = plan();
    let end = run_ticket(
        &world.server,
        &plan,
        &card(Decision::Enter),
        std::sync::Arc::new(|| Ok(())),
    )
    .await
    .unwrap();
    let calls = world.mcp.tool_calls();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0]["name"], "save_issue");
    assert_eq!(
        calls[0]["arguments"],
        json!({"team": "MOB", "title": "Crash on upload", "description": "The sheet closes and the app quits."})
    );
    let created = Created {
        number: None,
        identifier: Some("MOB-42".to_owned()),
        url: "https://linear.app/example/issue/MOB-42/crash-on-upload".to_owned(),
    };
    assert_eq!(end, TicketEnd::Created(created.clone()));
    assert_eq!(
        ticket::done(&plan, Some(&created)).0,
        "MOB-42 created".to_owned()
    );
}

/// AC-9, R-19: a `5xx` after ↵ is reported and never sent again.
#[tokio::test]
async fn a_failed_linear_write_is_not_retried() {
    let world = World::new().await;
    world.mcp.fail_next(1);
    let error = run_ticket(
        &world.server,
        &plan(),
        &card(Decision::Enter),
        std::sync::Arc::new(|| Ok(())),
    )
    .await
    .unwrap_err();
    assert!(matches!(error, ActionError::Connector(_)), "{error:?}");
    assert_eq!(world.saves(), 0, "the failed write was sent again");
}

/// AC-9, R-19: a `401` after ↵ refreshes the token once and sends the same call once more: the
/// server refused the first before acting on it.
#[tokio::test]
async fn a_401_after_enter_refreshes_and_sends_once_more() {
    let world = World::new().await;
    // Open the session first, so the refused request is the write itself.
    world.server.list_tools().await.unwrap();
    world
        .refused
        .lock()
        .unwrap()
        .extend(world.oauth.issued_access_tokens());
    let before = world.mcp.unauthorized();
    let refreshes = world.oauth.refresh_calls();
    run_ticket(
        &world.server,
        &plan(),
        &card(Decision::Enter),
        std::sync::Arc::new(|| Ok(())),
    )
    .await
    .unwrap();
    assert_eq!(world.oauth.refresh_calls(), refreshes + 1);
    assert_eq!(world.mcp.unauthorized(), before + 1);
    assert_eq!(
        world.saves(),
        1,
        "exactly one save_issue reached the server"
    );
}

/// AC-9: a write with no answer ends after the limit, says to check Linear, and is never sent
/// again.
#[tokio::test]
async fn a_hung_linear_write_ends_after_the_limit() {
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
    store.set(ACCOUNT, "fake-linear-token").unwrap();
    let server = RemoteServer::new(
        "linear",
        &url,
        Arc::new(AccountAuth::stored(store, ACCOUNT, None)),
        Arc::new(MemoryRequestLog::default()),
        Arc::new(|| time::Date::from_calendar_date(2026, time::Month::December, 3).unwrap()),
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
    assert!(error.to_string().contains("check Linear"), "{error}");
    assert_eq!(*accepted.lock().unwrap(), 1, "the write was sent again");
}
