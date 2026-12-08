//! Slice B2 of specs/232-calendar: the real Google preset's consent against the fake OAuth
//! server, the granted scopes recorded from the token answer, and a token without the write
//! scope refused by the server as Google's is (an HTTP 403, not a tool answer). Tests cite
//! `specs/232-calendar/spec.md`. No test calls Google or needs a key.

mod fake_mcp;
mod fake_oauth;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use fake_mcp::{FakeMcp, ScopeRefusal};
use fake_oauth::{FakeOAuth, Granted};
use hyperme_core::config::Connectors;
use hyperme_core::connector_settings as cs;
use hyperme_core::connector_setup as core_setup;
use hyperme_core::connectors::MemoryRequestLog;
use hyperme_core::health::{AccountStatusStore, MemoryAccountStatus, SyncOutcome, guarded_sync};
use hyperme_core::registry::{Connector, Transport};
use hyperme_core::secrets::MemorySecretStore;
use hyperme_core::sync::{SyncError, ToolCaller};
use hyperme_providers::actions::{ActionError, Confirmer, Decision, run_action};
use hyperme_providers::mcp::{AccountAuth, ConnectorError, McpCaller, RemoteServer};
use hyperme_providers::oauth::{Browser, DEFAULT_LISTEN_TIMEOUT};
use hyperme_providers::setup::{self, ClientCredentials};
use time::{Date, Month};

const WRITE: &str = "https://www.googleapis.com/auth/calendar.events";
const FULL: &str = "https://www.googleapis.com/auth/calendar";
const CAL_LIST: &str = "https://www.googleapis.com/auth/calendar.calendarlist.readonly";
const CAL_READ: &str = "https://www.googleapis.com/auth/calendar.events.readonly";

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

fn day() -> Date {
    Date::from_calendar_date(2026, Month::December, 4).unwrap()
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("calendar_write_scope")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// The shipped Google preset, with only its endpoints pointed at the fakes, so the consent is
/// the real one's.
fn google(oauth: &FakeOAuth, mcp: &FakeMcp, name: &str, v0_3: bool) -> Connector {
    let text = include_str!("../../hyperme-core/presets/google.toml")
        .replace(
            "https://accounts.google.com/o/oauth2/v2/auth",
            &oauth.auth_url(),
        )
        .replace("https://oauth2.googleapis.com/token", &oauth.token_url())
        .replace("https://oauth2.googleapis.com/revoke", &oauth.revoke_url())
        .replace("https://calendarmcp.googleapis.com/mcp/v1self", mcp.url())
        .replace("https://gmailmcp.googleapis.com/mcp/v1", mcp.url())
        .replace("\nid = \"google\"\n", "\nid = \"fakegoogle\"\n");
    let dir = temp_dir(name);
    std::fs::write(dir.join("fakegoogle.toml"), text).unwrap();
    cs::registry(Some(&dir), &Connectors::default())
        .unwrap()
        .with_v0_3(v0_3)
        .get("fakegoogle")
        .unwrap()
        .clone()
}

async fn fakes() -> (FakeOAuth, FakeMcp) {
    let oauth = FakeOAuth::start().await;
    let accept = {
        let oauth = oauth.clone();
        Arc::new(move |token: &str| oauth.issued_access_tokens().iter().any(|t| t == token))
    };
    let mcp = FakeMcp::start_stateless(accept).await;
    (oauth, mcp)
}

fn with_client(store: &MemorySecretStore) {
    setup::save_client(
        store,
        "fakegoogle",
        &ClientCredentials {
            client_id: "fake-client-id".to_owned(),
            client_secret: Some("fake-client-secret".to_owned()),
        },
    )
    .unwrap();
}

fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| (*s).to_owned()).collect()
}

/// AC-17, R-32, R-33: with 0.3 on, the consent URL of a Google sign-in with the calendar on
/// holds the write scope and never the full calendar scope, and the sign-in returns what Google
/// granted, which the account saves with the write feature. With 0.3 off the URL lacks it.
#[tokio::test]
async fn the_consent_holds_the_write_scope_only_with_0_3_on() {
    let (oauth, mcp) = fakes().await;
    let store = MemorySecretStore::default();
    with_client(&store);
    for v0_3 in [true, false] {
        let google = google(&oauth, &mcp, &format!("consent-{v0_3}"), v0_3);
        let client = setup::oauth_client(&google, &store).unwrap();
        let features = core_setup::sign_in_features(&google, &strings(&["calendar"]));
        let signed = setup::sign_in_account(
            &client,
            &google,
            &AllowingBrowser,
            &store,
            "work",
            &features,
            DEFAULT_LISTEN_TIMEOUT,
        )
        .await
        .unwrap();
        let consent = oauth.authorize_queries().pop().unwrap();
        let asked: Vec<&str> = consent["scope"].split(' ').collect();
        assert!(
            asked.contains(&CAL_LIST) && asked.contains(&CAL_READ),
            "{v0_3}"
        );
        assert_eq!(asked.contains(&WRITE), v0_3, "{asked:?}");
        assert!(!asked.contains(&FULL));
        assert_eq!(signed.granted.contains(&WRITE.to_owned()), v0_3);

        let mut connectors = Connectors::default();
        core_setup::add_account(
            &mut connectors,
            "fakegoogle",
            "work",
            &features,
            Some(&signed.granted),
        )
        .unwrap();
        let account = &connectors.accounts[0];
        assert_eq!(
            core_setup::may_use(&google, account, "calendar.events_write"),
            v0_3
        );
    }
}

/// R-33, design.md "Failure modes": the user unticks the write scope on the consent page.
/// The granted scopes say so, and the account is in the "Sign in again" state. A token answer
/// with no `scope` means everything asked was granted (RFC 6749, 5.1).
#[tokio::test]
async fn granted_scopes_come_from_the_token_answer() {
    let (oauth, mcp) = fakes().await;
    let store = MemorySecretStore::default();
    with_client(&store);
    let google = google(&oauth, &mcp, "granted", true);
    let client = setup::oauth_client(&google, &store).unwrap();
    let features = core_setup::sign_in_features(&google, &strings(&["calendar"]));
    let sign_in = || {
        setup::sign_in_account(
            &client,
            &google,
            &AllowingBrowser,
            &store,
            "work",
            &features,
            DEFAULT_LISTEN_TIMEOUT,
        )
    };

    oauth.set_granted(Granted::These(format!("{CAL_LIST} {CAL_READ}")));
    let unticked = sign_in().await.unwrap();
    assert_eq!(unticked.granted, strings(&[CAL_LIST, CAL_READ]));
    let mut connectors = Connectors::default();
    core_setup::add_account(
        &mut connectors,
        "fakegoogle",
        "work",
        &features,
        Some(&unticked.granted),
    )
    .unwrap();
    // #668: a calendar-only account is offered mail too.
    let lines: Vec<String> = core_setup::missing(&google, &connectors.accounts[0])
        .into_iter()
        .map(|(_, line)| line)
        .collect();
    assert_eq!(
        lines,
        strings(&[
            "Sign in again to let Hyper add events",
            "Sign in again to let Hyper read your mail"
        ])
    );

    oauth.set_granted(Granted::Missing);
    let silent = sign_in().await.unwrap();
    assert_eq!(silent.granted, strings(&[CAL_LIST, CAL_READ, WRITE]));
}

/// The card's Enter.
struct Enter;

impl Confirmer for Enter {
    async fn confirm(&self, _preview: &hyperme_core::actions::Preview) -> Decision {
        Decision::Enter
    }
}

fn now() -> time::UtcDateTime {
    time::UtcDateTime::new(day(), time::Time::from_hms(9, 30, 0).unwrap())
}

fn calendar_server(google: &Connector, auth: Arc<AccountAuth>) -> RemoteServer {
    let Transport::Http(url) = &google.server("calendar").unwrap().transport else {
        panic!("calendar is an HTTP server");
    };
    RemoteServer::new(
        "calendar",
        url,
        auth,
        Arc::new(MemoryRequestLog::default()),
        Arc::new(day),
    )
}

/// B1's finding: a token without the write scope fails `create_event` as an HTTP 403 before any
/// tool answer. On the action path it maps to the sign-in-again error, not a generic transport
/// failure, and is sent once, never retried; a pull refused that way fails as it did before.
/// A 403 whose challenge names no error counts too (review of PR 450). Neither path marks the
/// whole account "Sign in again", so its reads keep syncing.
#[tokio::test]
async fn a_missing_scope_means_sign_in_again() {
    for how in [
        ScopeRefusal::Header,
        ScopeRefusal::BareHeader,
        ScopeRefusal::Body,
    ] {
        let (oauth, mcp) = fakes().await;
        let store = Arc::new(MemorySecretStore::default());
        with_client(&store);
        let google = google(&oauth, &mcp, "refused", true);
        let client = Arc::new(setup::oauth_client(&google, &*store).unwrap());
        let signed = setup::sign_in_account(
            &client,
            &google,
            &AllowingBrowser,
            &*store,
            "work",
            &core_setup::sign_in_features(&google, &strings(&["calendar"])),
            DEFAULT_LISTEN_TIMEOUT,
        )
        .await
        .unwrap();
        let auth = Arc::new(
            AccountAuth::new(client.clone(), store.clone(), "fakegoogle:work")
                .with_token(signed.access),
        );
        mcp.refuse_scope("create_event", how);

        // The action path: the gate lets an account that may add events through, the card is
        // confirmed, and the call is refused for the scope.
        let mut connectors = Connectors::default();
        let features = core_setup::sign_in_features(&google, &strings(&["calendar"]));
        core_setup::add_account(
            &mut connectors,
            "fakegoogle",
            "work",
            &features,
            Some(&signed.granted),
        )
        .unwrap();
        let server = calendar_server(&google, auth.clone());
        let refused = run_action(
            &server,
            &google,
            &connectors.accounts[0],
            "create_event",
            serde_json::json!({"summary": "Lunch with Sam"}),
            &Enter,
        )
        .await
        .unwrap_err();
        let ActionError::Connector(error) = refused else {
            panic!("{refused:?}");
        };
        assert!(
            matches!(error, ConnectorError::ScopeMissing(_)),
            "{error:?}"
        );
        assert!(error.to_string().contains("sign in again"), "{error}");
        let sent = mcp
            .tool_calls()
            .iter()
            .filter(|c| c["name"] == "create_event")
            .count();
        assert_eq!(sent, 1, "never retried");

        let caller = McpCaller::new(
            vec![calendar_server(&google, auth)],
            strings(&["create_event"]),
        );
        let status = MemoryAccountStatus::default();
        let outcome = guarded_sync(&status, "fakegoogle:work", "Calendar", now(), || {
            caller.call("calendar", "create_event", serde_json::json!({}))
        })
        .await;
        assert!(matches!(outcome, SyncOutcome::Failed(_)), "{outcome:?}");
        assert_eq!(
            status.sign_in_needed("fakegoogle:work"),
            Ok(false),
            "reads keep syncing"
        );
        let error = caller
            .call("calendar", "create_event", serde_json::json!({}))
            .await
            .unwrap_err();
        // A pull keeps master's mapping, also in 0.2: a failure with the transport's words, not
        // "Sign in again", and the account is not marked (security review of PR 450). Its own
        // kind lets Home → Calendar give it its own line (owner's live check of AC-20).
        let SyncError::ScopeMissing(_) = &error else {
            panic!("{error:?}");
        };
        assert!(
            error
                .to_string()
                .starts_with("could not reach the server: "),
            "{error}"
        );
    }
}
