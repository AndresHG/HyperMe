//! A fake OAuth 2.0 server on loopback for the sign-in tests (specs/97-google-connectors,
//! design.md, "Tests"): authorize, token (code and refresh) and revoke, with switches to expire
//! access tokens and revoke refresh tokens. It checks PKCE S256 itself, so a client that sends
//! the wrong verifier gets `invalid_grant`. No network, no key.
//!
//! For specs/382-linear it also plays a server whose sign-in is discovered: an MCP endpoint at
//! `/mcp` that answers `401` with `resource_metadata`, the protected resource metadata
//! (RFC 9728), the authorization server metadata (RFC 8414), a `register` endpoint (RFC 7591),
//! `iss` in the redirect (RFC 9207), and switches that make each check of R-4 fail.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use url::Url;

use crate::record::{Marks, Record};
use sha2::{Digest, Sha256};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

struct Grant {
    challenge: String,
    redirect_uri: String,
    /// The scopes asked at `/authorize`.
    scope: String,
}

/// What the token answer's `scope` says was granted.
#[derive(Debug, Clone, Default)]
pub enum Granted {
    /// The scopes asked, as Google answers when the user grants them all.
    #[default]
    Asked,
    /// These scopes, as when the user unticks one on the consent page.
    These(String),
    /// No `scope` field at all.
    Missing,
}

#[derive(Default)]
struct State {
    grants: HashMap<String, Grant>,
    refresh_tokens: HashSet<String>,
    issued_refresh: Vec<String>,
    issued_access: Vec<String>,
    access_ttl: i64,
    next: u32,
    authorize_queries: Vec<HashMap<String, String>>,
    token_requests: Vec<HashMap<String, String>>,
    revoked: Vec<String>,
    /// Refresh tokens expire in a week, as for a Google project in "Testing".
    testing: bool,
    /// When set, the only client ID the token endpoint accepts.
    client: Option<String>,
    /// Spec 382: only clients registered at `/register` are accepted at the token endpoint.
    require_registered: bool,
    registered: HashSet<String>,
    registrations: Vec<serde_json::Value>,
    /// Every request to `/mcp` and the two metadata documents, as "METHOD path".
    discovery_hits: Vec<String>,
    /// Overrides that make one discovery check fail (R-4).
    resource_metadata_link: Option<String>,
    resource: Option<String>,
    authorization_servers: Option<Vec<String>>,
    issuer: Option<String>,
    token_endpoint: Option<String>,
    no_s256: bool,
    /// The `401` from `/mcp` carries no `resource_metadata`, so the client tries the well-known path.
    no_challenge_link: bool,
    iss: Iss,
    /// The revocation endpoint answers 503.
    revoke_down: bool,
    /// `/authorize` redirects an unregistered client back with `error=invalid_client`.
    authorize_checks_client: bool,
    /// `/register` refuses, echoing the request in `error_description`.
    refuse_registration: bool,
    /// `/authorize` shows its own error page to an unregistered client and never redirects, as
    /// RFC 6749 4.1.2.1 asks of a server that does not know the client.
    authorize_strands_unknown_client: bool,
    /// The token endpoint refuses the client (`invalid_client`) on a real code exchange only;
    /// a made-up code still gets `invalid_grant`.
    refuse_exchange: bool,
    /// What the code exchange says was granted.
    granted: Granted,
    /// Put before each token issued, so two fake servers never issue the same token; empty
    /// means `fake`.
    prefix: String,
    /// A refresh answers with a new refresh token too, as a provider that rotates them.
    rotate: bool,
    /// The stand-in's record, when this server plays Google's end points for it (R-5, R-9).
    record: Option<Record>,
    /// Refresh tokens that always refresh to the same access token: a rig account signed in
    /// before the run, whose access token the stand-in knows (spec 975, R-13).
    fixed: HashMap<String, String>,
}

/// What the redirect carries as `iss` (RFC 9207).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Iss {
    /// The issuer, as Linear sends it.
    #[default]
    Correct,
    Missing,
    /// Another server's issuer: a mix-up.
    Other,
}

/// The running server. Dropping it leaves the task running until the test ends.
#[derive(Clone)]
pub struct FakeOAuth {
    base: String,
    state: Arc<Mutex<State>>,
}

impl std::fmt::Debug for FakeOAuth {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FakeOAuth")
            .field("base", &self.base)
            .finish_non_exhaustive()
    }
}

impl FakeOAuth {
    pub async fn start() -> Self {
        Self::start_with(None).await
    }

    /// Serves on a random loopback port; with `record`, every request goes into that record by
    /// its method and path, never its query or body (no code, no token).
    pub(crate) async fn start_with(record: Option<Record>) -> Self {
        Self::try_start_with(record)
            .await
            .expect("a loopback port for the fake OAuth server")
    }

    /// As [`FakeOAuth::start_with`], with a port that cannot be bound as an error.
    pub(crate) async fn try_start_with(record: Option<Record>) -> std::io::Result<Self> {
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let base = format!("http://{}", listener.local_addr()?);
        let state = Arc::new(Mutex::new(State {
            access_ttl: 3600,
            record,
            ..State::default()
        }));
        let shared = state.clone();
        let base_for_task = base.clone();
        tokio::spawn(async move {
            let base = base_for_task;
            loop {
                let Ok((stream, _)) = listener.accept().await else {
                    return;
                };
                let (shared, base) = (shared.clone(), base.clone());
                tokio::spawn(async move { serve(stream, shared, base).await });
            }
        });
        Ok(FakeOAuth { base, state })
    }

    pub fn auth_url(&self) -> String {
        format!("{}/authorize", self.base)
    }

    pub fn token_url(&self) -> String {
        format!("{}/token", self.base)
    }

    pub fn revoke_url(&self) -> String {
        format!("{}/revoke", self.base)
    }

    /// Seconds each new access token lives; 0 makes it expire at once.
    pub fn set_access_ttl(&self, seconds: i64) {
        self.state.lock().unwrap().access_ttl = seconds;
    }

    /// Refuses every refresh token issued so far, as when the user removes access at Google.
    pub fn revoke_all_refresh_tokens(&self) {
        self.state.lock().unwrap().refresh_tokens.clear();
    }

    /// What the next code exchanges say was granted.
    pub fn set_granted(&self, granted: Granted) {
        self.state.lock().unwrap().granted = granted;
    }

    /// Issues refresh tokens that expire in 7 days, like a project left in "Testing".
    pub fn set_testing(&self, testing: bool) {
        self.state.lock().unwrap().testing = testing;
    }

    /// Accepts only this client ID at the token endpoint; others get `invalid_client`.
    pub fn require_client(&self, client_id: &str) {
        self.state.lock().unwrap().client = Some(client_id.to_owned());
    }

    pub fn issued_refresh_tokens(&self) -> Vec<String> {
        self.state.lock().unwrap().issued_refresh.clone()
    }

    pub fn issued_access_tokens(&self) -> Vec<String> {
        self.state.lock().unwrap().issued_access.clone()
    }

    pub fn authorize_queries(&self) -> Vec<HashMap<String, String>> {
        self.state.lock().unwrap().authorize_queries.clone()
    }

    pub fn token_requests(&self) -> Vec<HashMap<String, String>> {
        self.state.lock().unwrap().token_requests.clone()
    }

    pub fn refresh_calls(&self) -> usize {
        self.token_requests()
            .iter()
            .filter(|r| r.get("grant_type").map(String::as_str) == Some("refresh_token"))
            .count()
    }

    /// From now on `refresh` refreshes, every time, to `access` (spec 975, R-13): an account a
    /// rig scenario starts signed in.
    pub fn fix_refresh(&self, refresh: &str, access: &str) {
        self.state
            .lock()
            .unwrap()
            .fixed
            .insert(refresh.to_owned(), access.to_owned());
    }

    pub fn revoked(&self) -> Vec<String> {
        self.state.lock().unwrap().revoked.clone()
    }

    // Spec 382: a server whose sign-in is discovered.

    /// The issuer this fake publishes, which a preset would pin.
    pub fn issuer(&self) -> String {
        self.base.clone()
    }

    /// The MCP server's URL, the resource the tokens are for.
    pub fn mcp_url(&self) -> String {
        format!("{}/mcp", self.base)
    }

    /// Accepts at the token endpoint only clients registered at `/register`, as Linear does.
    pub fn require_registered_clients(&self) {
        self.state.lock().unwrap().require_registered = true;
    }

    /// Forgets every registered client, so they get `invalid_client`.
    pub fn forget_clients(&self) {
        self.state.lock().unwrap().registered.clear();
    }

    /// The bodies of the registration requests, in order.
    pub fn registrations(&self) -> Vec<serde_json::Value> {
        self.state.lock().unwrap().registrations.clone()
    }

    pub fn discovery_hits(&self) -> Vec<String> {
        self.state.lock().unwrap().discovery_hits.clone()
    }

    pub fn set_resource_metadata_link(&self, link: &str) {
        self.state.lock().unwrap().resource_metadata_link = Some(link.to_owned());
    }

    pub fn set_resource(&self, resource: &str) {
        self.state.lock().unwrap().resource = Some(resource.to_owned());
    }

    pub fn set_authorization_servers(&self, servers: &[&str]) {
        self.state.lock().unwrap().authorization_servers =
            Some(servers.iter().map(|s| (*s).to_owned()).collect());
    }

    pub fn set_issuer(&self, issuer: &str) {
        self.state.lock().unwrap().issuer = Some(issuer.to_owned());
    }

    pub fn set_token_endpoint(&self, url: &str) {
        self.state.lock().unwrap().token_endpoint = Some(url.to_owned());
    }

    pub fn drop_s256(&self) {
        self.state.lock().unwrap().no_s256 = true;
    }

    pub fn drop_challenge_link(&self) {
        self.state.lock().unwrap().no_challenge_link = true;
    }

    pub fn set_iss(&self, iss: Iss) {
        self.state.lock().unwrap().iss = iss;
    }

    pub fn set_revoke_down(&self, down: bool) {
        self.state.lock().unwrap().revoke_down = down;
    }

    /// `/authorize` sends an unregistered client back with `error=invalid_client`.
    pub fn check_client_at_authorize(&self) {
        self.state.lock().unwrap().authorize_checks_client = true;
    }

    pub fn refuse_registration(&self) {
        self.state.lock().unwrap().refuse_registration = true;
    }

    pub fn strand_unknown_client_at_authorize(&self) {
        self.state.lock().unwrap().authorize_strands_unknown_client = true;
    }

    pub fn refuse_exchange(&self, refuse: bool) {
        self.state.lock().unwrap().refuse_exchange = refuse;
    }

    /// Tokens from now on start with `prefix`, so they differ from another fake server's.
    pub fn set_token_prefix(&self, prefix: &str) {
        self.state.lock().unwrap().prefix = prefix.to_owned();
    }

    /// Each refresh from now on also returns a new refresh token.
    pub fn rotate_refresh_tokens(&self) {
        self.state.lock().unwrap().rotate = true;
    }
}

impl State {
    fn token(&self, kind: &str, n: u32) -> String {
        let prefix = if self.prefix.is_empty() {
            "fake"
        } else {
            &self.prefix
        };
        format!("{prefix}-{kind}-{n}")
    }
}

pub fn pairs(query: &str) -> HashMap<String, String> {
    let url = Url::parse(&format!("http://x/?{query}")).unwrap();
    url.query_pairs().into_owned().collect()
}

pub fn reply(status: &str, extra_headers: &str, body: &str) -> String {
    format!(
        "HTTP/1.1 {status}\r\n{extra_headers}content-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
        body.len()
    )
}

fn invalid_grant() -> String {
    reply("400 Bad Request", "", r#"{"error":"invalid_grant"}"#)
}

async fn serve(mut stream: TcpStream, state: Arc<Mutex<State>>, base: String) {
    let (head, body) = read_request(&mut stream).await;
    let first = head.lines().next().unwrap_or_default().to_owned();
    let mut parts = first.split(' ');
    let method = parts.next().unwrap_or_default();
    let target = parts.next().unwrap_or_default();
    let (path, query) = target.split_once('?').unwrap_or((target, ""));

    let response = {
        let mut s = state.lock().unwrap();
        match (method, path) {
            ("GET", "/authorize") => {
                let q = pairs(query);
                s.authorize_queries.push(q.clone());
                let unknown = s.authorize_checks_client
                    && !q
                        .get("client_id")
                        .is_some_and(|id| s.registered.contains(id));
                let stranded = s.authorize_strands_unknown_client
                    && !q
                        .get("client_id")
                        .is_some_and(|id| s.registered.contains(id));
                if stranded {
                    reply("400 Bad Request", "", r#"{"error":"invalid_client"}"#)
                } else if unknown {
                    let mut location = Url::parse(&q["redirect_uri"]).unwrap();
                    location
                        .query_pairs_mut()
                        .append_pair("error", "invalid_client")
                        .append_pair("state", &q["state"]);
                    reply("302 Found", &format!("location: {location}\r\n"), "")
                } else if q.get("code_challenge_method").map(String::as_str) != Some("S256")
                    || q.get("response_type").map(String::as_str) != Some("code")
                {
                    reply("400 Bad Request", "", r#"{"error":"invalid_request"}"#)
                } else {
                    s.next += 1;
                    let code = format!("fake-code-{}", s.next);
                    let redirect_uri = q["redirect_uri"].clone();
                    s.grants.insert(
                        code.clone(),
                        Grant {
                            challenge: q["code_challenge"].clone(),
                            redirect_uri: redirect_uri.clone(),
                            scope: q.get("scope").cloned().unwrap_or_default(),
                        },
                    );
                    let mut location = Url::parse(&redirect_uri).unwrap();
                    location
                        .query_pairs_mut()
                        .append_pair("code", &code)
                        .append_pair("state", &q["state"]);
                    match s.iss {
                        Iss::Correct => {
                            let issuer = s.issuer.clone().unwrap_or_else(|| base.clone());
                            location.query_pairs_mut().append_pair("iss", &issuer);
                        }
                        Iss::Other => {
                            location
                                .query_pairs_mut()
                                .append_pair("iss", "https://other.example");
                        }
                        Iss::Missing => {}
                    }
                    reply("302 Found", &format!("location: {location}\r\n"), "")
                }
            }
            ("POST", "/token") => {
                let form = pairs(&body);
                s.token_requests.push(form.clone());
                let known = s
                    .client
                    .as_ref()
                    .is_none_or(|client| form.get("client_id") == Some(client))
                    && (!s.require_registered
                        || form
                            .get("client_id")
                            .is_some_and(|id| s.registered.contains(id)));
                let refused_exchange = s.refuse_exchange
                    && form.get("grant_type").map(String::as_str) == Some("authorization_code")
                    && form.get("code").is_some_and(|c| s.grants.contains_key(c));
                match form.get("grant_type").map(String::as_str) {
                    _ if refused_exchange => reply(
                        "401 Unauthorized",
                        "",
                        &serde_json::json!({
                            "error": "invalid_client",
                            "error_description": format!("{form:?}"),
                        })
                        .to_string(),
                    ),
                    // Echoes what it was sent, as a careless server might, so tests can show
                    // none of it reaches a message.
                    _ if !known => reply(
                        "401 Unauthorized",
                        "",
                        &serde_json::json!({
                            "error": "invalid_client",
                            "error_description": format!("{form:?}"),
                        })
                        .to_string(),
                    ),
                    Some("authorization_code") => {
                        let grant = s.grants.remove(form.get("code").map_or("", |c| c));
                        let asked = grant.as_ref().map(|g| g.scope.clone()).unwrap_or_default();
                        let ok = grant.is_some_and(|g| {
                            let verifier = form.get("code_verifier").map_or("", |v| v);
                            let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier));
                            challenge == g.challenge
                                && form.get("redirect_uri") == Some(&g.redirect_uri)
                        });
                        if ok {
                            s.next += 1;
                            let n = s.next;
                            let access = s.token("access", n);
                            let refresh = s.token("refresh", n);
                            s.refresh_tokens.insert(refresh.clone());
                            s.issued_refresh.push(refresh.clone());
                            s.issued_access.push(access.clone());
                            let mut body = serde_json::json!({
                                "access_token": access,
                                "expires_in": s.access_ttl,
                                "refresh_token": refresh,
                                "token_type": "Bearer",
                            });
                            match &s.granted {
                                Granted::Asked => body["scope"] = asked.into(),
                                Granted::These(scope) => body["scope"] = scope.clone().into(),
                                Granted::Missing => {}
                            }
                            if s.testing {
                                body["refresh_token_expires_in"] = 604_799.into();
                            }
                            reply("200 OK", "", &body.to_string())
                        } else {
                            invalid_grant()
                        }
                    }
                    Some("refresh_token") => {
                        let token = form.get("refresh_token").map_or("", |t| t);
                        if let Some(access) = s.fixed.get(token) {
                            let body = serde_json::json!({
                                "access_token": access,
                                "expires_in": s.access_ttl,
                                "token_type": "Bearer",
                            });
                            reply("200 OK", "", &body.to_string())
                        } else if s.refresh_tokens.contains(token) {
                            s.next += 1;
                            let access = s.token("access", s.next);
                            s.issued_access.push(access.clone());
                            let mut body = serde_json::json!({
                                "access_token": access,
                                "expires_in": s.access_ttl,
                                "token_type": "Bearer",
                            });
                            if s.rotate {
                                let refresh = s.token("refresh", s.next);
                                s.refresh_tokens.insert(refresh.clone());
                                s.issued_refresh.push(refresh.clone());
                                body["refresh_token"] = refresh.into();
                            }
                            reply("200 OK", "", &body.to_string())
                        } else {
                            invalid_grant()
                        }
                    }
                    _ => reply(
                        "400 Bad Request",
                        "",
                        r#"{"error":"unsupported_grant_type"}"#,
                    ),
                }
            }
            ("POST", "/revoke") if s.revoke_down => {
                s.revoked.push(String::new());
                reply("503 Service Unavailable", "", "{}")
            }
            ("POST", "/revoke") => {
                let form = pairs(&body);
                let token = form.get("token").cloned().unwrap_or_default();
                s.refresh_tokens.remove(&token);
                s.revoked.push(token);
                reply("200 OK", "", "{}")
            }
            ("POST", "/mcp") => {
                s.discovery_hits.push("POST /mcp".to_owned());
                let link = s
                    .resource_metadata_link
                    .clone()
                    .unwrap_or_else(|| format!("{base}/.well-known/oauth-protected-resource/mcp"));
                let challenge = if s.no_challenge_link {
                    "www-authenticate: Bearer realm=\"OAuth\"\r\n".to_owned()
                } else {
                    format!(
                        "www-authenticate: Bearer realm=\"OAuth\", resource_metadata=\"{link}\", scope=\"read write\"\r\n"
                    )
                };
                reply(
                    "401 Unauthorized",
                    &challenge,
                    r#"{"error":"invalid_token"}"#,
                )
            }
            ("GET", "/.well-known/oauth-protected-resource/mcp") => {
                s.discovery_hits.push(format!("GET {path}"));
                let body = serde_json::json!({
                    "resource": s.resource.clone().unwrap_or_else(|| format!("{base}/mcp")),
                    "authorization_servers": s
                        .authorization_servers
                        .clone()
                        .unwrap_or_else(|| vec![base.clone()]),
                    "scopes_supported": ["read", "write"],
                    "bearer_methods_supported": ["header"],
                });
                reply("200 OK", "", &body.to_string())
            }
            ("GET", "/.well-known/oauth-authorization-server") => {
                s.discovery_hits.push(format!("GET {path}"));
                let methods: Vec<&str> = if s.no_s256 {
                    vec!["plain"]
                } else {
                    vec!["S256"]
                };
                let body = serde_json::json!({
                    "issuer": s.issuer.clone().unwrap_or_else(|| base.clone()),
                    "authorization_endpoint": format!("{base}/authorize"),
                    "token_endpoint": s.token_endpoint.clone().unwrap_or_else(|| format!("{base}/token")),
                    "registration_endpoint": format!("{base}/register"),
                    "revocation_endpoint": format!("{base}/revoke"),
                    "response_types_supported": ["code"],
                    "grant_types_supported": ["authorization_code", "refresh_token"],
                    "code_challenge_methods_supported": methods,
                    "token_endpoint_auth_methods_supported": ["client_secret_basic", "client_secret_post", "none"],
                    "authorization_response_iss_parameter_supported": true,
                    "scopes_supported": ["read", "write"],
                });
                reply("200 OK", "", &body.to_string())
            }
            ("POST", "/register") if s.refuse_registration => {
                s.registrations.push(serde_json::Value::Null);
                let answer = serde_json::json!({
                    "error": "invalid_client_metadata",
                    "error_description": body,
                });
                reply("400 Bad Request", "", &answer.to_string())
            }
            ("POST", "/register") => {
                let request: serde_json::Value =
                    serde_json::from_str(&body).unwrap_or(serde_json::Value::Null);
                s.registrations.push(request.clone());
                s.next += 1;
                let client_id = format!("fake-registered-client-{}", s.next);
                s.registered.insert(client_id.clone());
                let mut answer = request;
                answer["client_id"] = client_id.into();
                answer["client_id_issued_at"] = 1_764_720_000.into();
                reply("201 Created", "", &answer.to_string())
            }
            _ => reply("404 Not Found", "", "{}"),
        }
    };
    let record = state.lock().unwrap().record.clone();
    if let Some(record) = record {
        let status = response
            .split(' ')
            .nth(1)
            .and_then(|code| code.parse().ok())
            .unwrap_or_default();
        record.push(
            method,
            path,
            status,
            &serde_json::Value::Null,
            &Marks::default(),
        );
    }
    let _ = stream.write_all(response.as_bytes()).await;
    let _ = stream.shutdown().await;
}

/// Reads the head and, going by `content-length`, the whole body.
pub async fn read_request(stream: &mut TcpStream) -> (String, String) {
    let mut received = Vec::new();
    let mut chunk = [0u8; 8192];
    loop {
        if let Some(head_end) = received.windows(4).position(|w| w == b"\r\n\r\n") {
            let head = String::from_utf8_lossy(&received[..head_end]).to_string();
            let body_len = head
                .to_lowercase()
                .lines()
                .find_map(|line| line.strip_prefix("content-length:").map(str::to_owned))
                .map_or(0, |value| value.trim().parse::<usize>().unwrap());
            if received.len() >= head_end + 4 + body_len {
                let body =
                    String::from_utf8_lossy(&received[head_end + 4..head_end + 4 + body_len])
                        .to_string();
                return (head, body);
            }
        }
        match stream.read(&mut chunk).await {
            Ok(0) | Err(_) => {
                return (
                    String::from_utf8_lossy(&received).to_string(),
                    String::new(),
                );
            }
            Ok(n) => received.extend_from_slice(&chunk[..n]),
        }
    }
}
