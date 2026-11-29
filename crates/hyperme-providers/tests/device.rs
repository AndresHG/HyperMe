//! Sign in with GitHub (#339): the device flow against a local fake of GitHub's endpoints, the
//! token in the keychain, a pasted token checked against a fake MCP server, and Disconnect.
//! Tests cite the issue's AC-n. No test reaches GitHub or needs a real token (AC-10).

mod fake_device;
mod fake_mcp;

use std::sync::{Arc, Mutex};
use std::time::Duration;

use fake_device::{FakeDevice, Poll};
use fake_mcp::FakeMcp;
use hyperme_core::connectors::MemoryRequestLog;
use hyperme_core::registry::{Auth, Connector, DeviceEndpoints, Registry, Transport};
use hyperme_core::secrets::{MemorySecretStore, SecretStore};
use hyperme_providers::device::{DeviceClient, Pause};
use hyperme_providers::mcp::RemoteServer;
use hyperme_providers::oauth::OAuthError;
use hyperme_providers::setup::{self, SetupError};

/// Records each pause instead of sleeping, so a test runs at once.
#[derive(Default)]
struct Recorded(Mutex<Vec<Duration>>);

impl Pause for Recorded {
    fn pause(&self, length: Duration) -> std::pin::Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        self.0.lock().unwrap().push(length);
        Box::pin(async {})
    }
}

impl Recorded {
    fn seconds(&self) -> Vec<u64> {
        self.0
            .lock()
            .unwrap()
            .iter()
            .map(Duration::as_secs)
            .collect()
    }
}

/// The GitHub preset pointed at the fakes.
fn github(device: &FakeDevice, mcp: Option<&FakeMcp>) -> Connector {
    let mut github = Registry::load(None, &[])
        .unwrap()
        .get("github")
        .unwrap()
        .clone();
    let Auth::Device(endpoints) = &github.auth else {
        panic!("device preset");
    };
    github.auth = Auth::Device(DeviceEndpoints {
        device_url: device.device_url(),
        token_url: device.token_url(),
        ..endpoints.clone()
    });
    if let Some(mcp) = mcp {
        github.servers[0].transport = Transport::Http(mcp.url().to_owned());
    }
    github
}

fn client(device: &FakeDevice) -> DeviceClient {
    setup::device_client(&github(device, None)).unwrap()
}

/// AC-3: the code request carries the public client ID and only the scope chosen; the device
/// code itself never shows in a `Debug` output.
#[tokio::test]
async fn the_code_request_asks_only_for_the_chosen_scope() {
    let device = FakeDevice::start(vec![]).await;
    let code = client(&device).start(&["repo"]).await.unwrap();
    assert_eq!(code.user_code, "WDJB-MJHT");
    assert_eq!(code.verification_uri, "https://github.com/login/device");
    assert_eq!(code.interval, Duration::from_secs(5));
    assert!(!format!("{code:?}").contains("fake-device-code"));
    let (path, form) = &device.requests()[0];
    assert_eq!(path, "/device/code");
    assert_eq!(form["client_id"], "Ov23liCnJwlgheltlfKs");
    assert_eq!(form["scope"], "repo");
    assert!(!form.contains_key("client_secret"));
}

/// AC-4: polls wait the interval GitHub gives; `slow_down` takes the new interval, or adds 5 s.
#[tokio::test]
async fn polling_keeps_to_the_interval_and_slows_down() {
    let device = FakeDevice::start(vec![
        Poll::Pending,
        Poll::SlowDown(Some(10)),
        Poll::Pending,
        Poll::SlowDown(None),
        Poll::Token,
    ])
    .await;
    let client = client(&device);
    let code = client.start(&["public_repo"]).await.unwrap();
    let pause = Recorded::default();
    let token = client.wait(&code, &pause).await.unwrap();
    assert_eq!(pause.seconds(), [5, 5, 10, 10, 15]);
    assert_eq!(device.polls(), 5);
    assert!(!format!("{token:?}").contains("fake-gh-token"));
}

/// AC-4: a refusal, an expired code and the code's own expiry each stop with their reason.
#[tokio::test]
async fn polling_stops_on_denied_expired_and_the_deadline() {
    let device = FakeDevice::start(vec![Poll::Pending, Poll::Denied]).await;
    let client = client(&device);
    let code = client.start(&["public_repo"]).await.unwrap();
    let error = client.wait(&code, &Recorded::default()).await.unwrap_err();
    assert!(
        matches!(error, OAuthError::Denied(ref e) if e == "access_denied"),
        "{error:?}"
    );

    let device = FakeDevice::start(vec![Poll::Expired]).await;
    let client = self::client(&device);
    let code = client.start(&["public_repo"]).await.unwrap();
    let error = client.wait(&code, &Recorded::default()).await.unwrap_err();
    assert!(matches!(error, OAuthError::CodeExpired), "{error:?}");

    // Always pending: waiting stops once the code's 12 seconds are spent, after two polls.
    let device = FakeDevice::start(vec![]).await;
    device.set_expires_in(12);
    let client = self::client(&device);
    let code = client.start(&["public_repo"]).await.unwrap();
    let pause = Recorded::default();
    let error = client.wait(&code, &pause).await.unwrap_err();
    assert!(matches!(error, OAuthError::CodeExpired), "{error:?}");
    assert_eq!(pause.seconds(), [5, 5]);
    assert!(error.to_string().contains("expired"), "{error}");
}

/// AC-5, AC-6: a token that does not expire goes to the keychain under the account, and the
/// account's servers send it as it is.
#[tokio::test]
async fn a_lasting_token_is_kept_and_used() {
    let device = FakeDevice::start(vec![Poll::Token]).await;
    let mcp = FakeMcp::start(Arc::new(|token| token == "fake-gh-token-1")).await;
    let github = github(&device, Some(&mcp));
    let client = setup::device_client(&github).unwrap();
    let code = client.start(&["public_repo"]).await.unwrap();
    let token = client.wait(&code, &Recorded::default()).await.unwrap();
    let store: Arc<dyn SecretStore + Send + Sync> = Arc::new(MemorySecretStore::default());
    setup::save_device_token(&*store, "github:personal", &token).unwrap();
    assert_eq!(
        store.get("github:personal").unwrap().as_deref(),
        Some("fake-gh-token-1")
    );
    assert_eq!(store.get("github:personal#refresh").unwrap(), None);

    let auth = Arc::new(setup::account_auth(&github, store.clone(), "github:personal").unwrap());
    let server = RemoteServer::new(
        "issues",
        mcp.url(),
        auth,
        Arc::new(MemoryRequestLog::default()),
        Arc::new(|| time::Date::from_calendar_date(2026, time::Month::November, 29).unwrap()),
    );
    assert_eq!(server.list_tools().await.unwrap().len(), 2);
    assert!(
        mcp.auth_headers()
            .iter()
            .all(|h| h == "Bearer fake-gh-token-1")
    );
}

/// AC-6: when the server refuses a lasting token, the account needs a new sign-in; HyperMe
/// does not loop on it.
#[tokio::test]
async fn a_refused_lasting_token_means_sign_in_again() {
    let device = FakeDevice::start(vec![]).await;
    let mcp = FakeMcp::start(Arc::new(|_| false)).await;
    let github = github(&device, Some(&mcp));
    let store: Arc<dyn SecretStore + Send + Sync> = Arc::new(MemorySecretStore::default());
    store.set("github:personal", "fake-revoked").unwrap();
    let auth = Arc::new(setup::account_auth(&github, store, "github:personal").unwrap());
    let server = RemoteServer::new(
        "issues",
        mcp.url(),
        auth,
        Arc::new(MemoryRequestLog::default()),
        Arc::new(|| time::Date::from_calendar_date(2026, time::Month::November, 29).unwrap()),
    );
    let error = server.list_tools().await.unwrap_err();
    assert!(
        matches!(error, hyperme_providers::mcp::ConnectorError::SignInAgain),
        "{error:?}"
    );
}

/// AC-6: a refresh token, if GitHub sends one, is kept apart and used with the client ID
/// alone; when GitHub wants a secret for it, the account needs a new sign-in.
#[tokio::test]
async fn a_refresh_token_is_used_with_the_client_id_alone() {
    let device = FakeDevice::start(vec![Poll::Expiring]).await;
    let github = github(&device, None);
    let client = setup::device_client(&github).unwrap();
    let code = client.start(&["public_repo"]).await.unwrap();
    let token = client.wait(&code, &Recorded::default()).await.unwrap();
    let store: Arc<dyn SecretStore + Send + Sync> = Arc::new(MemorySecretStore::default());
    setup::save_device_token(&*store, "github:work", &token).unwrap();
    assert!(store.get("github:work#refresh").unwrap().is_some());

    let auth = setup::account_auth(&github, store.clone(), "github:work").unwrap();
    let first = auth.token().await.unwrap();
    let renewed = auth.renew(&first).await.unwrap();
    assert_ne!(renewed.secret(), first.secret());
    assert_eq!(
        store.get("github:work").unwrap().as_deref(),
        Some(renewed.secret())
    );
    let (_, form) = device.requests().pop().unwrap();
    assert_eq!(form["grant_type"], "refresh_token");
    assert!(!form.contains_key("client_secret"));

    device.refresh_needs_secret();
    let again = auth.renew(&renewed).await.unwrap_err();
    assert!(matches!(again, OAuthError::SignInAgain), "{again:?}");
}

/// AC-7: a pasted token is kept only when the server takes it.
#[tokio::test]
async fn a_pasted_token_is_checked_and_kept_only_if_it_works() {
    let device = FakeDevice::start(vec![]).await;
    let mcp = FakeMcp::start(Arc::new(|token| token == "fake-pat")).await;
    let github = github(&device, Some(&mcp));
    let store: Arc<dyn SecretStore + Send + Sync> = Arc::new(MemorySecretStore::default());

    let error = setup::paste_token(&github, store.clone(), "github:work", "fake-wrong")
        .await
        .unwrap_err();
    assert!(matches!(error, SetupError::TokenRefused), "{error:?}");
    assert!(!error.to_string().contains("fake-wrong"));
    assert_eq!(store.get("github:work").unwrap(), None);

    let checks = setup::paste_token(&github, store.clone(), "github:work", "  fake-pat\n")
        .await
        .unwrap();
    assert_eq!(checks, 2);
    assert_eq!(
        store.get("github:work").unwrap().as_deref(),
        Some("fake-pat")
    );
}

/// AC-9: Disconnect forgets the token, any refresh token and the account's data, and points
/// at GitHub's page, since there is no secret to revoke with.
#[tokio::test]
async fn disconnect_forgets_and_points_at_github() {
    let device = FakeDevice::start(vec![]).await;
    let github = github(&device, None);
    let store = MemorySecretStore::default();
    store.set("github:work", "fake-gh-token-1").unwrap();
    store
        .set("github:work#refresh", "fake-gh-refresh-1")
        .unwrap();
    let data = MemoryRequestLog::default();
    let note = setup::forget_device(&github, &store, &data, "github:work").unwrap();
    assert_eq!(store.get("github:work").unwrap(), None);
    assert_eq!(store.get("github:work#refresh").unwrap(), None);
    assert!(
        note.contains("https://github.com/settings/applications"),
        "{note}"
    );
}

/// AC-4 (review of PR 342): a blip while polling does not end the sign-in; the next poll, an
/// interval later, goes on.
#[tokio::test]
async fn a_blip_while_polling_waits_for_the_next_poll() {
    let device = FakeDevice::start(vec![Poll::Garbage, Poll::Token]).await;
    let client = client(&device);
    let code = client.start(&["public_repo"]).await.unwrap();
    let pause = Recorded::default();
    client.wait(&code, &pause).await.unwrap();
    assert_eq!(pause.seconds(), [5, 5]);
}

/// AC-7 (review of PR 342): a refused paste for an account that works leaves its token alone.
#[tokio::test]
async fn a_refused_paste_keeps_the_working_token() {
    let device = FakeDevice::start(vec![]).await;
    let mcp = FakeMcp::start(Arc::new(|token| token == "fake-good")).await;
    let github = github(&device, Some(&mcp));
    let store: Arc<dyn SecretStore + Send + Sync> = Arc::new(MemorySecretStore::default());
    store.set("github:work", "fake-good").unwrap();
    store
        .set("github:work#refresh", "fake-gh-refresh-1")
        .unwrap();
    setup::paste_token(&github, store.clone(), "github:work", "fake-typo")
        .await
        .unwrap_err();
    assert_eq!(
        store.get("github:work").unwrap().as_deref(),
        Some("fake-good")
    );
    assert!(store.get("github:work#refresh").unwrap().is_some());
}

/// AC-6 (review of PR 342): after a new sign-in, a server refusing the old cached token gets
/// the new one from the keychain rather than "Sign in again".
#[tokio::test]
async fn renew_takes_a_newer_token_from_the_keychain() {
    let device = FakeDevice::start(vec![]).await;
    let github = github(&device, None);
    let store: Arc<dyn SecretStore + Send + Sync> = Arc::new(MemorySecretStore::default());
    store.set("github:work", "fake-old").unwrap();
    let auth = setup::account_auth(&github, store.clone(), "github:work").unwrap();
    let old = auth.token().await.unwrap();
    store.set("github:work", "fake-new").unwrap();
    assert_eq!(auth.renew(&old).await.unwrap().secret(), "fake-new");
    let again = auth.renew(&auth.token().await.unwrap()).await.unwrap_err();
    assert!(matches!(again, OAuthError::SignInAgain), "{again:?}");
}

/// Coordinator's review of PR 342: an answer naming another page than the preset's is refused,
/// so HyperMe never opens a page, app or scheme the server picked.
#[tokio::test]
async fn an_answer_naming_another_page_is_refused() {
    let device = FakeDevice::start(vec![]).await;
    for page in [
        "file:///Applications/Calculator.app",
        "https://github.com.example.test/login/device",
        "http://github.com/login/device",
    ] {
        device.set_verification(page);
        let error = client(&device).start(&["public_repo"]).await.unwrap_err();
        assert!(matches!(error, OAuthError::Config(_)), "{page}: {error:?}");
        assert!(!error.to_string().contains(page), "{error}");
    }
}

/// Coordinator's review of PR 342: a redirect on the token poll is not followed, so the device
/// code is never sent anywhere else; the poll counts as a blip and the next one goes on.
#[tokio::test]
async fn a_redirect_on_the_token_poll_is_not_followed() {
    let device = FakeDevice::start(vec![Poll::Redirect, Poll::Token]).await;
    let client = client(&device);
    let code = client.start(&["public_repo"]).await.unwrap();
    client.wait(&code, &Recorded::default()).await.unwrap();
    assert!(
        !device
            .requests()
            .iter()
            .any(|(path, _)| path == "/elsewhere"),
        "the redirect was followed"
    );
}

/// Coordinator's review of PR 342: a grant narrower than what was asked is named, so the sheet
/// can say private repositories are out of reach.
#[tokio::test]
async fn a_narrower_grant_is_named() {
    let device = FakeDevice::start(vec![]).await;
    let github = github(&device, None);
    let repo = vec!["repo".to_owned()];
    assert_eq!(setup::not_granted(&github, &repo, "public_repo"), ["repo"]);
    assert!(setup::not_granted(&github, &repo, "repo").is_empty());
    let public = vec!["public_repo".to_owned()];
    assert!(setup::not_granted(&github, &public, "repo,gist").is_empty());
    assert!(setup::not_granted(&github, &public, "public_repo").is_empty());
}
