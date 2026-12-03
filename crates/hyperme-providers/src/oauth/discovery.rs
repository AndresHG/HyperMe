//! A sign-in whose endpoints the server publishes instead of a preset naming them
//! (specs/382-linear, R-3 to R-10). Linear is the first; nothing here is Linear code: the
//! preset gives the MCP server's URL and the issuer it pins, and the rest is found and checked.
//!
//! 1. An unsigned `initialize` to the server answers `401` with a `resource_metadata` link
//!    ([RFC 9728](https://www.rfc-editor.org/rfc/rfc9728)); without one, the well-known path
//!    under the server URL is read. The link must be on the server's own origin.
//! 2. The protected resource metadata must name the server URL as its `resource` and the pinned
//!    issuer among its authorization servers.
//! 3. The authorization server metadata ([RFC 8414](https://www.rfc-editor.org/rfc/rfc8414))
//!    must carry the pinned `issuer`, have every endpoint on the issuer's origin, and offer S256.
//! 4. HyperMe registers once as a public native client
//!    ([RFC 7591](https://www.rfc-editor.org/rfc/rfc7591)) with `http://127.0.0.1/`, which Linear
//!    accepts on any port (design.md, "Loopback port"), and keeps the client in the Keychain
//!    at `<account>#client` beside the refresh token at `<account>`. A later sign-in reuses it.
//! 5. The browser sign-in is [`OAuthClient`]'s, with `resource` on the consent URL and every
//!    token request ([RFC 8707](https://www.rfc-editor.org/rfc/rfc8707)) and the redirect's
//!    `iss` checked ([RFC 9207](https://www.rfc-editor.org/rfc/rfc9207)).
//!
//! Every check fails before the browser opens, with a message that names the check and never
//! repeats what the server sent. Discovery and registration follow no redirect.

use std::fmt;
use std::net::IpAddr;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use hyperme_core::secrets::SecretStore;
use reqwest::header::{ACCEPT, CONTENT_TYPE, HeaderValue, WWW_AUTHENTICATE};
use reqwest::{StatusCode, Url};
use serde_json::{Value, json};

use super::{Browser, OAuthClient, OAuthConfig, OAuthError, SignedIn, error_code, oauth_code};

/// The name the consent page shows.
pub const CLIENT_NAME: &str = "HyperMe";

/// The redirect registered once per Mac; the sign-in uses it with the port the OS picked.
pub const REGISTERED_REDIRECT: &str = "http://127.0.0.1/";

const REQUEST_TIMEOUT: Duration = Duration::from_secs(15);

/// A metadata document larger than this is not read.
const MAX_DOCUMENT: usize = 256 * 1024;

/// What the preset says about a server whose sign-in is discovered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveredServer {
    /// The MCP server, such as `https://mcp.linear.app/mcp`: the resource the tokens are for.
    pub url: String,
    /// The issuer the preset pins, such as `https://mcp.linear.app` (R-4).
    pub issuer: String,
}

/// The endpoints found for a server, after every check passed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Discovered {
    pub resource: String,
    pub issuer: String,
    pub authorization_endpoint: String,
    pub token_endpoint: String,
    pub registration_endpoint: Option<String>,
    pub revocation_endpoint: Option<String>,
    /// The server says it sends `iss` with the code, so a redirect without it is refused.
    pub iss_required: bool,
}

/// A client HyperMe registered, as kept in the Keychain at `<account>#client`. With it, the
/// endpoints a refresh and a revoke need, checked at the sign-in that stored them, so neither
/// needs a discovery. `Debug` shows neither the client id nor a secret (R-7).
#[derive(Clone, PartialEq, Eq)]
pub struct RegisteredClient {
    pub issuer: String,
    pub client_id: String,
    pub client_secret: Option<String>,
    /// Seconds since 1970 when the server registered it.
    pub registered_at: u64,
    pub resource: String,
    pub token_endpoint: String,
    pub revocation_endpoint: Option<String>,
}

impl fmt::Debug for RegisteredClient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RegisteredClient")
            .field("issuer", &self.issuer)
            .field("registered_at", &self.registered_at)
            .field("resource", &self.resource)
            .field("token_endpoint", &self.token_endpoint)
            .field("revocation_endpoint", &self.revocation_endpoint)
            .finish_non_exhaustive()
    }
}

impl RegisteredClient {
    fn to_json(&self) -> String {
        json!({
            "issuer": self.issuer,
            "client_id": self.client_id,
            "client_secret": self.client_secret,
            "registered_at": self.registered_at,
            "resource": self.resource,
            "token_endpoint": self.token_endpoint,
            "revocation_endpoint": self.revocation_endpoint,
        })
        .to_string()
    }

    fn from_json(text: &str) -> Option<Self> {
        let json: Value = serde_json::from_str(text).ok()?;
        let text = |name: &str| json[name].as_str().map(str::to_owned);
        Some(RegisteredClient {
            issuer: text("issuer")?,
            client_id: text("client_id").filter(|id| !id.is_empty())?,
            client_secret: text("client_secret"),
            registered_at: json["registered_at"].as_u64().unwrap_or(0),
            resource: text("resource")?,
            token_endpoint: text("token_endpoint")?,
            revocation_endpoint: text("revocation_endpoint"),
        })
    }

    /// The client with the endpoints of a fresh discovery.
    fn with_endpoints(self, found: &Discovered) -> Self {
        RegisteredClient {
            token_endpoint: found.token_endpoint.clone(),
            revocation_endpoint: found.revocation_endpoint.clone(),
            ..self
        }
    }

    fn oauth_client(
        &self,
        account: &str,
        authorization_endpoint: &str,
        iss_required: bool,
    ) -> OAuthClient {
        OAuthClient::discovered(
            OAuthConfig {
                auth_url: authorization_endpoint.to_owned(),
                token_url: self.token_endpoint.clone(),
                revoke_url: self.revocation_endpoint.clone(),
                client_id: self.client_id.clone(),
                client_secret: self.client_secret.clone(),
                extra_auth_params: Vec::new(),
            },
            self.resource.clone(),
            self.issuer.clone(),
            iss_required,
            client_item(account),
        )
    }
}

/// The Keychain item of `account`'s registered client, next to its refresh token at `account`.
pub fn client_item(account: &str) -> String {
    format!("{account}#client")
}

/// What a sign-in gives: the client for the account's servers, the first access token, and
/// whether this sign-in registered a new client.
#[derive(Debug)]
pub struct DiscoveredSignIn {
    pub client: OAuthClient,
    pub signed: SignedIn,
    pub registered: bool,
}

fn http() -> reqwest::Client {
    reqwest::Client::builder()
        .timeout(REQUEST_TIMEOUT)
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .unwrap_or_default()
}

fn wrong(check: &str) -> OAuthError {
    OAuthError::Discovery(check.to_owned())
}

fn network(error: reqwest::Error) -> OAuthError {
    // Without the URL: it is the preset's or the server's, and says nothing the user can use.
    OAuthError::Network(error.without_url().to_string())
}

/// Whether plain `http://` to a loopback IP counts as secure: only with the test-only feature,
/// for the fake server in this crate's tests. A build that ships wants `https://` (R-4).
const LOOPBACK_HTTP: bool = cfg!(feature = "loopback-oauth-for-tests");

/// `https://`, or, in tests, `http://` to a loopback IP. Together with [`same_origin`] against a
/// pinned `https://` issuer, a plain `http://` endpoint never passes either way.
fn secure(url: &Url) -> bool {
    secure_with(url, LOOPBACK_HTTP)
}

fn secure_with(url: &Url, loopback_http: bool) -> bool {
    match url.scheme() {
        "https" => true,
        "http" if loopback_http => url
            .host_str()
            .and_then(|host| host.trim_matches(['[', ']']).parse::<IpAddr>().ok())
            .is_some_and(|ip| ip.is_loopback()),
        _ => false,
    }
}

/// The server URL and the pinned issuer, parsed, both secure.
fn pinned(server: &DiscoveredServer, loopback_http: bool) -> Result<(Url, Url), OAuthError> {
    let server_url =
        Url::parse(&server.url).map_err(|e| OAuthError::Config(format!("server url: {e}")))?;
    let issuer =
        Url::parse(&server.issuer).map_err(|e| OAuthError::Config(format!("issuer: {e}")))?;
    if !secure_with(&server_url, loopback_http) || !secure_with(&issuer, loopback_http) {
        return Err(OAuthError::Config(
            "the server and issuer must be https://".to_owned(),
        ));
    }
    Ok((server_url, issuer))
}

/// An account is `<connector>:<label>`; a `#` in it could reach another account's
/// `<account>#client` item, so it is refused (R-7).
fn check_account(account: &str) -> Result<(), OAuthError> {
    if account.is_empty() || account.contains('#') {
        return Err(OAuthError::Config(
            "an account name may not be empty or contain #".to_owned(),
        ));
    }
    Ok(())
}

/// Same scheme, host and port, and no user name or password in the URL.
fn same_origin(url: &Url, origin: &Url) -> bool {
    url.scheme() == origin.scheme()
        && url.host_str() == origin.host_str()
        && url.port_or_known_default() == origin.port_or_known_default()
        && url.username().is_empty()
        && url.password().is_none()
}

/// `url` parsed and on `origin`'s origin, or the check named.
fn on_origin(url: &str, origin: &Url, check: &str) -> Result<Url, OAuthError> {
    Url::parse(url)
        .ok()
        .filter(|url| same_origin(url, origin))
        .ok_or_else(|| wrong(check))
}

/// The well-known URL for `url` (RFC 8414 section 3.1, RFC 9728 section 3.1): the suffix goes
/// between the host and the path.
fn well_known(url: &Url, suffix: &str) -> String {
    let path = url.path().trim_end_matches('/');
    let port = url.port().map(|p| format!(":{p}")).unwrap_or_default();
    format!(
        "{}://{}{port}/.well-known/{suffix}{path}",
        url.scheme(),
        url.host_str().unwrap_or_default()
    )
}

/// One parameter of a `Bearer` challenge, such as `resource_metadata` (RFC 6750 section 3).
fn bearer_param(header: &str, name: &str) -> Option<String> {
    let header = header.trim_start();
    let rest = header
        .get(..6)
        .filter(|scheme| scheme.eq_ignore_ascii_case("bearer"))
        .map(|_| &header[6..])
        // The scheme is the whole first word: "Bearerfoo" is not Bearer.
        .filter(|rest| rest.is_empty() || rest.starts_with(char::is_whitespace))?;
    let mut chars = rest.chars().peekable();
    loop {
        while chars.next_if(|c| c.is_whitespace() || *c == ',').is_some() {}
        let mut key = String::new();
        while let Some(c) = chars.next_if(|c| *c != '=' && *c != ',' && !c.is_whitespace()) {
            key.push(c);
        }
        if key.is_empty() {
            return None;
        }
        while chars.next_if(|c| c.is_whitespace()).is_some() {}
        if chars.next_if_eq(&'=').is_none() {
            continue;
        }
        while chars.next_if(|c| c.is_whitespace()).is_some() {}
        let mut value = String::new();
        if chars.next_if_eq(&'"').is_some() {
            while let Some(c) = chars.next() {
                match c {
                    '\\' => value.extend(chars.next()),
                    '"' => break,
                    _ => value.push(c),
                }
            }
        } else {
            while let Some(c) = chars.next_if(|c| *c != ',' && !c.is_whitespace()) {
                value.push(c);
            }
        }
        if key.eq_ignore_ascii_case(name) {
            return Some(value);
        }
    }
}

/// Reads a metadata document as JSON.
async fn document(http: &reqwest::Client, url: &str, what: &str) -> Result<Value, OAuthError> {
    let response = http
        .get(url)
        .header(ACCEPT, HeaderValue::from_static("application/json"))
        .send()
        .await
        .map_err(network)?;
    if !response.status().is_success() {
        return Err(wrong(&format!("the {what} could not be read")));
    }
    let body = capped(response)
        .await?
        .ok_or_else(|| wrong(&format!("the {what} is too large")))?;
    serde_json::from_slice(&body).map_err(|_| wrong(&format!("the {what} is not JSON")))
}

/// The body, read a chunk at a time and given up past [`MAX_DOCUMENT`], so a server cannot make
/// the app hold a huge answer. `None` when it is too large.
async fn capped(mut response: reqwest::Response) -> Result<Option<Vec<u8>>, OAuthError> {
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(network)? {
        if body.len() + chunk.len() > MAX_DOCUMENT {
            return Ok(None);
        }
        body.extend_from_slice(&chunk);
    }
    Ok(Some(body))
}

/// Finds and checks `server`'s sign-in (R-3, R-4). Nothing is registered or opened.
pub async fn discover(server: &DiscoveredServer) -> Result<Discovered, OAuthError> {
    let (server_url, issuer) = pinned(server, LOOPBACK_HTTP)?;
    let http = http();

    // An unsigned `initialize`: the server's 401 says where its resource metadata is.
    let initialize = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {
            "protocolVersion": "2025-06-18",
            "capabilities": {},
            "clientInfo": { "name": CLIENT_NAME, "version": env!("CARGO_PKG_VERSION") },
        },
    });
    let response = http
        .post(server_url.clone())
        .header(CONTENT_TYPE, HeaderValue::from_static("application/json"))
        .header(
            ACCEPT,
            HeaderValue::from_static("application/json, text/event-stream"),
        )
        .body(initialize.to_string())
        .send()
        .await
        .map_err(network)?;
    let link = (response.status() == StatusCode::UNAUTHORIZED)
        .then(|| {
            response
                .headers()
                .get_all(WWW_AUTHENTICATE)
                .iter()
                .filter_map(|value| value.to_str().ok())
                .find_map(|value| bearer_param(value, "resource_metadata"))
        })
        .flatten()
        .unwrap_or_else(|| well_known(&server_url, "oauth-protected-resource"));
    drop(response);
    // A relative link is read against the server URL; either way it must be on its origin.
    let link = server_url
        .join(&link)
        .ok()
        .filter(|link| same_origin(link, &server_url))
        .ok_or_else(|| wrong("the resource metadata is not on the server's host"))?;

    let resource = document(&http, link.as_str(), "resource metadata").await?;
    if resource["resource"].as_str() != Some(server.url.as_str()) {
        return Err(wrong("the resource metadata names another server"));
    }
    let named = resource["authorization_servers"]
        .as_array()
        .is_some_and(|list| list.iter().any(|s| s.as_str() == Some(&server.issuer)));
    if !named {
        return Err(wrong("the authorization server is not the expected one"));
    }

    let metadata = document(
        &http,
        &well_known(&issuer, "oauth-authorization-server"),
        "authorization server metadata",
    )
    .await?;
    check_metadata(&metadata, server)
}

/// The checks on the authorization server metadata (R-4), apart from fetching it.
pub(crate) fn check_metadata(
    metadata: &Value,
    server: &DiscoveredServer,
) -> Result<Discovered, OAuthError> {
    let issuer =
        Url::parse(&server.issuer).map_err(|e| OAuthError::Config(format!("issuer: {e}")))?;
    if !secure(&issuer) {
        return Err(OAuthError::Config("the issuer must be https://".to_owned()));
    }
    if metadata["issuer"].as_str() != Some(server.issuer.as_str()) {
        return Err(wrong("the issuer is not the expected one"));
    }
    let endpoint = |name: &str| -> Result<Option<String>, OAuthError> {
        match metadata[name].as_str() {
            None => Ok(None),
            Some(url) => on_origin(
                url,
                &issuer,
                &format!("the {} is not on the issuer's host", name.replace('_', " ")),
            )
            .map(|_| Some(url.to_owned())),
        }
    };
    let authorization_endpoint = endpoint("authorization_endpoint")?
        .ok_or_else(|| wrong("there is no authorization endpoint"))?;
    let token_endpoint =
        endpoint("token_endpoint")?.ok_or_else(|| wrong("there is no token endpoint"))?;
    let registration_endpoint = endpoint("registration_endpoint")?;
    let revocation_endpoint = endpoint("revocation_endpoint")?;
    let s256 = metadata["code_challenge_methods_supported"]
        .as_array()
        .is_some_and(|methods| methods.iter().any(|m| m.as_str() == Some("S256")));
    if !s256 {
        return Err(wrong("PKCE S256 is not offered"));
    }
    Ok(Discovered {
        resource: server.url.clone(),
        issuer: server.issuer.clone(),
        authorization_endpoint,
        token_endpoint,
        registration_endpoint,
        revocation_endpoint,
        iss_required: metadata["authorization_response_iss_parameter_supported"] == true,
    })
}

/// Registers HyperMe as a public native client (R-5). Only ever called inside a sign-in.
pub async fn register(found: &Discovered) -> Result<RegisteredClient, OAuthError> {
    let endpoint = found
        .registration_endpoint
        .as_deref()
        .ok_or_else(|| wrong("the server offers no client registration"))?;
    let request = json!({
        "client_name": CLIENT_NAME,
        "redirect_uris": [REGISTERED_REDIRECT],
        "grant_types": ["authorization_code", "refresh_token"],
        "response_types": ["code"],
        "token_endpoint_auth_method": "none",
        "application_type": "native",
    });
    let response = http()
        .post(endpoint)
        .header(CONTENT_TYPE, HeaderValue::from_static("application/json"))
        .header(ACCEPT, HeaderValue::from_static("application/json"))
        .body(request.to_string())
        .send()
        .await
        .map_err(network)?;
    let status = response.status();
    let body = capped(response)
        .await?
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
        .ok_or_else(|| OAuthError::RegistrationRefused(oauth_code("too_large")))?;
    if !status.is_success() {
        return Err(OAuthError::RegistrationRefused(error_code(&body)));
    }
    let answer: Value = serde_json::from_str(&body)
        .map_err(|_| OAuthError::RegistrationRefused(oauth_code("not_json")))?;
    let client_id = answer["client_id"]
        .as_str()
        .filter(|id| !id.is_empty())
        .ok_or_else(|| OAuthError::RegistrationRefused(oauth_code("no_client_id")))?;
    let registered_at = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs());
    Ok(RegisteredClient {
        issuer: found.issuer.clone(),
        client_id: client_id.to_owned(),
        client_secret: answer["client_secret"]
            .as_str()
            .filter(|secret| !secret.is_empty())
            .map(str::to_owned),
        registered_at,
        resource: found.resource.clone(),
        token_endpoint: found.token_endpoint.clone(),
        revocation_endpoint: found.revocation_endpoint.clone(),
    })
}

/// `account`'s registered client, if the Keychain holds one for `issuer` whose endpoints are
/// still on the issuer's origin. An item that does not read, or was made for another issuer,
/// counts as none, so the next sign-in registers anew.
pub fn load_client(
    store: &dyn SecretStore,
    account: &str,
    issuer: &str,
) -> Result<Option<RegisteredClient>, OAuthError> {
    check_account(account)?;
    let Some(text) = store.get(&client_item(account))? else {
        return Ok(None);
    };
    let Ok(origin) = Url::parse(issuer) else {
        return Ok(None);
    };
    let usable = |client: &RegisteredClient| {
        let on = |url: &str| Url::parse(url).is_ok_and(|url| same_origin(&url, &origin));
        client.issuer == issuer
            && secure(&origin)
            && on(&client.token_endpoint)
            && client.revocation_endpoint.as_deref().is_none_or(on)
    };
    Ok(RegisteredClient::from_json(&text).filter(usable))
}

/// Signs `account` in to `server` (R-3 to R-7): discovers and checks the endpoints, reuses the
/// account's registered client or registers one, opens the consent page with `scopes`, checks
/// `iss`, and keeps the refresh token at `account` and the client at `<account>#client`.
pub async fn sign_in(
    server: &DiscoveredServer,
    browser: &(dyn Browser + Sync),
    store: &(dyn SecretStore + Sync),
    account: &str,
    scopes: &[&str],
    timeout: Duration,
) -> Result<DiscoveredSignIn, OAuthError> {
    check_account(account)?;
    let found = discover(server).await?;
    let kept = load_client(store, account, &server.issuer)?
        .filter(|client| client.resource == found.resource)
        .map(|client| client.with_endpoints(&found));
    // A kept client the server forgot may get the server's own error page at consent, with no
    // redirect back, so the sign-in would only time out. A code exchange with a made-up code
    // finds out first: `invalid_client` means register anew, `invalid_grant` means it is known.
    let kept = match kept {
        Some(client) => match client.oauth_client(account, "", false).check_client().await {
            Ok(()) => Some(client),
            Err(OAuthError::ClientRejected) => None,
            Err(other) => return Err(other),
        },
        None => None,
    };
    let (client, registered) = match kept {
        Some(client) => (client, false),
        None => (register(&found).await?, true),
    };
    // Kept before the browser opens, so a sign-in the user cancels does not register again.
    store.set(&client_item(account), &client.to_json())?;
    let oauth = client.oauth_client(account, &found.authorization_endpoint, found.iss_required);
    let signed = oauth
        .sign_in_detailed(browser, store, account, scopes, timeout)
        .await?;
    Ok(DiscoveredSignIn {
        client: oauth,
        signed,
        registered,
    })
}

/// The client that refreshes `account`'s token, from the Keychain alone (no discovery), as the
/// app builds it after a restart. [`OAuthError::NotSignedIn`] when no usable client is kept.
pub fn client_for(
    store: &dyn SecretStore,
    account: &str,
    issuer: &str,
) -> Result<OAuthClient, OAuthError> {
    check_account(account)?;
    match load_client(store, account, issuer)? {
        Some(client) => Ok(client.oauth_client(account, "", false)),
        // A refresh token whose client was refused or cannot be read: only a new sign-in,
        // which registers anew, helps (R-5).
        None if store.get(account)?.is_some() => Err(OAuthError::SignInAgain),
        None => Err(OAuthError::NotSignedIn),
    }
}

/// Disconnects `account` (R-10): revokes its refresh token at the revocation endpoint the
/// metadata gave, then removes the token and the client from the Keychain, even when revoking
/// failed. That error is returned after, so the caller can say access may still be listed.
pub async fn disconnect(
    store: &(dyn SecretStore + Sync),
    account: &str,
    issuer: &str,
) -> Result<(), OAuthError> {
    check_account(account)?;
    let revoked = match load_client(store, account, issuer) {
        Ok(Some(client)) => {
            client
                .oauth_client(account, "", false)
                .revoke(store, account)
                .await
        }
        // A token with no usable client to revoke it with stays valid at the provider.
        Ok(None) => match store.get(account) {
            Ok(Some(_)) => Err(OAuthError::NotRevoked),
            Ok(None) => Ok(()),
            Err(error) => Err(error.into()),
        },
        Err(error) => Err(error),
    };
    // Both go whatever happened above (R-10).
    let token = store.delete(account);
    let client = store.delete(&client_item(account));
    token?;
    client?;
    revoked
}

#[cfg(test)]
mod tests {
    use super::*;

    fn linear() -> DiscoveredServer {
        DiscoveredServer {
            url: "https://mcp.linear.app/mcp".to_owned(),
            issuer: "https://mcp.linear.app".to_owned(),
        }
    }

    /// The metadata Linear published on 1 December 2026 (spec 382, "What Linear offers").
    fn metadata() -> Value {
        json!({
            "issuer": "https://mcp.linear.app",
            "authorization_endpoint": "https://mcp.linear.app/authorize",
            "token_endpoint": "https://mcp.linear.app/token",
            "registration_endpoint": "https://mcp.linear.app/register",
            "revocation_endpoint": "https://mcp.linear.app/token",
            "code_challenge_methods_supported": ["S256"],
            "token_endpoint_auth_methods_supported": ["client_secret_basic", "client_secret_post", "none"],
            "authorization_response_iss_parameter_supported": true,
        })
    }

    /// R-4: Linear's own metadata passes, `iss` required.
    #[test]
    fn linears_metadata_passes() {
        let found = check_metadata(&metadata(), &linear()).unwrap();
        assert_eq!(found.token_endpoint, "https://mcp.linear.app/token");
        assert_eq!(
            found.revocation_endpoint.as_deref(),
            Some("https://mcp.linear.app/token")
        );
        assert!(found.iss_required);
    }

    /// AC-4: an endpoint on plain `http://`, on another host, on another port or with a user
    /// name is refused, whichever endpoint it is.
    #[test]
    fn ac4_endpoints_off_the_issuers_https_origin_are_refused() {
        for name in [
            "authorization_endpoint",
            "token_endpoint",
            "registration_endpoint",
            "revocation_endpoint",
        ] {
            for url in [
                "http://mcp.linear.app/x",
                "https://evil.example/x",
                "https://mcp.linear.app.evil.example/x",
                "https://mcp.linear.app:8443/x",
                "https://user@mcp.linear.app/x",
                "http://127.0.0.1/x",
                "not a url",
            ] {
                let mut doc = metadata();
                doc[name] = url.into();
                let error = check_metadata(&doc, &linear()).unwrap_err();
                assert!(matches!(error, OAuthError::Discovery(_)), "{name} {url}");
            }
        }
    }

    /// AC-4: another issuer, no S256, a missing token endpoint.
    #[test]
    fn ac4_issuer_and_s256_are_required() {
        let mut doc = metadata();
        doc["issuer"] = "https://mcp.linear.app/".into();
        assert!(check_metadata(&doc, &linear()).is_err());
        let mut doc = metadata();
        doc["code_challenge_methods_supported"] = json!(["plain"]);
        assert!(check_metadata(&doc, &linear()).is_err());
        let mut doc = metadata();
        doc.as_object_mut()
            .unwrap()
            .remove("code_challenge_methods_supported");
        assert!(check_metadata(&doc, &linear()).is_err());
        let mut doc = metadata();
        doc.as_object_mut().unwrap().remove("token_endpoint");
        assert!(check_metadata(&doc, &linear()).is_err());
    }

    /// R-4: a pinned issuer on plain `http://` off this machine is refused outright; loopback
    /// `http://` only with the test-only feature, which this crate's tests turn on.
    #[test]
    fn only_https_or_loopback_in_tests_counts_as_secure() {
        let url = |s: &str| Url::parse(s).unwrap();
        assert!(secure_with(&url("https://mcp.linear.app"), false));
        assert!(secure_with(&url("http://127.0.0.1:4000"), true));
        assert!(secure_with(&url("http://[::1]:4000"), true));
        assert!(!secure_with(&url("http://localhost:4000"), true));
        assert!(!secure_with(&url("http://mcp.linear.app"), true));
        assert!(!secure_with(&url("ftp://mcp.linear.app"), true));
        // Without the feature, as a build that ships: loopback http:// is refused too.
        assert!(!secure_with(&url("http://127.0.0.1:4000"), false));
        assert!(!secure_with(&url("http://[::1]:4000"), false));
        let server = DiscoveredServer {
            url: "http://mcp.linear.app/mcp".to_owned(),
            issuer: "http://mcp.linear.app".to_owned(),
        };
        let mut doc = metadata();
        doc["issuer"] = "http://mcp.linear.app".into();
        assert!(matches!(
            check_metadata(&doc, &server),
            Err(OAuthError::Config(_))
        ));
    }

    /// R-3: the challenge Linear sends, and the forms around it.
    #[test]
    fn the_resource_metadata_link_is_read_from_the_challenge() {
        let linear = r#"Bearer realm="OAuth", resource_metadata="https://mcp.linear.app/.well-known/oauth-protected-resource/mcp", scope="read write""#;
        assert_eq!(
            bearer_param(linear, "resource_metadata").as_deref(),
            Some("https://mcp.linear.app/.well-known/oauth-protected-resource/mcp")
        );
        assert_eq!(bearer_param(linear, "scope").as_deref(), Some("read write"));
        assert_eq!(
            bearer_param(
                "bearer resource_metadata=https://a.example/x",
                "resource_metadata"
            )
            .as_deref(),
            Some("https://a.example/x")
        );
        // A name inside another parameter's quoted value is not the parameter.
        assert_eq!(
            bearer_param(
                r#"Bearer realm="resource_metadata=https://evil.example/", error="invalid_token""#,
                "resource_metadata"
            ),
            None
        );
        assert_eq!(
            bearer_param(
                r#"Basic realm="x", resource_metadata="y""#,
                "resource_metadata"
            ),
            None
        );
        assert_eq!(bearer_param("Bearer", "resource_metadata"), None);
        assert_eq!(
            bearer_param("Bearerfoo resource_metadata=x", "resource_metadata"),
            None
        );
        assert_eq!(
            bearer_param(r#"Bearer realm="a \"b\"", x=1"#, "realm").as_deref(),
            Some(r#"a "b""#)
        );
    }

    /// R-4 (coordinator review): without the test-only feature, an `http://127.0.0.1` issuer is
    /// refused before any request.
    #[test]
    fn a_loopback_http_issuer_is_refused_without_the_test_feature() {
        let server = DiscoveredServer {
            url: "http://127.0.0.1:1/mcp".to_owned(),
            issuer: "http://127.0.0.1:1".to_owned(),
        };
        assert!(matches!(pinned(&server, false), Err(OAuthError::Config(_))));
        assert!(pinned(&server, true).is_ok());
        assert!(pinned(&linear(), false).is_ok());
    }

    /// R-7 (coordinator review): `linear:a#client` would be another account's client item.
    #[test]
    fn an_account_with_a_hash_is_refused() {
        assert!(check_account("linear:work").is_ok());
        assert!(matches!(
            check_account("linear:a#client"),
            Err(OAuthError::Config(_))
        ));
        assert!(check_account("").is_err());
        // `linear:a#client` is the client item of `linear:a`; an account by that name would put
        // its refresh token there, so it is refused rather than read or written.
        let store = hyperme_core::secrets::MemorySecretStore::default();
        store.set("linear:a#client", &kept().to_json()).unwrap();
        assert!(
            load_client(&store, "linear:a", "https://mcp.linear.app")
                .unwrap()
                .is_some()
        );
        assert!(load_client(&store, "linear:a#client", "https://mcp.linear.app").is_err());
    }

    /// RFC 8414 and RFC 9728: the well-known suffix goes between host and path.
    #[test]
    fn well_known_paths_insert_the_suffix_before_the_path() {
        let server = Url::parse("https://mcp.linear.app/mcp").unwrap();
        assert_eq!(
            well_known(&server, "oauth-protected-resource"),
            "https://mcp.linear.app/.well-known/oauth-protected-resource/mcp"
        );
        let issuer = Url::parse("https://mcp.linear.app").unwrap();
        assert_eq!(
            well_known(&issuer, "oauth-authorization-server"),
            "https://mcp.linear.app/.well-known/oauth-authorization-server"
        );
        let local = Url::parse("http://127.0.0.1:4000/").unwrap();
        assert_eq!(
            well_known(&local, "oauth-authorization-server"),
            "http://127.0.0.1:4000/.well-known/oauth-authorization-server"
        );
    }

    fn kept() -> RegisteredClient {
        RegisteredClient {
            issuer: "https://mcp.linear.app".to_owned(),
            client_id: "fake-client-id-4242".to_owned(),
            client_secret: Some("fake-client-secret-4242".to_owned()),
            registered_at: 1_764_720_000,
            resource: "https://mcp.linear.app/mcp".to_owned(),
            token_endpoint: "https://mcp.linear.app/token".to_owned(),
            revocation_endpoint: Some("https://mcp.linear.app/token".to_owned()),
        }
    }

    /// R-7: the kept client reads back as written, and its `Debug` hides the id and secret.
    #[test]
    fn a_kept_client_reads_back_and_hides_its_id() {
        let client = kept();
        assert_eq!(
            RegisteredClient::from_json(&client.to_json()),
            Some(client.clone())
        );
        let shown = format!(
            "{client:?} {:?}",
            client.oauth_client("linear:work", "", true)
        );
        assert!(!shown.contains("fake-client-id-4242"), "{shown}");
        assert!(!shown.contains("fake-client-secret-4242"), "{shown}");
    }

    /// R-4, R-7: a kept client for another issuer, or with an endpoint off the issuer's
    /// origin, is not used.
    #[test]
    fn a_kept_client_must_match_the_pinned_issuer() {
        let store = hyperme_core::secrets::MemorySecretStore::default();
        let issuer = "https://mcp.linear.app";
        store.set("linear:work#client", &kept().to_json()).unwrap();
        assert!(
            load_client(&store, "linear:work", issuer)
                .unwrap()
                .is_some()
        );
        assert!(
            load_client(&store, "linear:work", "https://other.example")
                .unwrap()
                .is_none()
        );

        let mut moved = kept();
        moved.token_endpoint = "https://evil.example/token".to_owned();
        store.set("linear:work#client", &moved.to_json()).unwrap();
        assert!(
            load_client(&store, "linear:work", issuer)
                .unwrap()
                .is_none()
        );

        store.set("linear:work#client", "not json").unwrap();
        assert!(
            load_client(&store, "linear:work", issuer)
                .unwrap()
                .is_none()
        );
    }
}
