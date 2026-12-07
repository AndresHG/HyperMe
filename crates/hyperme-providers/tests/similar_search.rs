//! Spec 382 slice 5b, R-32, AC-20: the similar-issues search beside a ticket's card goes
//! through `RemoteServer::call_tool_cached`, which uses the account's cached access token only:
//! it never refreshes or renews one, and skips on a `401` or with no fresh token. Against the
//! fake OAuth and MCP servers; no test reaches a tracker or needs a key. Names are invented.

mod fake_mcp;
mod fake_oauth;

use std::collections::HashSet;
use std::sync::{Arc, Mutex};

use fake_mcp::FakeMcp;
use fake_oauth::FakeOAuth;
use hyperme_core::connectors::MemoryRequestLog;
use hyperme_core::secrets::{MemorySecretStore, SecretStore};
use hyperme_providers::mcp::{AccountAuth, ConnectorError, RemoteServer};
use hyperme_providers::oauth::{Browser, DEFAULT_LISTEN_TIMEOUT, OAuthClient, OAuthConfig};

const ACCOUNT: &str = "linear:test";
const SEARCH: &str = "list_issues";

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

struct World {
    oauth: FakeOAuth,
    mcp: FakeMcp,
    refused: Arc<Mutex<HashSet<String>>>,
    store: Arc<MemorySecretStore>,
    server: RemoteServer,
}

/// A signed-in account whose access tokens live `ttl` seconds; `warm` keeps the sign-in's token
/// in memory, as after a pull or a ticket.
async fn world(ttl: i64, warm: bool) -> World {
    let oauth = FakeOAuth::start().await;
    oauth.set_access_ttl(ttl);
    let refused = Arc::new(Mutex::new(HashSet::new()));
    let accept = {
        let (oauth, refused) = (oauth.clone(), refused.clone());
        Arc::new(move |token: &str| {
            oauth.issued_access_tokens().iter().any(|t| t == token)
                && !refused.lock().unwrap().contains(token)
        })
    };
    let mcp = FakeMcp::start(accept).await;
    mcp.answer_tool(SEARCH, r#"{"issues":[],"hasNextPage":false}"#);
    let client = Arc::new(OAuthClient::new(OAuthConfig {
        auth_url: oauth.auth_url(),
        token_url: oauth.token_url(),
        revoke_url: None,
        client_id: "fake-client-id".to_owned(),
        client_secret: None,
        extra_auth_params: Vec::new(),
    }));
    let store = Arc::new(MemorySecretStore::default());
    let first = client
        .sign_in(
            &AllowingBrowser,
            &*store,
            ACCOUNT,
            &["read"],
            DEFAULT_LISTEN_TIMEOUT,
        )
        .await
        .unwrap();
    let auth = AccountAuth::new(client, store.clone(), ACCOUNT);
    let auth = if warm { auth.with_token(first) } else { auth };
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
        store,
        server,
    }
}

fn allow() -> Vec<String> {
    vec![SEARCH.to_owned()]
}

/// R-32: with a fresh cached token, the search is sent and answered.
#[tokio::test]
async fn a_warm_token_searches() {
    let world = world(3600, true).await;
    let answer = world
        .server
        .call_tool_cached(SEARCH, None, &allow())
        .await
        .unwrap();
    assert!(answer.is_some());
    assert_eq!(world.mcp.calls(), vec![SEARCH]);
    assert_eq!(world.oauth.refresh_calls(), 0);
}

/// AC-20: a `401` on the search skips it, with no request to the token endpoint and the stored
/// refresh token unchanged.
#[tokio::test]
async fn a_401_skips_without_renewing() {
    let world = world(3600, true).await;
    let refresh = world.store.get(ACCOUNT).unwrap();
    let token_requests = world.oauth.token_requests().len();
    world
        .refused
        .lock()
        .unwrap()
        .extend(world.oauth.issued_access_tokens());
    let answer = world
        .server
        .call_tool_cached(SEARCH, None, &allow())
        .await
        .unwrap();
    assert!(answer.is_none());
    assert!(world.mcp.unauthorized() >= 1);
    assert_eq!(world.oauth.token_requests().len(), token_requests);
    assert_eq!(world.oauth.refresh_calls(), 0);
    assert_eq!(world.store.get(ACCOUNT).unwrap(), refresh);
}

/// AC-20: with an expired cached token, or none, the search is skipped with no request to the
/// token endpoint or the MCP server.
#[tokio::test]
async fn no_fresh_token_skips_without_any_request() {
    for (ttl, warm) in [(0, true), (3600, false)] {
        let world = world(ttl, warm).await;
        let token_requests = world.oauth.token_requests().len();
        let answer = world
            .server
            .call_tool_cached(SEARCH, None, &allow())
            .await
            .unwrap();
        assert!(answer.is_none(), "ttl {ttl}, warm {warm}");
        assert!(world.mcp.messages().is_empty(), "ttl {ttl}, warm {warm}");
        assert_eq!(world.oauth.token_requests().len(), token_requests);
    }
}

/// The search still keeps to its allowlist.
#[tokio::test]
async fn the_search_keeps_to_its_allowlist() {
    let world = world(3600, true).await;
    let error = world
        .server
        .call_tool_cached("save_issue", None, &allow())
        .await
        .unwrap_err();
    assert!(matches!(error, ConnectorError::NotAllowed(_)), "{error:?}");
    assert!(world.mcp.messages().is_empty());
}
