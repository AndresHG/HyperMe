//! Slice 2 of specs/382-linear: a sign-in whose endpoints are discovered (RFC 9728, RFC 8414),
//! with dynamic client registration (RFC 7591), `resource` (RFC 8707) and `iss` (RFC 9207),
//! against the local fake OAuth server. Tests cite the acceptance criteria in
//! `specs/382-linear/spec.md`. No test calls Linear or needs a key.

mod fake_oauth;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use fake_oauth::{FakeOAuth, Iss};
use hyperme_core::connector_setup::consent_scopes;
use hyperme_core::registry::Registry;
use hyperme_core::secrets::{SecretError, SecretStore};
use hyperme_providers::mcp::AccountAuth;
use hyperme_providers::oauth::discovery::{self, DiscoveredServer};
use hyperme_providers::oauth::{Browser, OAuthError};
use reqwest::Url;

const ACCOUNT: &str = "linear:work";
const BOTH: &[&str] = &["read", "write"];

/// A store that keeps every item, so a test can list what was written where.
#[derive(Debug, Default)]
struct Keychain {
    items: Mutex<BTreeMap<String, String>>,
}

impl Keychain {
    fn items(&self) -> BTreeMap<String, String> {
        self.items.lock().unwrap().clone()
    }
}

impl SecretStore for Keychain {
    fn get(&self, item: &str) -> Result<Option<String>, SecretError> {
        Ok(self.items.lock().unwrap().get(item).cloned())
    }

    fn set(&self, item: &str, value: &str) -> Result<(), SecretError> {
        self.items
            .lock()
            .unwrap()
            .insert(item.to_owned(), value.to_owned());
        Ok(())
    }

    fn delete(&self, item: &str) -> Result<(), SecretError> {
        self.items.lock().unwrap().remove(item);
        Ok(())
    }
}

type Opened = Arc<Mutex<Vec<String>>>;

/// The user clicks "Allow": the request follows the fake's redirect to the loopback listener.
#[derive(Debug, Default)]
struct AllowingBrowser {
    opened: Opened,
}

impl Browser for AllowingBrowser {
    fn open(&self, url: &str) -> Result<(), String> {
        self.opened.lock().unwrap().push(url.to_owned());
        let url = url.to_owned();
        tokio::spawn(async move {
            let _ = reqwest::get(url).await;
        });
        Ok(())
    }
}

fn server(fake: &FakeOAuth) -> DiscoveredServer {
    DiscoveredServer {
        url: fake.mcp_url(),
        issuer: fake.issuer(),
    }
}

async fn fake() -> FakeOAuth {
    let fake = FakeOAuth::start().await;
    fake.require_registered_clients();
    fake
}

fn query(url: &str, name: &str) -> Option<String> {
    Url::parse(url)
        .unwrap()
        .query_pairs()
        .find(|(k, _)| k == name)
        .map(|(_, v)| v.into_owned())
}

async fn sign_in(
    fake: &FakeOAuth,
    browser: &AllowingBrowser,
    store: &Keychain,
    scopes: &[&str],
) -> Result<discovery::DiscoveredSignIn, OAuthError> {
    discovery::sign_in(
        &server(fake),
        browser,
        store,
        ACCOUNT,
        scopes,
        Duration::from_secs(10),
    )
    .await
}

/// AC-3: one `401` with `resource_metadata`, the two metadata documents, one registration as a
/// public native client, the consent URL with `resource`, S256 and the registered client id,
/// the code exchange with `resource`; the refresh token and the client in the Keychain, and
/// nothing else stored.
#[tokio::test]
async fn ac3_sign_in_discovers_registers_once_and_keeps_token_and_client_in_the_keychain() {
    let fake = fake().await;
    let (browser, store) = (AllowingBrowser::default(), Keychain::default());

    let done = sign_in(&fake, &browser, &store, BOTH).await.unwrap();
    assert!(done.registered);
    assert!(done.signed.access.is_fresh());

    assert_eq!(
        fake.discovery_hits(),
        [
            "POST /mcp",
            "GET /.well-known/oauth-protected-resource/mcp",
            "GET /.well-known/oauth-authorization-server",
        ]
    );
    let registrations = fake.registrations();
    assert_eq!(registrations.len(), 1);
    let registration = &registrations[0];
    assert_eq!(registration["client_name"], "HyperMe");
    assert_eq!(
        registration["redirect_uris"],
        serde_json::json!(["http://127.0.0.1/"])
    );
    assert_eq!(registration["token_endpoint_auth_method"], "none");
    assert_eq!(registration["application_type"], "native");
    assert_eq!(
        registration["grant_types"],
        serde_json::json!(["authorization_code", "refresh_token"])
    );

    let opened = browser.opened.lock().unwrap().clone();
    assert_eq!(opened.len(), 1);
    let consent = &opened[0];
    assert!(consent.starts_with(&format!("{}/authorize?", fake.issuer())));
    assert_eq!(query(consent, "resource"), Some(fake.mcp_url()));
    assert_eq!(
        query(consent, "code_challenge_method").as_deref(),
        Some("S256")
    );
    assert_eq!(query(consent, "scope").as_deref(), Some("read write"));
    let client_id = query(consent, "client_id").unwrap();
    assert!(client_id.starts_with("fake-registered-client-"));
    let redirect = query(consent, "redirect_uri").unwrap();
    assert!(redirect.starts_with("http://127.0.0.1:"));

    let requests = fake.token_requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0]["grant_type"], "authorization_code");
    assert_eq!(requests[0]["resource"], fake.mcp_url());
    assert_eq!(requests[0]["client_id"], client_id);
    assert!(!requests[0].contains_key("client_secret"));

    let refresh = fake.issued_refresh_tokens()[0].clone();
    let items = store.items();
    assert_eq!(
        items.keys().collect::<Vec<_>>(),
        ["linear:work", "linear:work#client"]
    );
    assert_eq!(items["linear:work"], refresh);
    let kept: serde_json::Value = serde_json::from_str(&items["linear:work#client"]).unwrap();
    assert_eq!(kept["client_id"], client_id);
    assert_eq!(kept["issuer"], fake.issuer());
    assert!(kept["client_secret"].is_null());
    assert!(kept["registered_at"].as_u64().unwrap() > 0);
    assert_eq!(discovery::client_item(ACCOUNT), "linear:work#client");
}

/// AC-3, R-7: with fake tokens of known text, no token, code, verifier or client id appears in
/// the `Debug` output of anything the sign-in returns, nor in the `Debug` or `Display` of any
/// error of the flow, even when the server echoes what it was sent in its error bodies.
#[tokio::test]
async fn ac3_no_token_or_client_id_shows_in_debug_output_or_errors() {
    let fake = fake().await;
    let (browser, store) = (AllowingBrowser::default(), Keychain::default());
    let done = sign_in(&fake, &browser, &store, BOTH).await.unwrap();
    let client = discovery::client_for(&store, ACCOUNT, &fake.issuer()).unwrap();
    let kept = discovery::load_client(&store, ACCOUNT, &fake.issuer())
        .unwrap()
        .unwrap();
    let mut shown = format!("{done:?} {client:?} {kept:?}");
    let mut show = |error: OAuthError| shown.push_str(&format!(" {error:?} {error}"));

    // A refused client at refresh, whose error body echoes the client id and refresh token.
    fake.forget_clients();
    show(client.refresh(&store, ACCOUNT).await.unwrap_err());
    // A new registration, then a refused refresh token.
    sign_in(&fake, &browser, &store, BOTH).await.unwrap();
    fake.revoke_all_refresh_tokens();
    let client = discovery::client_for(&store, ACCOUNT, &fake.issuer()).unwrap();
    show(client.refresh(&store, ACCOUNT).await.unwrap_err());
    // A refused client at the code exchange, echoing the code and the verifier.
    fake.refuse_exchange(true);
    show(sign_in(&fake, &browser, &store, BOTH).await.unwrap_err());
    fake.refuse_exchange(false);
    // A kept client whose probe is refused, echoing the client id: it registers anew.
    sign_in(&fake, &browser, &store, BOTH).await.unwrap();
    fake.forget_clients();
    sign_in(&fake, &browser, &store, BOTH).await.unwrap();
    // A redirect from another server.
    fake.set_iss(Iss::Other);
    show(sign_in(&fake, &browser, &store, BOTH).await.unwrap_err());
    // A refused registration echoing the request, and a failed check.
    fake.refuse_registration();
    store.delete(&discovery::client_item(ACCOUNT)).unwrap();
    show(sign_in(&fake, &browser, &store, BOTH).await.unwrap_err());
    fake.drop_s256();
    show(sign_in(&fake, &browser, &store, BOTH).await.unwrap_err());

    let mut secrets = fake.issued_refresh_tokens();
    secrets.extend(fake.issued_access_tokens());
    for request in fake.token_requests() {
        for key in ["client_id", "code", "code_verifier", "refresh_token"] {
            secrets.extend(request.get(key).cloned());
        }
    }
    for query in fake.authorize_queries() {
        secrets.extend(query.get("client_id").cloned());
    }
    assert!(
        secrets
            .iter()
            .any(|s| s.starts_with("fake-registered-client-"))
    );
    assert!(secrets.iter().any(|s| s.starts_with("fake-code-")));
    for secret in secrets.iter().filter(|s| !s.is_empty()) {
        assert!(!shown.contains(secret.as_str()), "{secret} leaked: {shown}");
    }
}

/// R-5: the next sign-in on the same Mac reuses the registration, on a new loopback port.
#[tokio::test]
async fn r5_a_second_sign_in_reuses_the_registration() {
    let fake = fake().await;
    let (browser, store) = (AllowingBrowser::default(), Keychain::default());
    sign_in(&fake, &browser, &store, BOTH).await.unwrap();
    let again = sign_in(&fake, &browser, &store, BOTH).await.unwrap();

    assert!(!again.registered);
    assert_eq!(fake.registrations().len(), 1);
    let opened = browser.opened.lock().unwrap().clone();
    assert_eq!(opened.len(), 2);
    assert_eq!(
        query(&opened[0], "client_id"),
        query(&opened[1], "client_id")
    );
    assert_ne!(
        query(&opened[0], "redirect_uri"),
        query(&opened[1], "redirect_uri")
    );
    assert_eq!(
        store.get(ACCOUNT).unwrap().as_deref(),
        fake.issued_refresh_tokens().last().map(String::as_str)
    );
}

/// R-3: a `401` with no `resource_metadata` falls back to the well-known path under the
/// server URL.
#[tokio::test]
async fn r3_without_a_link_in_the_challenge_the_well_known_path_is_used() {
    let fake = fake().await;
    fake.drop_challenge_link();
    let (browser, store) = (AllowingBrowser::default(), Keychain::default());
    sign_in(&fake, &browser, &store, BOTH).await.unwrap();
    assert_eq!(
        fake.discovery_hits(),
        [
            "POST /mcp",
            "GET /.well-known/oauth-protected-resource/mcp",
            "GET /.well-known/oauth-authorization-server",
        ]
    );
}

/// Runs a sign-in that must stop at a discovery check: no browser, no registration, no token
/// request, and the error says the details look wrong.
async fn stops_before_the_browser(fake: &FakeOAuth) {
    let (browser, store) = (AllowingBrowser::default(), Keychain::default());
    let error = sign_in(fake, &browser, &store, BOTH).await.unwrap_err();
    assert!(
        matches!(error, OAuthError::Discovery(_)),
        "expected a discovery error, got {error:?}"
    );
    assert!(error.to_string().contains("sign-in details look wrong"));
    assert!(browser.opened.lock().unwrap().is_empty());
    assert!(fake.registrations().is_empty());
    assert!(fake.token_requests().is_empty());
    assert!(store.items().is_empty());
}

/// AC-4: the `resource_metadata` link on another host.
#[tokio::test]
async fn ac4_a_resource_metadata_link_on_another_host_stops_the_sign_in() {
    let fake = fake().await;
    fake.set_resource_metadata_link(
        "https://evil.example/.well-known/oauth-protected-resource/mcp",
    );
    stops_before_the_browser(&fake).await;
    assert_eq!(fake.discovery_hits(), ["POST /mcp"]);
}

/// AC-4: the resource metadata names another resource than the server URL.
#[tokio::test]
async fn ac4_a_resource_that_is_not_the_server_url_stops_the_sign_in() {
    let fake = fake().await;
    fake.set_resource("https://other.example/mcp");
    stops_before_the_browser(&fake).await;
}

/// AC-4: the issuer differs from the pinned one, in the resource metadata or in the
/// authorization server metadata.
#[tokio::test]
async fn ac4_an_issuer_other_than_the_pinned_one_stops_the_sign_in() {
    let fake = fake().await;
    fake.set_authorization_servers(&["https://other.example"]);
    stops_before_the_browser(&fake).await;

    let fake = self::fake().await;
    fake.set_issuer("https://other.example");
    stops_before_the_browser(&fake).await;
}

/// AC-4: an endpoint on another host, or on plain `http://` off the issuer's origin.
#[tokio::test]
async fn ac4_an_endpoint_off_the_issuers_host_stops_the_sign_in() {
    let fake = fake().await;
    fake.set_token_endpoint("https://evil.example/token");
    stops_before_the_browser(&fake).await;

    let fake = self::fake().await;
    let port = Url::parse(&fake.issuer()).unwrap().port().unwrap();
    fake.set_token_endpoint(&format!("http://localhost:{port}/token"));
    stops_before_the_browser(&fake).await;
}

/// AC-4: S256 missing from `code_challenge_methods_supported`.
#[tokio::test]
async fn ac4_no_s256_stops_the_sign_in() {
    let fake = fake().await;
    fake.drop_s256();
    stops_before_the_browser(&fake).await;
}

/// AC-4, R-6: a redirect without `iss`, or with another server's, exchanges no code.
#[tokio::test]
async fn ac4_a_missing_or_different_iss_exchanges_no_code() {
    for iss in [Iss::Missing, Iss::Other] {
        let fake = fake().await;
        fake.set_iss(iss);
        let (browser, store) = (AllowingBrowser::default(), Keychain::default());
        let error = sign_in(&fake, &browser, &store, BOTH).await.unwrap_err();
        assert!(matches!(error, OAuthError::IssuerMismatch), "{error:?}");
        assert_eq!(browser.opened.lock().unwrap().len(), 1);
        assert!(fake.token_requests().is_empty());
        assert_eq!(store.get(ACCOUNT).unwrap(), None);
    }
}

/// AC-5: an expired access token is refreshed without a prompt, with `resource`, by the
/// client rebuilt from the Keychain (as the app does after a restart).
#[tokio::test]
async fn ac5_an_expired_access_token_is_refreshed_without_a_prompt() {
    let fake = fake().await;
    fake.set_access_ttl(0);
    let (browser, store) = (AllowingBrowser::default(), Keychain::default());
    let done = sign_in(&fake, &browser, &store, BOTH).await.unwrap();
    assert!(!done.signed.access.is_fresh());

    let client = Arc::new(discovery::client_for(&store, ACCOUNT, &fake.issuer()).unwrap());
    let auth = AccountAuth::new(client, Arc::new(store), ACCOUNT);
    let token = auth.token().await.unwrap();

    assert!(
        fake.issued_access_tokens()
            .contains(&token.secret().to_owned())
    );
    let refresh = fake.token_requests().pop().unwrap();
    assert_eq!(refresh["grant_type"], "refresh_token");
    assert_eq!(refresh["resource"], fake.mcp_url());
    assert_eq!(browser.opened.lock().unwrap().len(), 1);
    assert_eq!(fake.registrations().len(), 1);
}

/// AC-5: a refused refresh token shows "Sign in again" and registers nothing; the sign-in
/// after it opens the browser and reuses the client.
#[tokio::test]
async fn ac5_a_refused_refresh_token_signs_in_again_with_the_same_client() {
    let fake = fake().await;
    let (browser, store) = (AllowingBrowser::default(), Keychain::default());
    sign_in(&fake, &browser, &store, BOTH).await.unwrap();
    fake.revoke_all_refresh_tokens();

    let client = discovery::client_for(&store, ACCOUNT, &fake.issuer()).unwrap();
    let error = client.refresh(&store, ACCOUNT).await.unwrap_err();
    assert!(matches!(error, OAuthError::SignInAgain), "{error:?}");
    assert_eq!(fake.registrations().len(), 1);
    assert!(
        store
            .get(&discovery::client_item(ACCOUNT))
            .unwrap()
            .is_some()
    );

    let again = sign_in(&fake, &browser, &store, BOTH).await.unwrap();
    assert!(!again.registered);
    assert_eq!(fake.registrations().len(), 1);
    assert_eq!(browser.opened.lock().unwrap().len(), 2);
}

/// AC-5, R-5: `invalid_client` on a refresh shows "Sign in again" and registers nothing; the
/// sign-in after it registers once and asks for consent in the browser.
#[tokio::test]
async fn ac5_a_refused_client_signs_in_again_and_that_sign_in_registers_anew() {
    let fake = fake().await;
    let (browser, store) = (AllowingBrowser::default(), Keychain::default());
    sign_in(&fake, &browser, &store, BOTH).await.unwrap();
    fake.forget_clients();

    let client = Arc::new(discovery::client_for(&store, ACCOUNT, &fake.issuer()).unwrap());
    let store = Arc::new(store);
    let auth = AccountAuth::new(client.clone(), store.clone(), ACCOUNT);
    let error = client.refresh(&*store, ACCOUNT).await.unwrap_err();
    assert!(matches!(error, OAuthError::SignInAgain), "{error:?}");
    // The account's servers see the same through their token source.
    let error = auth.token().await.unwrap_err();
    assert!(matches!(error, OAuthError::SignInAgain), "{error:?}");
    assert_eq!(fake.registrations().len(), 1);
    assert_eq!(browser.opened.lock().unwrap().len(), 1);
    assert!(
        store
            .get(&discovery::client_item(ACCOUNT))
            .unwrap()
            .is_none()
    );

    let again = sign_in(&fake, &browser, &store, BOTH).await.unwrap();
    assert!(again.registered);
    assert_eq!(fake.registrations().len(), 2);
    assert_eq!(browser.opened.lock().unwrap().len(), 2);
    assert!(again.client.refresh(&*store, ACCOUNT).await.is_ok());
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("discovered_oauth")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// AC-6 (consent half), R-9: the setup sheet's write switch decides the scopes. Off, the
/// consent URL asks for `read` only; on, for `read write`. The scopes come from a preset
/// shaped like Linear's (`scopes = ["read"]`, `optional_scopes = { write = ["write"] }`).
#[tokio::test]
async fn ac6_with_the_write_switch_off_the_consent_url_asks_for_read_only() {
    let fake = fake().await;
    let dir = temp_dir("write-switch");
    std::fs::write(
        dir.join("tracker.toml"),
        r#"
id = "tracker"
name = "Tracker"
kind = "oauth-mcp"
auth_url = "https://tracker.example/authorize"
token_url = "https://tracker.example/token"
tools_verified = false

[[servers]]
id = "tracker"
label = "Your issues"
url = "https://tracker.example/mcp"
scopes = ["read"]
optional_scopes = { write = ["write"] }
optional_labels = { write = "Create issues, and close them when you tick them done" }
"#,
    )
    .unwrap();
    let registry = Registry::load(Some(&dir), &[]).unwrap();
    let connector = registry.get("tracker").unwrap();

    for (features, asked) in [
        (vec!["tracker".to_owned()], "read"),
        (
            vec!["tracker".to_owned(), "tracker.write".to_owned()],
            "read write",
        ),
    ] {
        let scopes = consent_scopes(connector, &features).unwrap();
        let scopes: Vec<&str> = scopes.iter().map(String::as_str).collect();
        let (browser, store) = (AllowingBrowser::default(), Keychain::default());
        sign_in(&fake, &browser, &store, &scopes).await.unwrap();
        let consent = browser.opened.lock().unwrap()[0].clone();
        assert_eq!(query(&consent, "scope").as_deref(), Some(asked));
    }
}

/// AC-7: Disconnect revokes at the revocation endpoint from the metadata once and removes both
/// Keychain items.
#[tokio::test]
async fn ac7_disconnect_revokes_once_and_removes_both_items() {
    let fake = fake().await;
    let (browser, store) = (AllowingBrowser::default(), Keychain::default());
    sign_in(&fake, &browser, &store, BOTH).await.unwrap();
    let refresh = store.get(ACCOUNT).unwrap().unwrap();

    discovery::disconnect(&store, ACCOUNT, &fake.issuer())
        .await
        .unwrap();

    assert_eq!(fake.revoked(), [refresh]);
    assert!(store.items().is_empty());
}

/// AC-7: with the revocation endpoint down, both items are still removed and the error says
/// access may still be listed.
#[tokio::test]
async fn ac7_with_the_endpoint_down_the_items_are_still_removed() {
    let fake = fake().await;
    let (browser, store) = (AllowingBrowser::default(), Keychain::default());
    sign_in(&fake, &browser, &store, BOTH).await.unwrap();
    fake.set_revoke_down(true);

    let error = discovery::disconnect(&store, ACCOUNT, &fake.issuer())
        .await
        .unwrap_err();

    assert_eq!(fake.revoked().len(), 1);
    assert!(store.items().is_empty());
    assert!(
        matches!(error, OAuthError::Provider { status: 503, .. }),
        "{error:?}"
    );
}

/// AC-7: disconnecting an account that never finished signing in removes what is there and
/// calls nothing.
#[tokio::test]
async fn ac7_disconnect_without_a_token_calls_nothing() {
    let fake = fake().await;
    let store = Keychain::default();
    discovery::disconnect(&store, ACCOUNT, &fake.issuer())
        .await
        .unwrap();
    assert!(fake.revoked().is_empty());
}

/// R-5 (review I-1): a kept client the server no longer knows, refused at the consent page
/// with `error=invalid_client`, is forgotten, so the sign-in after it registers anew instead of
/// failing the same way every time.
#[tokio::test]
async fn r5_a_client_refused_at_consent_is_forgotten_and_the_next_sign_in_registers() {
    // The token endpoint still takes the forgotten client, so the probe before reuse passes and
    // only the consent page refuses it.
    let fake = FakeOAuth::start().await;
    fake.check_client_at_authorize();
    let (browser, store) = (AllowingBrowser::default(), Keychain::default());
    sign_in(&fake, &browser, &store, BOTH).await.unwrap();
    fake.forget_clients();

    let error = sign_in(&fake, &browser, &store, BOTH).await.unwrap_err();
    assert!(matches!(error, OAuthError::SignInAgain), "{error:?}");
    assert!(
        store
            .get(&discovery::client_item(ACCOUNT))
            .unwrap()
            .is_none()
    );
    let exchanges = fake
        .token_requests()
        .iter()
        .filter(|r| r.get("code").is_some_and(|c| c.starts_with("fake-code-")))
        .count();
    assert_eq!(exchanges, 1);

    let again = sign_in(&fake, &browser, &store, BOTH).await.unwrap();
    assert!(again.registered);
    assert_eq!(fake.registrations().len(), 2);
}

/// R-5 (review I-4): a client refused at the code exchange asks for a new sign-in, which
/// registers, rather than blaming a client id the user never entered.
#[tokio::test]
async fn r5_a_client_refused_at_the_exchange_asks_to_sign_in_again() {
    let fake = fake().await;
    let (browser, store) = (AllowingBrowser::default(), Keychain::default());
    sign_in(&fake, &browser, &store, BOTH).await.unwrap();
    fake.refuse_exchange(true);

    let error = sign_in(&fake, &browser, &store, BOTH).await.unwrap_err();
    assert!(matches!(error, OAuthError::SignInAgain), "{error:?}");
    assert!(
        store
            .get(&discovery::client_item(ACCOUNT))
            .unwrap()
            .is_none()
    );
    fake.refuse_exchange(false);
    assert!(
        sign_in(&fake, &browser, &store, BOTH)
            .await
            .unwrap()
            .registered
    );
}

/// R-5 (review I-2): a client object left from before a new sign-in, refused by the server,
/// does not remove the newer registration.
#[tokio::test]
async fn r5_an_old_refused_client_does_not_remove_a_newer_registration() {
    let fake = fake().await;
    let (browser, store) = (AllowingBrowser::default(), Keychain::default());
    sign_in(&fake, &browser, &store, BOTH).await.unwrap();
    let old = discovery::client_for(&store, ACCOUNT, &fake.issuer()).unwrap();
    fake.forget_clients();
    assert!(matches!(
        old.refresh(&store, ACCOUNT).await,
        Err(OAuthError::SignInAgain)
    ));
    let new = sign_in(&fake, &browser, &store, BOTH).await.unwrap();
    assert!(new.registered);
    let kept = store.get(&discovery::client_item(ACCOUNT)).unwrap();

    assert!(matches!(
        old.refresh(&store, ACCOUNT).await,
        Err(OAuthError::SignInAgain)
    ));
    assert_eq!(store.get(&discovery::client_item(ACCOUNT)).unwrap(), kept);
    assert!(
        discovery::client_for(&store, ACCOUNT, &fake.issuer())
            .unwrap()
            .refresh(&store, ACCOUNT)
            .await
            .is_ok()
    );
}

/// R-5, AC-5 (review I-3): after a refused client, the account rebuilt from the Keychain (as
/// after a restart) still says "Sign in again"; with nothing stored it is not signed in.
#[tokio::test]
async fn ac5_after_a_refused_client_the_rebuilt_account_says_sign_in_again() {
    let fake = fake().await;
    let (browser, store) = (AllowingBrowser::default(), Keychain::default());
    assert!(matches!(
        discovery::client_for(&store, ACCOUNT, &fake.issuer()),
        Err(OAuthError::NotSignedIn)
    ));
    sign_in(&fake, &browser, &store, BOTH).await.unwrap();
    fake.forget_clients();
    let client = discovery::client_for(&store, ACCOUNT, &fake.issuer()).unwrap();
    assert!(client.refresh(&store, ACCOUNT).await.is_err());

    assert!(matches!(
        discovery::client_for(&store, ACCOUNT, &fake.issuer()),
        Err(OAuthError::SignInAgain)
    ));
}

/// AC-7 (reviews): with a refresh token but no usable client (an unreadable item), both items
/// are removed, nothing is called, and the error says access may still be listed.
#[tokio::test]
async fn ac7_without_a_usable_client_disconnect_removes_both_and_says_it_could_not_revoke() {
    let fake = fake().await;
    let (browser, store) = (AllowingBrowser::default(), Keychain::default());
    sign_in(&fake, &browser, &store, BOTH).await.unwrap();
    store
        .set(&discovery::client_item(ACCOUNT), "not json")
        .unwrap();

    let error = discovery::disconnect(&store, ACCOUNT, &fake.issuer())
        .await
        .unwrap_err();

    assert!(matches!(error, OAuthError::NotRevoked), "{error:?}");
    assert!(error.to_string().contains("may still"));
    assert!(fake.revoked().is_empty());
    assert!(store.items().is_empty());
}

/// R-3 (review N-5): a relative `resource_metadata` link is read against the server URL.
#[tokio::test]
async fn r3_a_relative_resource_metadata_link_is_resolved_against_the_server() {
    let fake = fake().await;
    fake.set_resource_metadata_link("/.well-known/oauth-protected-resource/mcp");
    let (browser, store) = (AllowingBrowser::default(), Keychain::default());
    sign_in(&fake, &browser, &store, BOTH).await.unwrap();
}

/// R-5 (coordinator review): a kept client the server forgot, whose consent page would show its
/// own error and never redirect, is found out before the browser opens: the probe at the token
/// endpoint gets `invalid_client`, so the sign-in registers anew and the consent URL carries the
/// new client.
#[tokio::test]
async fn r5_a_forgotten_kept_client_is_found_before_the_browser_and_registered_anew() {
    let fake = fake().await;
    fake.strand_unknown_client_at_authorize();
    let (browser, store) = (AllowingBrowser::default(), Keychain::default());
    sign_in(&fake, &browser, &store, BOTH).await.unwrap();
    fake.forget_clients();

    let again = sign_in(&fake, &browser, &store, BOTH).await.unwrap();

    assert!(again.registered);
    assert_eq!(fake.registrations().len(), 2);
    let opened = browser.opened.lock().unwrap().clone();
    assert_eq!(opened.len(), 2);
    let new_client = query(&opened[1], "client_id").unwrap();
    assert_ne!(query(&opened[0], "client_id").unwrap(), new_client);
    let kept: serde_json::Value = serde_json::from_str(
        &store
            .get(&discovery::client_item(ACCOUNT))
            .unwrap()
            .unwrap(),
    )
    .unwrap();
    assert_eq!(kept["client_id"], new_client);
    // The probe carried `resource` too.
    let probe = fake
        .token_requests()
        .into_iter()
        .find(|r| r.get("code").map(String::as_str) == Some("hyperme-client-check"))
        .unwrap();
    assert_eq!(probe["resource"], fake.mcp_url());
}

/// R-7 (coordinator review): an account label with `#` could reach another account's
/// `#client` item, so it is refused before anything is read, written or sent.
#[tokio::test]
async fn r7_an_account_with_a_hash_is_refused() {
    let fake = fake().await;
    let (browser, store) = (AllowingBrowser::default(), Keychain::default());
    let error = discovery::sign_in(
        &server(&fake),
        &browser,
        &store,
        "linear:a#client",
        BOTH,
        Duration::from_secs(10),
    )
    .await
    .unwrap_err();
    assert!(matches!(error, OAuthError::Config(_)), "{error:?}");
    assert!(fake.discovery_hits().is_empty());
    assert!(browser.opened.lock().unwrap().is_empty());
    assert!(matches!(
        discovery::client_for(&store, "linear:a#client", &fake.issuer()),
        Err(OAuthError::Config(_))
    ));
    assert!(matches!(
        discovery::disconnect(&store, "linear:a#client", &fake.issuer()).await,
        Err(OAuthError::Config(_))
    ));
    assert!(store.items().is_empty());
}
