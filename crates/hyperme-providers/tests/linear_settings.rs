//! Spec 382 slice 4: the provider side of Settings → Connectors → Linear, against the local fake
//! OAuth server. The sheet's sign-in takes its server and pinned issuer from the preset and its
//! scopes from the write switch (R-3, R-9, AC-6 sheet half); the account's servers get their
//! token from the kept client after a restart (R-7, R-8); Disconnect revokes, removes both
//! Keychain items and the account's data (R-10). No test calls Linear or needs a key.

mod fake_oauth;

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use fake_oauth::FakeOAuth;
use hyperme_core::connectors::{MemoryRequestLog, RequestLog};
use hyperme_core::registry::{Auth, Connector, Registry, Transport};
use hyperme_core::secrets::{SecretError, SecretStore};
use hyperme_providers::oauth::Browser;
use hyperme_providers::setup;
use reqwest::Url;

#[derive(Debug, Default)]
struct Keychain {
    items: Mutex<BTreeMap<String, String>>,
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

#[derive(Debug, Default)]
struct AllowingBrowser {
    opened: Arc<Mutex<Vec<String>>>,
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

/// The built-in Linear preset, pointed at the fake: its server URL and pinned issuer.
fn linear(fake: &FakeOAuth) -> Connector {
    let mut linear = Registry::load(None, &[])
        .unwrap()
        .with_v0_3(true)
        .get("linear")
        .cloned()
        .unwrap();
    linear.auth = Auth::Discovered {
        issuer: fake.issuer(),
    };
    linear.servers[0].transport = Transport::Http(fake.mcp_url());
    linear
}

fn scope_asked(browser: &AllowingBrowser) -> String {
    let consent = browser.opened.lock().unwrap().last().cloned().unwrap();
    Url::parse(&consent)
        .unwrap()
        .query_pairs()
        .find(|(k, _)| k == "scope")
        .map(|(_, v)| v.into_owned())
        .unwrap()
}

/// R-3, R-9, AC-6 (sheet half): "Sign in with Linear" finds the server and the pinned issuer in
/// the preset; the write switch off asks for `read` only, on for `read write`.
#[tokio::test]
async fn the_sheet_signs_in_with_the_write_switch_scopes() {
    let fake = FakeOAuth::start().await;
    fake.require_registered_clients();
    let linear = linear(&fake);
    for (features, asked) in [
        (vec!["linear".to_owned()], "read"),
        (
            vec!["linear".to_owned(), "linear.write".to_owned()],
            "read write",
        ),
    ] {
        let (browser, store) = (AllowingBrowser::default(), Keychain::default());
        setup::sign_in_discovered(
            &linear,
            &browser,
            &store,
            "work",
            &features,
            Duration::from_secs(10),
        )
        .await
        .unwrap();
        assert_eq!(scope_asked(&browser), asked);
        let items: Vec<String> = store.items.lock().unwrap().keys().cloned().collect();
        assert_eq!(items, ["linear:work", "linear:work#client"]);
    }
    // The switches still need the server on.
    let (browser, store) = (AllowingBrowser::default(), Keychain::default());
    let none = setup::sign_in_discovered(
        &linear,
        &browser,
        &store,
        "work",
        &[],
        Duration::from_secs(1),
    );
    assert!(none.await.is_err());
    assert!(browser.opened.lock().unwrap().is_empty());
}

/// R-7, R-8: after a restart the account's servers get a token from the kept client alone (a
/// refresh, no discovery and no browser); with no sign-in the account is not signed in.
#[tokio::test]
async fn the_account_gets_its_token_from_the_kept_client() {
    let fake = FakeOAuth::start().await;
    fake.require_registered_clients();
    let linear = linear(&fake);
    let (browser, store) = (AllowingBrowser::default(), Arc::new(Keychain::default()));
    assert!(setup::account_auth(&linear, store.clone(), "linear:work").is_err());

    setup::sign_in_discovered(
        &linear,
        &browser,
        &*store,
        "work",
        &["linear".to_owned()],
        Duration::from_secs(10),
    )
    .await
    .unwrap();
    let auth = setup::account_auth(&linear, store, "linear:work").unwrap();
    let token = auth.token().await.unwrap();
    assert!(
        fake.issued_access_tokens()
            .contains(&token.secret().to_owned())
    );
    assert_eq!(
        fake.token_requests().pop().unwrap()["grant_type"],
        "refresh_token"
    );
    assert_eq!(browser.opened.lock().unwrap().len(), 1);
}

/// R-10: Disconnect revokes once, removes both Keychain items and the account's data; with the
/// revocation endpoint down the items and data still go, and the error says so.
#[tokio::test]
async fn disconnect_removes_the_items_and_the_data() {
    for down in [false, true] {
        let fake = FakeOAuth::start().await;
        fake.require_registered_clients();
        let linear = linear(&fake);
        let (browser, store) = (AllowingBrowser::default(), Keychain::default());
        setup::sign_in_discovered(
            &linear,
            &browser,
            &store,
            "work",
            &["linear".to_owned()],
            Duration::from_secs(10),
        )
        .await
        .unwrap();
        let data = MemoryRequestLog::default();
        let today = time::UtcDateTime::now().date();
        data.record("linear:work", today, "linear", 1).unwrap();
        if down {
            fake.set_revoke_down(true);
        }
        let done = setup::disconnect_discovered(&linear, &store, &data, "linear:work").await;
        assert_eq!(done.is_err(), down);
        assert!(store.items.lock().unwrap().is_empty());
        assert_eq!(data.usage("linear:work", today, "linear").unwrap().calls, 0);
    }
}
