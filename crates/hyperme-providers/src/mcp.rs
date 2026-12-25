//! The remote MCP client with accounts (specs/97-google-connectors, slice 3): one `rmcp`
//! streamable HTTP session per account and server, with the account's OAuth access token as
//! its bearer token. Nothing here knows a service: the server is a URL from a preset.
//!
//! - A token that has expired on our side is refreshed before the request; a 401 from the
//!   server refreshes it and retries the request once (R-10).
//! - Refreshes for one account run one at a time, so calls that find the token expired
//!   together share one refresh (#121).
//! - A refused refresh token ends in [`ConnectorError::SignInAgain`], with no retry loop.
//! - Every request is counted per account, day and server (R-20).
//! - A call checks the caller's tool allowlist before anything is sent, so a sync job limited
//!   to read tools cannot call a write tool (R-22, AC-10).
//! - A server may answer a call with "input required": an approval the user gives through a
//!   form of choices (specs/166-gmail-approvals). Each call has an [`Approver`]; the client
//!   sends back only the user's choice, with the server's state unchanged, and never answers
//!   for the user (R-2, R-7). Form elicitation is declared only to stateless servers (R-1a).

use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use hyperme_core::approval::{Approval, ApprovalAsk, Approver, Choice, Unattended};
use hyperme_core::commands::tools::ListedTool;
use hyperme_core::connectors::RequestLog;
use hyperme_core::health::ServerState;
use hyperme_core::secrets::SecretStore;
use hyperme_core::sync::SyncError;
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ClientConfig, ElicitRequestParams,
    ElicitResult, ElicitationCapability, EnumSchema, FormElicitationCapability, InputRequest,
    InputResponses, JsonObject, PrimitiveSchemaDefinition, ProtocolVersion, SingleSelectEnumSchema,
    Tool,
};
use rmcp::service::{
    ClientInitializeError, ClientLifecycleMode, ClientServiceExt, RequestContext, RunningService,
};
use rmcp::transport::StreamableHttpClientTransport;
use rmcp::transport::streamable_http_client::{
    InsufficientScopeError, StreamableHttpClientTransportConfig,
};
use rmcp::{ClientHandler, ErrorData, Peer, RoleClient, ServiceError};
use time::Date;
use tokio::sync::Mutex;

use crate::chat::direct_on_this_mac;
use crate::oauth::{AccessToken, OAuthClient, OAuthError};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// At most this many retries of one call after "input required" (R-3).
const MAX_RETRIES: usize = 3;

/// Why a connector request failed. Never carries a token.
#[derive(Debug)]
pub enum ConnectorError {
    /// The tool is not in the caller's allowlist; nothing was sent.
    NotAllowed(String),
    /// The account's refresh token was refused: mark it "Sign in again" (R-10).
    SignInAgain,
    /// The server refused a freshly refreshed token too.
    Unauthorized,
    /// The token lacks a scope the tool needs: an HTTP 403 for an insufficient scope, before any
    /// tool answer, as Google's Calendar server answers `create_event` without the write scope
    /// (spec 232, B1). Only a new sign-in that grants the scope helps; never retried. Carries
    /// the transport's reason, so a pull can fail with the same words as before.
    ScopeMissing(String),
    /// Signing in or refreshing failed for another reason.
    Auth(OAuthError),
    /// The server answered the request with an MCP error.
    Server(String),
    /// The server could not be reached, or the session failed, after a request may have been
    /// sent: a write that ends here may have been made.
    Transport(String),
    /// No session could be opened (no connection, a refused connection, a timeout or an error
    /// before any tool call): nothing was sent (spec 232 R-31; review of PR 517).
    Unreachable(String),
    /// The request counter could not be written.
    Count(String),
    /// The server asked for an approval and nobody answered: unattended, Esc or a timeout
    /// (specs/166, R-7, R-9). Carries the tool's name only.
    ApprovalNeeded(String),
    /// The user refused the call (specs/166, R-15).
    Denied(String),
    /// The server's admin policy blocks the tool (specs/166, R-16).
    AdminBlocked(String),
    /// The server asked for input HyperMe can't show as a card (specs/166, R-12).
    UnsupportedInput(String),
    /// The server kept asking past the retry limit (specs/166, R-3).
    TooManyRounds(String),
}

impl fmt::Display for ConnectorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ConnectorError::NotAllowed(tool) => {
                write!(f, "the tool {tool} is not allowed here")
            }
            ConnectorError::SignInAgain => write!(f, "the account needs a new sign-in"),
            ConnectorError::Unauthorized => {
                write!(f, "the server refused the account's access")
            }
            ConnectorError::ScopeMissing(_) => {
                write!(
                    f,
                    "the account's sign-in does not allow this: sign in again"
                )
            }
            ConnectorError::Auth(error) => write!(f, "{error}"),
            ConnectorError::Server(reason) => write!(f, "the server answered: {reason}"),
            ConnectorError::Transport(reason) | ConnectorError::Unreachable(reason) => {
                write!(f, "could not reach the server: {reason}")
            }
            ConnectorError::Count(reason) => write!(f, "request count: {reason}"),
            ConnectorError::ApprovalNeeded(tool) => write!(f, "{tool} needs your OK"),
            ConnectorError::Denied(tool) => write!(f, "{tool} was not allowed"),
            ConnectorError::AdminBlocked(tool) => write!(f, "{tool} is blocked by your admin"),
            ConnectorError::UnsupportedInput(tool) => {
                write!(f, "{tool} asked for input HyperMe can't show yet")
            }
            ConnectorError::TooManyRounds(tool) => {
                write!(f, "{tool} kept asking for input")
            }
        }
    }
}

impl std::error::Error for ConnectorError {}

impl From<OAuthError> for ConnectorError {
    fn from(error: OAuthError) -> Self {
        match error {
            OAuthError::SignInAgain => ConnectorError::SignInAgain,
            other => ConnectorError::Auth(other),
        }
    }
}

/// Where an account's access token comes from.
enum Source {
    /// A refresh token in the keychain, exchanged at the provider (Google).
    Refresh(Arc<OAuthClient>),
    /// The access token itself in the keychain: a device-flow or pasted token that does not
    /// expire (#339). When the provider also gave a refresh token it is kept at
    /// `<account>#refresh` and renewed with this client.
    Stored(Option<Arc<OAuthClient>>),
}

/// One signed-in account: its token in the keychain and its access token in memory.
/// Share one per account (an `Arc`) between that account's servers, so they share the token
/// and its refresh lock.
pub struct AccountAuth {
    source: Source,
    store: Arc<dyn SecretStore + Send + Sync>,
    account: String,
    /// The current access token. The lock is held across a refresh, which makes it the
    /// account's refresh lock.
    token: Mutex<Option<AccessToken>>,
}

impl fmt::Debug for AccountAuth {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AccountAuth")
            .field("account", &self.account)
            .finish_non_exhaustive()
    }
}

impl AccountAuth {
    /// `account` is the keychain account of the refresh token, such as `google:personal`.
    pub fn new(
        oauth: Arc<OAuthClient>,
        store: Arc<dyn SecretStore + Send + Sync>,
        account: &str,
    ) -> Self {
        AccountAuth {
            source: Source::Refresh(oauth),
            store,
            account: account.to_owned(),
            token: Mutex::new(None),
        }
    }

    /// An account whose keychain item is the access token itself (#339). `refresh` renews it
    /// from `<account>#refresh` when the provider gave a refresh token; without one, a token
    /// the server refuses means a new sign-in.
    pub fn stored(
        store: Arc<dyn SecretStore + Send + Sync>,
        account: &str,
        refresh: Option<Arc<OAuthClient>>,
    ) -> Self {
        AccountAuth {
            source: Source::Stored(refresh),
            store,
            account: account.to_owned(),
            token: Mutex::new(None),
        }
    }

    /// The keychain item of a stored account's refresh token.
    pub fn refresh_item(account: &str) -> String {
        format!("{account}#refresh")
    }

    /// Starts with the access token a sign-in just returned, saving a refresh.
    pub fn with_token(self, token: AccessToken) -> Self {
        AccountAuth {
            token: Mutex::new(Some(token)),
            ..self
        }
    }

    pub fn account(&self) -> &str {
        &self.account
    }

    /// A token good for now, refreshed first if it has expired.
    pub async fn token(&self) -> Result<AccessToken, OAuthError> {
        let mut current = self.token.lock().await;
        let token = match &self.source {
            Source::Refresh(oauth) => {
                oauth
                    .fresh_token(&*self.store, &self.account, current.as_ref())
                    .await?
            }
            Source::Stored(_) => match current.as_ref() {
                Some(token) if token.is_fresh() => token.clone(),
                _ => AccessToken::lasting(
                    self.store
                        .get(&self.account)?
                        .ok_or(OAuthError::NotSignedIn)?,
                ),
            },
        };
        *current = Some(token.clone());
        Ok(token)
    }

    /// The access token held in memory while it is still fresh, else `None` (spec 382 R-32):
    /// never a refresh, never the token endpoint, and never a wait on a refresh in progress.
    /// A stored token (GitHub's) is the keychain item itself, read as it is, which renews
    /// nothing.
    pub fn cached(&self) -> Option<AccessToken> {
        let current = self.token.try_lock().ok()?;
        let held = current.as_ref().filter(|t| t.is_fresh()).cloned();
        match &self.source {
            Source::Refresh(_) => held,
            Source::Stored(_) => held.or_else(|| {
                self.store
                    .get(&self.account)
                    .ok()
                    .flatten()
                    .map(AccessToken::lasting)
            }),
        }
    }

    /// A new token after the server refused `rejected`. When another call has already
    /// replaced it while this one waited for the lock, that token is used instead.
    pub async fn renew(&self, rejected: &AccessToken) -> Result<AccessToken, OAuthError> {
        let mut current = self.token.lock().await;
        if let Some(token) = current.as_ref()
            && token.secret() != rejected.secret()
            && token.is_fresh()
        {
            return Ok(token.clone());
        }
        let token = match &self.source {
            Source::Refresh(oauth) => oauth.refresh(&*self.store, &self.account).await?,
            // A new sign-in may have stored a newer token since this one was cached.
            Source::Stored(_)
                if self
                    .store
                    .get(&self.account)?
                    .is_some_and(|stored| stored != rejected.secret()) =>
            {
                AccessToken::lasting(self.store.get(&self.account)?.unwrap_or_default())
            }
            Source::Stored(Some(oauth)) => {
                let item = Self::refresh_item(&self.account);
                let renewed = match oauth.refresh(&*self.store, &item).await {
                    Ok(token) => token,
                    // A provider that wants a secret for the refresh refuses the client alone:
                    // only a new sign-in helps.
                    Err(OAuthError::Provider { .. } | OAuthError::NotSignedIn) => {
                        return Err(OAuthError::SignInAgain);
                    }
                    Err(other) => return Err(other),
                };
                self.store.set(&self.account, renewed.secret())?;
                renewed
            }
            Source::Stored(None) => return Err(OAuthError::SignInAgain),
        };
        *current = Some(token.clone());
        Ok(token)
    }
}

/// An open MCP session and the token it was opened with.
struct Session {
    service: RunningService<RoleClient, HyperClient>,
    token: AccessToken,
}

/// A request the client sends.
enum Request<'a> {
    ListTools,
    CallTool(&'a CallToolRequestParams),
}

enum Reply {
    Tools(Vec<Tool>),
    Called(CallToolResponse),
}

/// How one attempt failed: an authorization failure is retried once with a new token.
enum Failure {
    Unauthorized(AccessToken),
    Other(ConnectorError),
}

impl From<ConnectorError> for Failure {
    fn from(error: ConnectorError) -> Self {
        Failure::Other(error)
    }
}

/// The local day for the request counter; the app passes the local clock.
pub type Today = Arc<dyn Fn() -> Date + Send + Sync>;

/// One remote MCP server reached as one account.
pub struct RemoteServer {
    /// The server's id in the preset, such as `gmail`; the counter's `server`.
    id: String,
    url: String,
    auth: Arc<AccountAuth>,
    log: Arc<dyn RequestLog>,
    today: Today,
    http: reqwest::Client,
    session: Mutex<Option<Session>>,
    /// Set once a server has refused `server/discover`: it then gets `initialize` with no
    /// elicitation declared (R-1a).
    legacy: std::sync::atomic::AtomicBool,
    /// What each tool costs in quota units; others cost 1 (R-20).
    units: std::collections::BTreeMap<String, u32>,
}

impl fmt::Debug for RemoteServer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RemoteServer")
            .field("id", &self.id)
            .field("url", &self.url)
            .field("account", &self.auth.account)
            .finish_non_exhaustive()
    }
}

/// Follows a redirect only within the server's own origin (scheme, host and port), so a
/// redirect can never carry the bearer token or a tool call to another host (coordinator's
/// review of PR 342). Up to 10, as before.
fn same_origin(url: &str) -> reqwest::redirect::Policy {
    let origin = reqwest::Url::parse(url).ok().map(|u| u.origin());
    reqwest::redirect::Policy::custom(move |attempt| {
        let same = origin
            .as_ref()
            .is_some_and(|origin| attempt.url().origin() == *origin);
        if !same || attempt.previous().len() >= 10 {
            attempt.stop()
        } else {
            attempt.follow()
        }
    })
}

/// The HTTP client for the server at `url`, on `builder`. A connector on this Mac gets the user's
/// words too, so it uses no proxy (issue #1407).
fn client(url: &str, builder: reqwest::ClientBuilder) -> reqwest::Result<reqwest::Client> {
    direct_on_this_mac(builder, url)
        .connect_timeout(CONNECT_TIMEOUT)
        .redirect(same_origin(url))
        .build()
}

impl RemoteServer {
    pub fn new(
        id: &str,
        url: &str,
        auth: Arc<AccountAuth>,
        log: Arc<dyn RequestLog>,
        today: Today,
    ) -> Self {
        let http = client(url, reqwest::Client::builder()).unwrap_or_default();
        RemoteServer {
            id: id.to_owned(),
            url: url.to_owned(),
            auth,
            log,
            today,
            http,
            session: Mutex::new(None),
            legacy: std::sync::atomic::AtomicBool::new(false),
            units: std::collections::BTreeMap::new(),
        }
    }

    /// Counts each tool's calls at its cost in units, from the preset (R-20).
    pub fn with_units(self, units: std::collections::BTreeMap<String, u32>) -> Self {
        RemoteServer { units, ..self }
    }

    /// Every tool the server offers.
    pub async fn list_tools(&self) -> Result<Vec<Tool>, ConnectorError> {
        match self.send(Request::ListTools).await? {
            Reply::Tools(tools) => Ok(tools),
            Reply::Called(_) => Err(ConnectorError::Transport("unexpected reply".to_owned())),
        }
    }

    /// Every tool the server offers, as voice commands take them (specs/27-voice-commands,
    /// R-7): the registry in `hyperme_core::commands::tools` gives each its class.
    pub async fn list_command_tools(&self) -> Result<Vec<ListedTool>, ConnectorError> {
        Ok(self.list_tools().await?.iter().map(listed_tool).collect())
    }

    /// Calls `name` if it is in `allowlist`, the tools this caller may use. Nobody is there to
    /// answer an approval, so a call that needs one ends in
    /// [`ConnectorError::ApprovalNeeded`].
    pub async fn call_tool(
        &self,
        name: &str,
        arguments: Option<JsonObject>,
        allowlist: &[String],
    ) -> Result<CallToolResult, ConnectorError> {
        self.call_tool_with(name, arguments, allowlist, &Unattended)
            .await
    }

    /// Calls `name` if it is in `allowlist`; when the server asks for an approval, `approver`
    /// answers it (specs/166, R-2 to R-5a).
    pub async fn call_tool_with(
        &self,
        name: &str,
        arguments: Option<JsonObject>,
        allowlist: &[String],
        approver: &dyn Approver,
    ) -> Result<CallToolResult, ConnectorError> {
        if !allowlist.iter().any(|allowed| allowed == name) {
            return Err(ConnectorError::NotAllowed(name.to_owned()));
        }
        let mut params = CallToolRequestParams::new(name.to_owned());
        if let Some(arguments) = arguments {
            params = params.with_arguments(arguments);
        }
        let mut deny_sent = false;
        let mut state_only = 0u32;
        for round in 0..=MAX_RETRIES {
            let response = match self.send(Request::CallTool(&params)).await? {
                Reply::Called(response) => response,
                Reply::Tools(_) => {
                    return Err(ConnectorError::Transport("unexpected reply".to_owned()));
                }
            };
            let asked = match response {
                CallToolResponse::Complete(result) => return finish(name, result, deny_sent),
                CallToolResponse::InputRequired(asked) => asked,
                _ => return Err(ConnectorError::Server("unexpected answer".to_owned())),
            };
            if round == MAX_RETRIES {
                return Err(ConnectorError::TooManyRounds(name.to_owned()));
            }
            let requests = asked.input_requests.unwrap_or_default();
            if requests.is_empty() {
                // The server sheds load: send the state back after a pause, asking nobody (R-2a).
                let Some(state) = asked.request_state else {
                    return Err(ConnectorError::Server(
                        "input required, nothing asked".to_owned(),
                    ));
                };
                tokio::time::sleep(Duration::from_secs(1 << state_only.min(1))).await;
                state_only += 1;
                params.input_responses = None;
                params.request_state = Some(state);
                continue;
            }
            // Every form is read before anyone is asked, so no choice is thrown away (R-12).
            let forms = requests
                .iter()
                .map(|(key, request)| Ok((key.clone(), Form::read(request, name)?)))
                .collect::<Result<Vec<_>, ConnectorError>>()?;
            let mut responses = InputResponses::new();
            for (key, form) in forms {
                let ask = ApprovalAsk {
                    account: self.auth.account.clone(),
                    server: self.id.clone(),
                    tool: name.to_owned(),
                    title: form.title,
                    message: form.message,
                    choices: form.choices.clone(),
                };
                let value = match approver.answer(ask).await {
                    Approval::NoAnswer => {
                        return Err(ConnectorError::ApprovalNeeded(name.to_owned()));
                    }
                    Approval::Choice(value) => value,
                };
                let Some(choice) = form.choices.iter().find(|c| c.value == value) else {
                    return Err(ConnectorError::UnsupportedInput(name.to_owned()));
                };
                deny_sent |= choice.is_deny();
                responses.insert(
                    key,
                    serde_json::json!({
                        "action": "accept",
                        "content": { form.property: value },
                    }),
                );
            }
            params.input_responses = Some(responses);
            params.request_state = asked.request_state;
        }
        Err(ConnectorError::TooManyRounds(name.to_owned()))
    }

    /// Calls `name` with the account's cached access token only (spec 382 R-32): `Ok(None)`,
    /// skipped, when there is no fresh token or the server refuses it (`401`). It never
    /// refreshes or renews a token, so a search cut off at any point can never cut a refresh
    /// that rotates a refresh token. For reads beside a card (similar issues); `allowlist` as
    /// [`call_tool`](Self::call_tool).
    pub async fn call_tool_cached(
        &self,
        name: &str,
        arguments: Option<JsonObject>,
        allowlist: &[String],
    ) -> Result<Option<CallToolResult>, ConnectorError> {
        if !allowlist.iter().any(|allowed| allowed == name) {
            return Err(ConnectorError::NotAllowed(name.to_owned()));
        }
        let Some(token) = self.auth.cached() else {
            return Ok(None);
        };
        let peer = match self.session_with(&token).await {
            Ok(peer) => peer,
            Err(Failure::Unauthorized(_)) => return Ok(None),
            Err(Failure::Other(error)) => return Err(error),
        };
        let units = self.units.get(name).copied().unwrap_or(1);
        self.log
            .record(&self.auth.account, (self.today)(), &self.id, units)
            .map_err(ConnectorError::Count)?;
        let mut params = CallToolRequestParams::new(name.to_owned());
        if let Some(arguments) = arguments {
            params = params.with_arguments(arguments);
        }
        match peer.call_tool_once(params).await {
            Ok(CallToolResponse::Complete(result)) => Ok(Some(result)),
            Ok(_) => Err(ConnectorError::Server("unexpected answer".to_owned())),
            Err(error) if error.is_authorization_required() => Ok(None),
            Err(error) => Err(service_error(error)),
        }
    }

    /// The account's cached access token (R-32), as
    /// [`call_tool_cached`](Self::call_tool_cached) reads it. A stored token (GitHub's) is a
    /// Keychain read: call this off the async threads.
    pub fn cached_token(&self) -> Option<AccessToken> {
        self.auth.cached()
    }

    /// Opens the session with `token`, read by [`cached_token`](Self::cached_token), and calls
    /// no tool: `Ok(false)`, skipped, with no token or when the server refuses it (R-32). The
    /// open session is kept for the next call (#476). Nothing is counted and no words are sent.
    pub async fn open_with(&self, token: Option<AccessToken>) -> Result<bool, ConnectorError> {
        let Some(token) = token else {
            return Ok(false);
        };
        match self.session_with(&token).await {
            Ok(_) => Ok(true),
            Err(Failure::Unauthorized(_)) => Ok(false),
            Err(Failure::Other(error)) => Err(error),
        }
    }

    /// Sends `request`; on an authorization failure, renews the token and tries once more.
    async fn send(&self, request: Request<'_>) -> Result<Reply, ConnectorError> {
        match self.attempt(&request, None).await {
            Ok(reply) => Ok(reply),
            Err(Failure::Other(error)) => Err(error),
            Err(Failure::Unauthorized(rejected)) => {
                match self.attempt(&request, Some(&rejected)).await {
                    Ok(reply) => Ok(reply),
                    Err(Failure::Other(error)) => Err(error),
                    Err(Failure::Unauthorized(_)) => Err(ConnectorError::Unauthorized),
                }
            }
        }
    }

    async fn attempt(
        &self,
        request: &Request<'_>,
        rejected: Option<&AccessToken>,
    ) -> Result<Reply, Failure> {
        let (peer, token) = self.connect(rejected).await?;
        let units = match request {
            Request::CallTool(params) => self.units.get(params.name.as_ref()).copied().unwrap_or(1),
            Request::ListTools => 1,
        };
        self.log
            .record(&self.auth.account, (self.today)(), &self.id, units)
            .map_err(ConnectorError::Count)?;
        let result = match request {
            Request::ListTools => peer.list_all_tools().await.map(Reply::Tools),
            Request::CallTool(params) => peer
                .call_tool_once((*params).clone())
                .await
                .map(Reply::Called),
        };
        result.map_err(|error| {
            if error.is_authorization_required() {
                Failure::Unauthorized(token)
            } else {
                Failure::Other(service_error(error))
            }
        })
    }

    /// The open session, or a new one when there is none, it closed, or the account's token
    /// changed since it was opened.
    async fn connect(
        &self,
        rejected: Option<&AccessToken>,
    ) -> Result<(Peer<RoleClient>, AccessToken), Failure> {
        let token = match rejected {
            Some(rejected) => self.auth.renew(rejected).await,
            None => self.auth.token().await,
        }
        .map_err(ConnectorError::from)?;
        let peer = self.session_with(&token).await?;
        Ok((peer, token))
    }

    /// The open session if it was opened with `token`, else a new one with it.
    async fn session_with(&self, token: &AccessToken) -> Result<Peer<RoleClient>, Failure> {
        let mut session = self.session.lock().await;
        if let Some(open) = session.as_ref()
            && open.token.secret() == token.secret()
            && !open.service.is_closed()
        {
            return Ok(open.service.peer().clone());
        }
        if let Some(old) = session.take() {
            // Ends the old session; its DELETE may fail with the old token, which is fine.
            let _ = old.service.cancel().await;
        }
        let service = self.open(token).await?;
        let peer = service.peer().clone();
        *session = Some(Session {
            service,
            token: token.clone(),
        });
        Ok(peer)
    }
}

/// Which kept client: one account's server of one connector, at one address.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct KeptKey {
    pub account: String,
    pub connector: String,
    pub server: String,
    pub url: String,
}

/// Clients kept between the reads beside a card (spec 382 R-27's similar-issues search), so a
/// read after the first reuses the open session: one request instead of opening a session first
/// (#476). A read that fails or is skipped drops its client, so the next starts clean; a client
/// unused for `idle` is dropped, which ends its session, so nothing stays open or reconnecting
/// while nobody reads (review of PR 492). Dropping the last handle cancels the session.
#[derive(Debug)]
pub struct KeptServers {
    idle: Duration,
    kept: std::sync::Mutex<std::collections::HashMap<KeptKey, Kept>>,
}

#[derive(Debug)]
struct Kept {
    client: Arc<RemoteServer>,
    used: std::time::Instant,
}

impl KeptServers {
    pub fn new(idle: Duration) -> Self {
        KeptServers {
            idle,
            kept: std::sync::Mutex::new(std::collections::HashMap::new()),
        }
    }

    fn kept(&self) -> std::sync::MutexGuard<'_, std::collections::HashMap<KeptKey, Kept>> {
        self.kept.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// How many clients are kept now.
    pub fn len(&self) -> usize {
        self.kept().len()
    }

    pub fn is_empty(&self) -> bool {
        self.kept().is_empty()
    }

    /// The kept client for `key`, or a new one from `build`, then kept. `build` runs outside the
    /// lock and may block (a Keychain read): call this off the async threads.
    pub fn client<E>(
        &self,
        key: &KeptKey,
        build: impl FnOnce() -> Result<RemoteServer, E>,
    ) -> Result<Arc<RemoteServer>, E> {
        if let Some(kept) = self.kept().get_mut(key) {
            kept.used = std::time::Instant::now();
            return Ok(kept.client.clone());
        }
        let client = Arc::new(build()?);
        let mut all = self.kept();
        let kept = all.entry(key.clone()).or_insert(Kept {
            client,
            used: std::time::Instant::now(),
        });
        Ok(kept.client.clone())
    }

    /// [`RemoteServer::call_tool_cached`] on `client`, the kept client of `key`, with `name` as
    /// the only tool allowed. Anything but an answer drops the client; an answer keeps it
    /// another `idle`, after which it is dropped unless used again.
    pub async fn call_tool_cached(
        self: &Arc<Self>,
        key: &KeptKey,
        client: &Arc<RemoteServer>,
        name: &str,
        arguments: Option<JsonObject>,
    ) -> Result<Option<CallToolResult>, ConnectorError> {
        let result = client
            .call_tool_cached(name, arguments, &[name.to_owned()])
            .await;
        self.settle(key, client, matches!(result, Ok(Some(_))));
        result
    }

    /// Opens `client`'s session ahead of its first read (#476): when the router recognizes a
    /// ticket, so the session is open by the time the ticket is planned and its similar search
    /// runs. `token` is [`RemoteServer::cached_token`], read off the async threads. `Ok(true)`
    /// when it opened; like a read, anything else drops the client, and an open session is kept
    /// another `idle`.
    pub async fn warm(
        self: &Arc<Self>,
        key: &KeptKey,
        client: &Arc<RemoteServer>,
        token: Option<AccessToken>,
    ) -> Result<bool, ConnectorError> {
        let result = client.open_with(token).await;
        self.settle(key, client, matches!(result, Ok(true)));
        result
    }

    /// After a read or a warm-up on `client`: kept another `idle` when it `worked`, else
    /// dropped. A client already replaced under `key` is left alone.
    fn settle(self: &Arc<Self>, key: &KeptKey, client: &Arc<RemoteServer>, worked: bool) {
        let mut all = self.kept();
        let ours = all
            .get(key)
            .is_some_and(|kept| Arc::ptr_eq(&kept.client, client));
        if !ours {
            return;
        }
        if worked {
            if let Some(kept) = all.get_mut(key) {
                kept.used = std::time::Instant::now();
            }
            drop(all);
            self.drop_when_idle();
        } else {
            all.remove(key);
        }
    }

    /// After `idle`, drops every client unused for that long.
    fn drop_when_idle(self: &Arc<Self>) {
        let (cache, idle) = (Arc::downgrade(self), self.idle);
        tokio::spawn(async move {
            tokio::time::sleep(idle).await;
            if let Some(cache) = cache.upgrade() {
                cache.kept().retain(|_, kept| kept.used.elapsed() < idle);
            }
        });
    }

    /// Drops every kept client of `account`: after a new sign-in or a disconnect.
    pub fn forget_account(&self, account: &str) {
        self.kept().retain(|key, _| key.account != account);
    }
}

impl RemoteServer {
    /// Opens a session. Google's servers answer `initialize` with "Method not supported":
    /// they speak the stateless lifecycle (`server/discover`), which carries the form
    /// elicitation declaration on every request (R-1). A server that refuses
    /// `server/discover` gets `initialize` with nothing declared, so it never asks (R-1a);
    /// that is remembered, so it costs one extra request once.
    async fn open(
        &self,
        token: &AccessToken,
    ) -> Result<RunningService<RoleClient, HyperClient>, Failure> {
        use std::sync::atomic::Ordering;
        let failed = |error: ClientInitializeError| {
            if error.is_authorization_required() {
                Failure::Unauthorized(token.clone())
            } else {
                Failure::Other(initialize_error(error))
            }
        };
        if !self.legacy.load(Ordering::Relaxed) {
            let discover = ClientLifecycleMode::Discover {
                preferred_versions: vec![ProtocolVersion::LATEST],
            };
            let opened = tokio::time::timeout(
                CONNECT_TIMEOUT,
                (HyperClient { declare: true })
                    .serve_with_lifecycle(self.transport(token), discover),
            )
            .await
            .map_err(|_| {
                Failure::Other(ConnectorError::Unreachable(
                    "server/discover timed out".to_owned(),
                ))
            })?;
            match opened {
                Ok(service) => return Ok(service),
                // Only a server that does not know `server/discover` is older; a network
                // error, a 5xx or any other refusal is returned as it is (R-1a).
                Err(ClientInitializeError::JsonRpcError(data))
                    if data.code == rmcp::model::ErrorCode::METHOD_NOT_FOUND =>
                {
                    self.legacy.store(true, Ordering::Relaxed);
                }
                Err(error) => return Err(failed(error)),
            }
        }
        (HyperClient { declare: false })
            .serve_with_lifecycle(self.transport(token), ClientLifecycleMode::Initialize)
            .await
            .map_err(failed)
    }

    fn transport(&self, token: &AccessToken) -> StreamableHttpClientTransport<reqwest::Client> {
        let config = StreamableHttpClientTransportConfig::with_uri(self.url.as_str())
            .auth_header(token.secret());
        StreamableHttpClientTransport::with_client(self.http.clone(), config)
    }
}

/// HyperMe's side of a session. It declares form elicitation only when told to (stateless
/// servers, R-1, R-1a), and answers a server-to-client `elicitation/create` with an error,
/// never a decline: approvals come only through "input required" answers, where the call's
/// approver decides (R-7).
#[derive(Debug, Clone, Copy)]
struct HyperClient {
    declare: bool,
}

impl ClientHandler for HyperClient {
    fn get_info(&self) -> ClientConfig {
        let mut info = ClientConfig::default();
        // Servers show this name when they ask the user ("Allow HyperMe to use ..."); rmcp's
        // default is its own name (live check, specs/166).
        info.client_info = rmcp::model::Implementation::new("HyperMe", env!("CARGO_PKG_VERSION"));
        if self.declare {
            info.capabilities.elicitation =
                Some(ElicitationCapability::new().with_form(FormElicitationCapability::new()));
        }
        info
    }

    fn create_elicitation(
        &self,
        _request: ElicitRequestParams,
        _context: RequestContext<RoleClient>,
    ) -> impl Future<Output = Result<ElicitResult, ErrorData>> + Send + '_ {
        std::future::ready(Err(ErrorData::method_not_found::<
            rmcp::model::ElicitationCreateRequestMethod,
        >()))
    }
}

/// One approval form, read from an input request (R-10, R-12).
struct Form {
    /// The schema's one property, which the answer's `content` is keyed by.
    property: String,
    title: String,
    message: String,
    choices: Vec<Choice>,
}

impl Form {
    /// Accepts a form whose schema has exactly one property, required, a string with `enum`
    /// (labels from `enumNames` when there are any) or with `oneOf` of `const` and `title`.
    /// Anything else is [`ConnectorError::UnsupportedInput`].
    fn read(request: &InputRequest, tool: &str) -> Result<Form, ConnectorError> {
        let unsupported = || ConnectorError::UnsupportedInput(tool.to_owned());
        let InputRequest::Elicitation(request) = request else {
            return Err(unsupported());
        };
        let ElicitRequestParams::FormElicitationParams {
            message,
            requested_schema,
            ..
        } = &request.params
        else {
            return Err(unsupported());
        };
        let mut properties = requested_schema.properties.iter();
        let (Some((property, definition)), None) = (properties.next(), properties.next()) else {
            return Err(unsupported());
        };
        let required = requested_schema
            .required
            .as_ref()
            .is_some_and(|required| required.iter().any(|r| r == property));
        if !required {
            return Err(unsupported());
        }
        let PrimitiveSchemaDefinition::Enum(schema) = definition else {
            return Err(unsupported());
        };
        let (title, choices): (Option<&str>, Vec<Choice>) = match schema {
            EnumSchema::Legacy(legacy) => {
                let names = legacy.enum_names.as_deref().unwrap_or_default();
                let choices = legacy
                    .enum_
                    .iter()
                    .enumerate()
                    .map(|(i, value)| Choice {
                        value: value.clone(),
                        label: names.get(i).unwrap_or(value).clone(),
                    })
                    .collect();
                (legacy.title.as_deref(), choices)
            }
            EnumSchema::Single(SingleSelectEnumSchema::Untitled(single)) => (
                single.title.as_deref(),
                single
                    .enum_
                    .iter()
                    .map(|value| Choice {
                        value: value.clone(),
                        label: value.clone(),
                    })
                    .collect(),
            ),
            EnumSchema::Single(SingleSelectEnumSchema::Titled(single)) => (
                single.title.as_deref(),
                single
                    .one_of
                    .iter()
                    .map(|option| Choice {
                        value: option.const_.clone(),
                        label: option.title.clone(),
                    })
                    .collect(),
            ),
            _ => return Err(unsupported()),
        };
        if choices.is_empty() {
            return Err(unsupported());
        }
        let title = title
            .or(requested_schema.title.as_deref())
            .map(str::to_owned)
            .unwrap_or_else(|| format!("Allow HyperMe to use {tool}?"));
        Ok(Form {
            property: property.clone(),
            title,
            message: message.clone(),
            choices,
        })
    }
}

/// How a call that reached a final result ends: a refusal the user made, or one the server's
/// error `_meta` names, becomes its own error; any other result goes back to the caller
/// (R-15, R-16).
fn finish(
    tool: &str,
    result: CallToolResult,
    deny_sent: bool,
) -> Result<CallToolResult, ConnectorError> {
    if result.is_error != Some(true) {
        return Ok(result);
    }
    if deny_sent {
        return Err(ConnectorError::Denied(tool.to_owned()));
    }
    let reasons = result
        .meta
        .as_ref()
        .and_then(|meta| meta.0.get("google.com/error"))
        .and_then(|error| error.get("details"))
        .and_then(|details| details.as_array())
        .map(|details| {
            details
                .iter()
                .filter_map(|detail| detail.get("reason").and_then(|r| r.as_str()))
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    if reasons.contains(&"AdminPolicyBlock") {
        return Err(ConnectorError::AdminBlocked(tool.to_owned()));
    }
    if reasons.contains(&"UserDeniedAction") {
        return Err(ConnectorError::Denied(tool.to_owned()));
    }
    Ok(result)
}

fn service_error(error: ServiceError) -> ConnectorError {
    if scope_missing(&error) {
        return ConnectorError::ScopeMissing(error.to_string());
    }
    match error {
        ServiceError::McpError(data) => ConnectorError::Server(data.message.to_string()),
        other => ConnectorError::Transport(other.to_string()),
    }
}

/// Whether a failed request was refused for a missing scope: a 403 with a challenge, or, with
/// no challenge, a transport error that names it, as Google's does ("insufficient
/// authentication scopes"; spec 232, B1). Never an MCP answer. Only the caller's error says
/// so: nothing here marks the account "Sign in again", so its reads keep syncing.
fn scope_missing(error: &ServiceError) -> bool {
    let ServiceError::TransportSend(sent) = error else {
        return false;
    };
    // rmcp reads any 403 with a challenge as an insufficient scope, whatever the challenge
    // names (review of PR 450: a bare `Bearer realm="x"`).
    let mut source: Option<&(dyn std::error::Error + 'static)> = Some(sent.error.as_ref());
    while let Some(current) = source {
        if current.is::<InsufficientScopeError>() {
            return true;
        }
        source = current.source();
    }
    let text = error.to_string().to_lowercase();
    text.contains("insufficient_scope")
        || text.contains("insufficient scope")
        || text.contains("insufficient authentication scopes")
}

/// A session that could not open: no tool call was sent on it.
fn initialize_error(error: ClientInitializeError) -> ConnectorError {
    ConnectorError::Unreachable(error.to_string())
}

/// The pulls' tool caller (G-5): one account's servers by id, each call checked against the
/// sync job's allowlist (R-22, AC-10). The answer is the tool's structured content, or its
/// first text block read as JSON. Approvals go to its approver: [`Unattended`] unless told
/// otherwise, for scheduler jobs (specs/166, R-6).
pub struct McpCaller {
    servers: Vec<RemoteServer>,
    allowlist: Vec<String>,
    approver: Arc<dyn Approver>,
}

impl fmt::Debug for McpCaller {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("McpCaller")
            .field("servers", &self.servers)
            .field("allowlist", &self.allowlist)
            .finish_non_exhaustive()
    }
}

impl McpCaller {
    pub fn new(servers: Vec<RemoteServer>, allowlist: Vec<String>) -> Self {
        McpCaller {
            servers,
            allowlist,
            approver: Arc::new(Unattended),
        }
    }

    /// Lets `approver` answer approvals, such as the card when the user is watching.
    pub fn with_approver(self, approver: Arc<dyn Approver>) -> Self {
        McpCaller { approver, ..self }
    }
}

impl hyperme_core::sync::ToolCaller for McpCaller {
    async fn call(
        &self,
        server: &str,
        tool: &str,
        args: serde_json::Value,
    ) -> Result<serde_json::Value, hyperme_core::sync::SyncError> {
        let remote = self
            .servers
            .iter()
            .find(|s| s.id == server)
            .ok_or_else(|| format!("no server {server} for this account"))?;
        let arguments = match args {
            serde_json::Value::Object(map) => Some(map),
            serde_json::Value::Null => None,
            other => return Err(format!("{tool}: arguments must be an object, not {other}").into()),
        };
        let result = remote
            .call_tool_with(tool, arguments, &self.allowlist, &*self.approver)
            .await
            .map_err(|e| match e {
                ConnectorError::SignInAgain => SyncError::SignInAgain,
                // Pulls keep the earlier mapping in 0.2 and 0.3 alike: a failure with the
                // transport's words (security review of PR 450), of its own kind so that Home →
                // Calendar can give it its own line.
                ConnectorError::ScopeMissing(reason) => SyncError::ScopeMissing(reason),
                ConnectorError::ApprovalNeeded(_) => SyncError::NeedsUser(ServerState::NeedsOk),
                ConnectorError::Denied(_) => SyncError::NeedsUser(ServerState::NotAllowed),
                ConnectorError::AdminBlocked(_) => SyncError::NeedsUser(ServerState::Blocked),
                other => other.to_string().into(),
            })?;
        if result.is_error == Some(true) {
            if not_found(&result) {
                return Err(SyncError::NotFound);
            }
            if withheld(&result) {
                return Err(SyncError::Withheld);
            }
            return Err(format!("{tool} answered with an error").into());
        }
        if let Some(structured) = result.structured_content {
            return Ok(structured);
        }
        let text = result
            .content
            .iter()
            .find_map(|block| block.as_text().map(|t| t.text.clone()))
            .ok_or_else(|| format!("{tool} answered with no text"))?;
        serde_json::from_str(&text)
            .map_err(|_| format!("{tool} answered text that is not JSON").into())
    }
}

/// Whether an error result says the item does not exist: Google's error `_meta`, the one that
/// also names an admin block (R-16), with code 404 or status `NOT_FOUND` (issue #608). Any
/// other error result stays an ordinary failure.
fn not_found(result: &CallToolResult) -> bool {
    let Some(error) = result
        .meta
        .as_ref()
        .and_then(|meta| meta.0.get("google.com/error"))
    else {
        return false;
    };
    error.get("code").and_then(|c| c.as_u64()) == Some(404)
        || error.get("status").and_then(|s| s.as_str()) == Some("NOT_FOUND")
}

/// Google's words when it withholds what was asked by its data-protection rules: a calendar
/// range with a protected event in it ("... restricted by DLP or grounding policies", recorded
/// live on 6 December 2026; issue #615). It carries no `_meta`, so the text is all there is.
const WITHHELD_WORDS: &str = "restricted by dlp";

/// Whether an error result says Google withheld the request by data protection. The text is
/// only compared, never kept.
fn withheld(result: &CallToolResult) -> bool {
    result
        .content
        .iter()
        .filter_map(|block| block.as_text())
        .any(|t| t.text.to_lowercase().contains(WITHHELD_WORDS))
}

/// An MCP tool as voice commands take it: its name, description and input schema.
pub fn listed_tool(tool: &Tool) -> ListedTool {
    ListedTool {
        name: tool.name.to_string(),
        description: tool.description.as_deref().unwrap_or_default().to_owned(),
        input_schema: serde_json::Value::Object(tool.input_schema.as_ref().clone()),
    }
}

#[cfg(test)]
mod tests {
    use crate::chat::proxy_test;

    /// Issue #1407: a connector on this Mac is reached with no proxy, one elsewhere through it.
    #[tokio::test]
    async fn only_a_connector_on_this_mac_is_reached_without_the_proxy() {
        let (local, local_seen) = proxy_test::server().await;
        let (proxy, proxy_seen) = proxy_test::server().await;
        for url in [
            format!("{local}/mcp"),
            "http://example.invalid/mcp".to_owned(),
        ] {
            let client = super::client(&url, proxy_test::through(&proxy)).unwrap();
            client.post(&url).send().await.unwrap();
        }
        assert_eq!(*local_seen.lock().unwrap(), ["POST /mcp HTTP/1.1"]);
        assert_eq!(
            *proxy_seen.lock().unwrap(),
            ["POST http://example.invalid/mcp HTTP/1.1"]
        );
    }
}
