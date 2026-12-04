//! #476: GitHub's similar-issues search missed spec 382 R-29's 1.5 s cut-off in every run of
//! PR 473's live check, and each call there opened a new MCP session. These tests split a
//! search into the session's opening and the search itself, against the fake MCP server with a
//! fixed delay on every request standing in for a far server's round trip, and hold the warm
//! path to one request. No network, no key; the token is invented.

mod fake_mcp;

use std::sync::Arc;
use std::time::{Duration, Instant};

use fake_mcp::FakeMcp;
use hyperme_core::connectors::MemoryRequestLog;
use hyperme_core::secrets::{MemorySecretStore, SecretStore};
use hyperme_providers::mcp::{AccountAuth, RemoteServer};

const ACCOUNT: &str = "github:test";
const TOKEN: &str = "invented-device-token";
const SEARCH: &str = "search_issues";
/// The stand-in for one round trip to a far server.
const ROUND_TRIP: Duration = Duration::from_millis(100);

/// A device-flow account (a lasting token, as GitHub's) on a server that knows only
/// `initialize`, as an older server (R-1a), each request delayed by [`ROUND_TRIP`].
async fn github_like() -> (FakeMcp, RemoteServer) {
    let mcp = FakeMcp::start_legacy(Arc::new(|token: &str| token == TOKEN)).await;
    mcp.answer_tool(
        SEARCH,
        r#"{"total_count":0,"incomplete_results":false,"items":[]}"#,
    );
    mcp.set_delay(ROUND_TRIP);
    let store = Arc::new(MemorySecretStore::default());
    store.set(ACCOUNT, TOKEN).unwrap();
    let server = RemoteServer::new(
        "issues",
        mcp.url(),
        Arc::new(AccountAuth::stored(store, ACCOUNT, None)),
        Arc::new(MemoryRequestLog::default()),
        Arc::new(|| time::Date::from_calendar_date(2026, time::Month::December, 4).unwrap()),
    );
    (mcp, server)
}

fn methods(mcp: &FakeMcp) -> Vec<String> {
    mcp.messages()
        .iter()
        .filter_map(|m| m["method"].as_str().map(str::to_owned))
        .collect()
}

/// One search: how long it took, the HTTP requests and the JSON-RPC methods it sent.
async fn search(mcp: &FakeMcp, server: &RemoteServer) -> (Duration, usize, Vec<String>) {
    let (requests, sent) = (mcp.requests(), methods(mcp).len());
    let started = Instant::now();
    let answer = server
        .call_tool_cached(SEARCH, None, &[SEARCH.to_owned()])
        .await;
    let took = started.elapsed();
    assert!(matches!(answer, Ok(Some(_))), "{answer:?}");
    (
        took,
        mcp.requests() - requests,
        methods(mcp).split_off(sent),
    )
}

/// #476: a cold search opens the session first (`server/discover`, refused, then `initialize`
/// and `notifications/initialized`) and then searches; a warm one, on the same client, sends the
/// search alone. The breakdown is printed for `docs/results/`.
#[tokio::test]
async fn a_warm_client_searches_in_one_request() {
    let (mcp, server) = github_like().await;
    let (cold, cold_requests, cold_methods) = search(&mcp, &server).await;
    assert_eq!(
        cold_methods,
        [
            "server/discover",
            "initialize",
            "notifications/initialized",
            "tools/call"
        ]
    );
    let mut warm = Vec::new();
    for _ in 0..3 {
        let (took, requests, sent) = search(&mcp, &server).await;
        assert_eq!(sent, ["tools/call"]);
        assert_eq!(requests, 1);
        warm.push(took);
    }
    println!(
        "round trip {} ms: cold {} ms in {cold_requests} requests ({cold_methods:?}); warm {:?} ms \
         in 1 request each",
        ROUND_TRIP.as_millis(),
        cold.as_millis(),
        warm.iter().map(Duration::as_millis).collect::<Vec<_>>(),
    );
    // The warm search costs one round trip (a loose bound, for slow CI runners); the cold one at
    // least four.
    assert!(warm.iter().all(|w| *w < ROUND_TRIP * 3), "{warm:?}");
    assert!(cold >= ROUND_TRIP * 4, "{cold:?}");
}

/// #476: a kept session the server has since dropped (HTTP 404 on its session id) does not
/// break the kept client: the search opens a new session and is answered, so keeping a client
/// between searches never leaves the card worse off than a new client would.
#[tokio::test]
async fn a_dropped_session_is_opened_again() {
    let (mcp, server) = github_like().await;
    mcp.set_delay(Duration::ZERO);
    search(&mcp, &server).await;
    mcp.forget_sessions();
    let (_, _, sent) = search(&mcp, &server).await;
    assert_eq!(sent.last().map(String::as_str), Some("tools/call"));
    assert!(sent.iter().any(|m| m == "initialize"), "{sent:?}");
    let (_, requests, sent) = search(&mcp, &server).await;
    assert_eq!(
        (requests, sent.as_slice()),
        (1, ["tools/call".to_owned()].as_slice())
    );
}
