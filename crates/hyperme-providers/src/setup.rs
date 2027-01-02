//! The network side of a connector's setup sheet (specs/97-google-connectors, slice 6): the
//! user's own OAuth client in the keychain (G-1), checking it, signing an account in with only
//! the scopes switched on (R-14, AC-7), refusing a client left in "Testing" (R-10a, AC-4a),
//! and Disconnect (R-12, AC-6). Nothing here is Google code; the preset says what to ask for.

use std::fmt;
use std::time::Duration;

use hyperme_core::connector_setup::{consent_scopes, in_testing};
use hyperme_core::connectors::AccountData;
use std::sync::Arc;

use hyperme_core::registry::{Auth, Connector, DeviceEndpoints, Transport};
use hyperme_core::secrets::{MemorySecretStore, SecretStore};
use serde_json::{Value, json};

use crate::device::{DeviceClient, DeviceToken};
use crate::mcp::{AccountAuth, ConnectorError, RemoteServer};
use crate::oauth::discovery::{self, DiscoveredServer};
use crate::oauth::{Browser, OAuthClient, OAuthConfig, OAuthError, SignedIn};

/// Why setting up or disconnecting failed. Never carries a token or a secret.
#[derive(Debug)]
pub enum SetupError {
    /// The switches ask for nothing, or for something the connector does not offer.
    Scopes(String),
    /// The connector signs in some other way than OAuth.
    NotOAuth,
    /// No client ID is saved for the connector yet.
    NoClient,
    /// The client's project is in "Testing", so its sign-ins end after 7 days (R-10a). The
    /// sign-in was undone; `fix_url` is where the user sets it to "In production".
    ClientInTesting {
        fix_url: Option<String>,
    },
    Auth(OAuthError),
    /// The server refused a pasted token; it was not kept (#339, AC-7).
    TokenRefused,
    /// The token works but the server could not be checked.
    Check(String),
    /// The account's cached data could not be deleted.
    Data(String),
}

impl fmt::Display for SetupError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SetupError::Scopes(reason) => write!(f, "{reason}"),
            SetupError::NotOAuth => write!(f, "this connector does not sign in with OAuth"),
            SetupError::NoClient => write!(f, "save your client ID first"),
            SetupError::ClientInTesting { .. } => write!(
                f,
                "your project is in Testing, so Google would sign you out every 7 days: set it \
                 to In production, then sign in again"
            ),
            SetupError::Auth(error) => write!(f, "{error}"),
            SetupError::TokenRefused => write!(
                f,
                "GitHub did not take this token; check it can read issues, then paste it again"
            ),
            SetupError::Check(reason) => write!(f, "could not check the token: {reason}"),
            SetupError::Data(reason) => write!(f, "could not delete the account's data: {reason}"),
        }
    }
}

impl std::error::Error for SetupError {}

impl From<OAuthError> for SetupError {
    fn from(error: OAuthError) -> Self {
        SetupError::Auth(error)
    }
}

/// The user's own OAuth client for a connector (G-1). `Debug` never shows the secret.
#[derive(Clone, PartialEq, Eq)]
pub struct ClientCredentials {
    pub client_id: String,
    pub client_secret: Option<String>,
}

impl fmt::Debug for ClientCredentials {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ClientCredentials")
            .field("client_id", &self.client_id)
            .field(
                "client_secret",
                &self.client_secret.as_ref().map(|_| "<hidden>"),
            )
            .finish()
    }
}

/// The keychain account that holds a connector's client: `google-client`.
pub fn client_item(connector: &str) -> String {
    format!("{connector}-client")
}

/// Saves the client in the keychain, as one item.
pub fn save_client(
    store: &dyn SecretStore,
    connector: &str,
    client: &ClientCredentials,
) -> Result<(), SetupError> {
    let client_id = client.client_id.trim();
    if client_id.is_empty() {
        return Err(SetupError::NoClient);
    }
    let secret = client
        .client_secret
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let value = json!({ "client_id": client_id, "client_secret": secret }).to_string();
    store
        .set(&client_item(connector), &value)
        .map_err(|e| SetupError::Auth(OAuthError::Keychain(e)))
}

/// The saved client, if there is one.
pub fn load_client(
    store: &dyn SecretStore,
    connector: &str,
) -> Result<Option<ClientCredentials>, SetupError> {
    let Some(value) = store
        .get(&client_item(connector))
        .map_err(|e| SetupError::Auth(OAuthError::Keychain(e)))?
    else {
        return Ok(None);
    };
    let json: Value = serde_json::from_str(&value).map_err(|_| SetupError::NoClient)?;
    let client_id = json["client_id"].as_str().ok_or(SetupError::NoClient)?;
    Ok(Some(ClientCredentials {
        client_id: client_id.to_owned(),
        client_secret: json["client_secret"].as_str().map(str::to_owned),
    }))
}

/// The OAuth client for `connector` with the user's saved client.
pub fn oauth_client(
    connector: &Connector,
    store: &dyn SecretStore,
) -> Result<OAuthClient, SetupError> {
    let Auth::OAuth(endpoints) = &connector.auth else {
        return Err(SetupError::NotOAuth);
    };
    let client = load_client(store, &connector.id)?.ok_or(SetupError::NoClient)?;
    Ok(OAuthClient::new(OAuthConfig::from_endpoints(
        endpoints,
        &client.client_id,
        client.client_secret,
    )))
}

/// A store that settles what hangs on an account before it replaces its token, which may be of another
/// person's account under the same name (spec 922, R-19). The Keychain's own store is none, so a sign-in
/// that does not go through the app's does not compile.
pub trait SignInStore: SecretStore {}

impl SignInStore for MemorySecretStore {}

/// Signs the account `<connector>:<label>` in with only the scopes `features` switch on. A
/// client whose refresh token ends within a week is a project in "Testing": the sign-in is
/// revoked and removed, and the error points at the fix (R-10a). The answer says which
/// scopes the provider granted (spec 232 R-33).
pub async fn sign_in_account(
    oauth: &OAuthClient,
    connector: &Connector,
    browser: &(dyn Browser + Sync),
    store: &(dyn SignInStore + Sync),
    label: &str,
    features: &[String],
    timeout: Duration,
) -> Result<SignedIn, SetupError> {
    let scopes = consent_scopes(connector, features).map_err(SetupError::Scopes)?;
    let scopes: Vec<&str> = scopes.iter().map(String::as_str).collect();
    let account = format!("{}:{label}", connector.id);
    let signed = oauth
        .sign_in_detailed(browser, store, &account, &scopes, timeout)
        .await?;
    if in_testing(signed.refresh_expires_in) {
        // The token would stop in 7 days; take it back rather than keep a sign-in that fails.
        let _ = oauth.revoke(store, &account).await;
        return Err(SetupError::ClientInTesting {
            fix_url: connector
                .setup
                .as_ref()
                .and_then(|s| s.production_url.clone()),
        });
    }
    Ok(signed)
}

/// Disconnects `account` (R-12, AC-6): revokes its token at the provider, removes it from the
/// keychain, and deletes everything kept from it. The data goes even when the provider cannot
/// be reached; the revoke error is returned after, so the caller can say so.
pub async fn disconnect(
    oauth: &OAuthClient,
    store: &(dyn SecretStore + Sync),
    data: &dyn AccountData,
    account: &str,
) -> Result<(), SetupError> {
    let revoked = oauth.revoke(store, account).await;
    data.delete_account(account).map_err(SetupError::Data)?;
    revoked.map_err(SetupError::from)
}

/// The device flow of a device-flow connector (#339).
pub fn device_client(connector: &Connector) -> Result<DeviceClient, SetupError> {
    match &connector.auth {
        Auth::Device(endpoints) => Ok(DeviceClient::new(endpoints)),
        _ => Err(SetupError::NotOAuth),
    }
}

/// Keeps a device-flow token (AC-5): the access token under `account`, a refresh token, if
/// GitHub gave one, under `<account>#refresh`.
pub fn save_device_token(
    store: &dyn SecretStore,
    account: &str,
    token: &DeviceToken,
) -> Result<(), SetupError> {
    let keychain = |e| SetupError::Auth(OAuthError::Keychain(e));
    store.set(account, &token.access).map_err(keychain)?;
    let refresh_item = AccountAuth::refresh_item(account);
    match &token.refresh {
        Some(refresh) => store.set(&refresh_item, refresh).map_err(keychain),
        None => store.delete(&refresh_item).map_err(keychain),
    }
}

/// A device-flow app's client for refreshing, with its client ID alone: there is no secret.
fn refresh_client(endpoints: &DeviceEndpoints) -> OAuthClient {
    OAuthClient::new(OAuthConfig {
        auth_url: String::new(),
        token_url: endpoints.token_url.clone(),
        revoke_url: None,
        client_id: endpoints.client_id.clone(),
        client_secret: None,
        extra_auth_params: Vec::new(),
    })
}

/// How `account`'s servers get their token, whatever the connector signs in with.
pub fn account_auth(
    connector: &Connector,
    store: Arc<dyn SecretStore + Send + Sync>,
    account: &str,
) -> Result<AccountAuth, SetupError> {
    match &connector.auth {
        Auth::OAuth(_) => Ok(AccountAuth::new(
            Arc::new(oauth_client(connector, &*store)?),
            store,
            account,
        )),
        Auth::Device(endpoints) => Ok(AccountAuth::stored(
            store,
            account,
            Some(Arc::new(refresh_client(endpoints))),
        )),
        Auth::Bearer => Ok(AccountAuth::stored(store, account, None)),
        // Spec 382: the client registered at sign-in, with the endpoints it checked, kept in
        // the Keychain beside the refresh token; no discovery after a restart.
        Auth::Discovered { issuer } => Ok(AccountAuth::new(
            Arc::new(
                crate::oauth::discovery::client_for(&*store, account, issuer)
                    .map_err(SetupError::Auth)?,
            ),
            store,
            account,
        )),
        Auth::None => Err(SetupError::NotOAuth),
    }
}

/// The server and pinned issuer a discovered sign-in uses, from the preset (spec 382 R-3): its
/// first remote server and its `issuer`.
pub fn discovered_server(connector: &Connector) -> Result<DiscoveredServer, SetupError> {
    let Auth::Discovered { issuer } = &connector.auth else {
        return Err(SetupError::NotOAuth);
    };
    let url = connector
        .servers
        .iter()
        .find_map(|server| match &server.transport {
            Transport::Http(url) => Some(url.clone()),
            _ => None,
        })
        .ok_or_else(|| SetupError::Check("the connector has no remote server".to_owned()))?;
    Ok(DiscoveredServer {
        url,
        issuer: issuer.clone(),
    })
}

/// "Sign in with Linear" (spec 382 R-3 to R-9): signs `<connector>:<label>` in with the scopes
/// `features` switch on (the write switch off asks for `read` only), registering HyperMe on
/// this Mac's first sign-in. The refresh token and the client go to the Keychain.
pub async fn sign_in_discovered(
    connector: &Connector,
    browser: &(dyn Browser + Sync),
    store: &(dyn SecretStore + Sync),
    label: &str,
    features: &[String],
    timeout: Duration,
) -> Result<discovery::DiscoveredSignIn, SetupError> {
    let server = discovered_server(connector)?;
    let scopes = consent_scopes(connector, features).map_err(SetupError::Scopes)?;
    let scopes: Vec<&str> = scopes.iter().map(String::as_str).collect();
    let account = format!("{}:{label}", connector.id);
    Ok(discovery::sign_in(&server, browser, store, &account, &scopes, timeout).await?)
}

/// Disconnect for a discovered sign-in (spec 382 R-10): revokes at the endpoint the metadata
/// gave, removes the refresh token and the client from the Keychain and the account's data,
/// even when revoking fails; that error is returned after, so the page can say so.
pub async fn disconnect_discovered(
    connector: &Connector,
    store: &(dyn SecretStore + Sync),
    data: &dyn AccountData,
    account: &str,
) -> Result<(), SetupError> {
    let Auth::Discovered { issuer } = &connector.auth else {
        return Err(SetupError::NotOAuth);
    };
    let revoked = discovery::disconnect(store, account, issuer).await;
    data.delete_account(account).map_err(SetupError::Data)?;
    revoked.map_err(SetupError::from)
}

/// Saves a pasted token under `account` and checks it by listing the first server's tools
/// (AC-7). A token the server refuses is removed again. Returns how many tools it offers.
pub async fn paste_token(
    connector: &Connector,
    store: Arc<dyn SecretStore + Send + Sync>,
    account: &str,
    token: &str,
) -> Result<usize, SetupError> {
    let token = token.trim();
    if token.is_empty() {
        return Err(SetupError::TokenRefused);
    }
    let keychain = |e| SetupError::Auth(OAuthError::Keychain(e));
    let Some(Transport::Http(url)) = connector.servers.first().map(|s| &s.transport) else {
        return Err(SetupError::Check(
            "the connector has no remote server".to_owned(),
        ));
    };
    // Checked from memory first, so a refused or uncheckable token never replaces one that
    // works (review of PR 342).
    let trial = hyperme_core::secrets::MemorySecretStore::default();
    trial.set(account, token).map_err(keychain)?;
    let auth = Arc::new(AccountAuth::stored(Arc::new(trial), account, None));
    let server = RemoteServer::new(
        &connector.servers[0].id,
        url,
        auth,
        Arc::new(hyperme_core::connectors::MemoryRequestLog::default()),
        Arc::new(|| time::UtcDateTime::now().date()),
    );
    match server.list_tools().await {
        Ok(tools) => {
            store.set(account, token).map_err(keychain)?;
            store
                .delete(&AccountAuth::refresh_item(account))
                .map_err(keychain)?;
            Ok(tools.len())
        }
        Err(ConnectorError::SignInAgain) => Err(SetupError::TokenRefused),
        Err(other) => Err(SetupError::Check(other.to_string())),
    }
}

/// Disconnect for a device-flow account (AC-9): forgets its tokens and its data. Without a
/// client secret the app cannot revoke at the provider, so the returned line says where the
/// user does.
pub fn forget_device(
    connector: &Connector,
    store: &dyn SecretStore,
    data: &dyn AccountData,
    account: &str,
) -> Result<String, SetupError> {
    let keychain = |e| SetupError::Auth(OAuthError::Keychain(e));
    store.delete(account).map_err(keychain)?;
    store
        .delete(&AccountAuth::refresh_item(account))
        .map_err(keychain)?;
    data.delete_account(account).map_err(SetupError::Data)?;
    let page = match &connector.auth {
        Auth::Device(endpoints) => endpoints.applications_page.clone(),
        _ => String::new(),
    };
    Ok(format!(
        "Removed from HyperMe. {} still lists HyperMe until you revoke it at {page}",
        connector.name
    ))
}

/// The scopes asked for that GitHub did not grant (the user can narrow a grant on its page);
/// `granted` is space- or comma-separated, as GitHub sends it. A scope another asked one covers
/// counts as granted (`repo` covers `public_repo`).
pub fn not_granted(connector: &Connector, asked: &[String], granted: &str) -> Vec<String> {
    let granted: Vec<&str> = granted
        .split([' ', ','])
        .filter(|s| !s.is_empty())
        .collect();
    asked
        .iter()
        .filter(|scope| {
            !granted.contains(&scope.as_str())
                && !granted.iter().any(|g| {
                    connector
                        .scope_covers
                        .get(*g)
                        .is_some_and(|covered| covered.contains(scope))
                })
        })
        .cloned()
        .collect()
}
