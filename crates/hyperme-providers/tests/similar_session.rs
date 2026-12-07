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
use hyperme_providers::mcp::{AccountAuth, KeptKey, KeptServers, RemoteServer};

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

/// The key of the one kept client in these tests.
fn key() -> KeptKey {
    KeptKey {
        account: ACCOUNT.to_owned(),
        connector: "github".to_owned(),
        server: "issues".to_owned(),
        url: "https://example.test/x/issues".to_owned(),
    }
}

fn build(url: &str) -> Result<RemoteServer, String> {
    let store = Arc::new(MemorySecretStore::default());
    store.set(ACCOUNT, TOKEN).map_err(|e| e.to_string())?;
    Ok(RemoteServer::new(
        "issues",
        url,
        Arc::new(AccountAuth::stored(store, ACCOUNT, None)),
        Arc::new(MemoryRequestLog::default()),
        Arc::new(|| time::Date::from_calendar_date(2026, time::Month::December, 4).unwrap()),
    ))
}

/// One search on the kept client of [`key`] for `mcp`.
async fn kept_search(
    kept: &Arc<KeptServers>,
    mcp: &FakeMcp,
) -> Result<Option<rmcp::model::CallToolResult>, String> {
    let client = kept.client(&key(), || build(mcp.url()))?;
    kept.call_tool_cached(&key(), &client, SEARCH, None)
        .await
        .map_err(|e| e.to_string())
}

/// #476: one client per account, connector, server and address, reused while kept; another
/// address or account gets its own, and forgetting an account (a new sign-in, a disconnect)
/// drops only its own.
#[test]
fn clients_are_kept_per_key_and_forgotten_by_account() {
    let kept = KeptServers::new(Duration::from_secs(600));
    let at = |account: &str, url: &str| KeptKey {
        account: account.to_owned(),
        url: url.to_owned(),
        ..key()
    };
    let first = kept
        .client(&at("github:work", "https://a.test"), || {
            build("https://a.test")
        })
        .unwrap();
    let again = kept
        .client(&at("github:work", "https://a.test"), || {
            Err("built twice".to_owned())
        })
        .unwrap();
    assert!(Arc::ptr_eq(&first, &again));
    kept.client(&at("github:work", "https://b.test"), || {
        build("https://b.test")
    })
    .unwrap();
    let home = kept
        .client(&at("github:home", "https://a.test"), || {
            build("https://a.test")
        })
        .unwrap();
    assert!(
        kept.client(&at("github:none", "https://a.test"), || Err::<
            RemoteServer,
            _,
        >(
            "no token"
        ))
        .is_err()
    );
    assert_eq!(kept.len(), 3);
    kept.forget_account("github:work");
    assert_eq!(kept.len(), 1);
    let still = kept
        .client(&at("github:home", "https://a.test"), || {
            Err("built twice".to_owned())
        })
        .unwrap();
    assert!(Arc::ptr_eq(&home, &still));
}

/// Review of PR 492 (3): a search that fails on a kept client drops that client, so the next
/// search starts clean with a new client and a new session, not a broken one.
#[tokio::test]
async fn a_failed_search_drops_the_kept_client() {
    let (mcp, _) = github_like().await;
    mcp.set_delay(Duration::ZERO);
    let kept = Arc::new(KeptServers::new(Duration::from_secs(600)));
    assert!(matches!(kept_search(&kept, &mcp).await, Ok(Some(_))));
    assert_eq!(kept.len(), 1);
    mcp.fail_next(10);
    assert!(!matches!(kept_search(&kept, &mcp).await, Ok(Some(_))));
    assert_eq!(kept.len(), 0, "the failed client is not kept");
    mcp.fail_next(0);
    let before = methods(&mcp).len();
    assert!(matches!(kept_search(&kept, &mcp).await, Ok(Some(_))));
    let sent = methods(&mcp).split_off(before);
    assert!(sent.iter().any(|m| m == "initialize"), "{sent:?}");
    assert_eq!(kept.len(), 1);
}

/// Review of PR 492 (3): a kept client idle for the idle time is dropped and its session ended,
/// so nothing stays open or reconnecting for the app's lifetime (idle CPU near 0); a search in
/// between keeps it.
#[tokio::test]
async fn an_idle_kept_client_is_dropped_and_its_session_ended() {
    let (mcp, _) = github_like().await;
    mcp.set_delay(Duration::ZERO);
    let idle = Duration::from_millis(300);
    let kept = Arc::new(KeptServers::new(idle));
    kept_search(&kept, &mcp).await.unwrap();
    tokio::time::sleep(idle / 2).await;
    kept_search(&kept, &mcp).await.unwrap();
    tokio::time::sleep(idle * 2 / 3).await;
    assert_eq!(kept.len(), 1, "used within the idle time: still kept");

    tokio::time::sleep(idle * 2).await;
    assert_eq!(kept.len(), 0);
    // Its session is over: nothing more reaches the server while nobody searches...
    let quiet = mcp.requests();
    tokio::time::sleep(idle).await;
    assert_eq!(mcp.requests(), quiet);
    // ...and the next search opens a new one.
    let before = methods(&mcp).len();
    kept_search(&kept, &mcp).await.unwrap();
    let sent = methods(&mcp).split_off(before);
    assert!(sent.iter().any(|m| m == "initialize"), "{sent:?}");
}

/// The stand-in for planning a ticket (stage 3's model and the plan), longer than a cold
/// session's opening (about 4.3 round trips on the fake).
const PLAN: Duration = Duration::from_millis(600);

/// #476 (coordinator, after PR 500's live run): a session opened when the router recognizes a
/// ticket, while the ticket is planned, makes the search after the plan cost one request, so
/// the cold opening no longer falls on the search. Printed for `docs/results/`.
#[tokio::test]
async fn a_warm_up_during_the_plan_leaves_the_search_one_round_trip() {
    let (mcp, _) = github_like().await;
    let kept = Arc::new(KeptServers::new(Duration::from_secs(600)));
    let started = Instant::now();
    let client = kept.client(&key(), || build(mcp.url())).unwrap();
    let key = key();
    let (warmed, ()) = tokio::join!(
        kept.warm(&key, &client, client.cached_token()),
        tokio::time::sleep(PLAN)
    );
    let planned = started.elapsed();
    assert!(matches!(warmed, Ok(true)), "{warmed:?}");
    assert_eq!(
        methods(&mcp),
        ["server/discover", "initialize", "notifications/initialized"]
    );

    let (requests, before) = (mcp.requests(), methods(&mcp).len());
    let searched = Instant::now();
    assert!(matches!(kept_search(&kept, &mcp).await, Ok(Some(_))));
    let search = searched.elapsed();
    assert_eq!(mcp.requests() - requests, 1);
    assert_eq!(methods(&mcp).split_off(before), ["tools/call"]);
    let total = started.elapsed();
    println!(
        "round trip {} ms, plan {} ms: warm-up within the plan ({} ms), then the search {} ms \
         in 1 request; release to answer {} ms (a cold search after the plan: about {} ms)",
        ROUND_TRIP.as_millis(),
        PLAN.as_millis(),
        planned.as_millis(),
        search.as_millis(),
        total.as_millis(),
        (PLAN + ROUND_TRIP * 43 / 10).as_millis(),
    );
    // The opening overlapped the plan: the plan's time plus one round trip (a loose bound for
    // slow CI runners), never the plan plus a cold opening.
    assert!(search < ROUND_TRIP * 3, "{search:?}");
    assert!(total < PLAN + ROUND_TRIP * 3, "{total:?}");
}

/// #476: a search that starts while the warm-up is still opening the session waits for that
/// session instead of opening a second one.
#[tokio::test]
async fn a_search_during_the_warm_up_opens_one_session() {
    let (mcp, _) = github_like().await;
    let kept = Arc::new(KeptServers::new(Duration::from_secs(600)));
    let client = kept.client(&key(), || build(mcp.url())).unwrap();
    let key = key();
    let (warmed, searched) = tokio::join!(kept.warm(&key, &client, client.cached_token()), async {
        tokio::time::sleep(ROUND_TRIP / 2).await;
        kept_search(&kept, &mcp).await
    });
    assert!(matches!(warmed, Ok(true)), "{warmed:?}");
    assert!(matches!(searched, Ok(Some(_))), "{searched:?}");
    let sent = methods(&mcp);
    assert_eq!(
        sent.iter().filter(|m| *m == "initialize").count(),
        1,
        "{sent:?}"
    );
    assert_eq!(kept.len(), 1);
}

/// #476: a warm-up that fails drops its client, as a failed search does, so the search starts
/// clean; one with no cached token (R-32) opens nothing and keeps nothing.
#[tokio::test]
async fn a_failed_warm_up_drops_the_client() {
    let (mcp, _) = github_like().await;
    mcp.set_delay(Duration::ZERO);
    let kept = Arc::new(KeptServers::new(Duration::from_secs(600)));
    mcp.fail_next(10);
    let client = kept.client(&key(), || build(mcp.url())).unwrap();
    assert!(!matches!(
        kept.warm(&key(), &client, client.cached_token()).await,
        Ok(true)
    ));
    assert_eq!(kept.len(), 0);
    mcp.fail_next(0);
    assert!(matches!(kept_search(&kept, &mcp).await, Ok(Some(_))));

    let tokenless = Arc::new(KeptServers::new(Duration::from_secs(600)));
    let client = tokenless
        .client(&key(), || {
            Ok::<_, String>(RemoteServer::new(
                "issues",
                mcp.url(),
                Arc::new(AccountAuth::stored(
                    Arc::new(MemorySecretStore::default()),
                    ACCOUNT,
                    None,
                )),
                Arc::new(MemoryRequestLog::default()),
                Arc::new(|| {
                    time::Date::from_calendar_date(2026, time::Month::December, 4).unwrap()
                }),
            ))
        })
        .unwrap();
    let before = mcp.requests();
    assert!(matches!(
        tokenless.warm(&key(), &client, client.cached_token()).await,
        Ok(false)
    ));
    assert_eq!(mcp.requests(), before, "nothing sent without a token");
    assert_eq!(tokenless.len(), 0);
}

/// #476: a warm-up never followed by a search (the card dropped, another tracker chosen) is
/// dropped after the idle time and its session ended, as an unused search client is.
#[tokio::test]
async fn an_unused_warm_up_is_dropped_when_idle() {
    let (mcp, _) = github_like().await;
    mcp.set_delay(Duration::ZERO);
    let idle = Duration::from_millis(300);
    let kept = Arc::new(KeptServers::new(idle));
    let client = kept.client(&key(), || build(mcp.url())).unwrap();
    assert!(
        kept.warm(&key(), &client, client.cached_token())
            .await
            .unwrap()
    );
    drop(client);
    assert_eq!(kept.len(), 1);
    tokio::time::sleep(idle * 2).await;
    assert_eq!(kept.len(), 0);
    let quiet = mcp.requests();
    tokio::time::sleep(idle).await;
    assert_eq!(mcp.requests(), quiet);
}
