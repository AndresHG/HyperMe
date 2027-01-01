//! A stand-in remote MCP server on loopback (specs/975-rig-mail-standin), first written as the
//! connector tests' fake (specs/97-google-connectors, design.md, "Tests"): rmcp's own streamable
//! HTTP server behind a small hyper server that answers 401 to any bearer token it does not
//! accept. No network, no key, invented data only.
//!
//! Two kinds: [`StandIn::start`] and its siblings keep the fake's two canned tools for the tests
//! that script every answer; [`StandIn::google`] plays Google's Gmail and Calendar servers for
//! one or more accounts, each answering from its own [`google::Seed`] (R-1 to R-4, R-10). Both
//! keep a record of every request ([`StandIn::record`], R-5, R-6).

#[cfg(all(unix, feature = "contract"))]
pub mod fake_agent;
pub mod github;
pub mod google;
pub mod oauth;
mod record;
mod script;

use std::convert::Infallible;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use http_body_util::{BodyExt, Full};
use hyper::body::{Bytes, Incoming};
use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper::{Method, Request, Response, StatusCode};
use hyper_util::rt::TokioIo;
use rmcp::ErrorData;
use rmcp::handler::server::ServerHandler;
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, JsonObject,
    ListToolsResult, PaginatedRequestParams, ServerCapabilities, ServerConfig, Tool,
};
use rmcp::service::{MaybeSendFuture, RequestContext, RoleServer};
use rmcp::transport::streamable_http_server::session::local::LocalSessionManager;
use rmcp::transport::streamable_http_server::{StreamableHttpServerConfig, StreamableHttpService};
use tokio::net::TcpListener;

pub use google::Seed;
/// The contract check is a crate of its own, which the app has too; the tests and examples here run
/// it against the stand-in for Claude Code.
#[cfg(all(unix, feature = "contract"))]
pub use hyperme_deep_check::{contract, judged, mcp_program, model, running, trace};
use record::{Marks, Record};
pub use script::{Failure, Script};
use script::{Scripts, Turn};

/// The tools the fake offers: one that reads, one that writes.
pub const READ_TOOL: &str = "list_events";
pub const WRITE_TOOL: &str = "create_draft";
/// Gmail's thread read (spec 381 R-14): scripted like the read tool, so it can ask for approval.
pub const THREAD_TOOL: &str = "get_thread";

/// Decides which bearer tokens the server accepts.
pub type Accept = Arc<dyn Fn(&str) -> bool + Send + Sync>;

#[derive(Default)]
struct Seen {
    /// Every `Authorization` header, in order.
    auth: Vec<String>,
    unauthorized: usize,
    calls: Vec<String>,
    /// What the read tool answers, as text; a fixed sentence when unset.
    answer: Option<String>,
    /// The arguments of each call, in order.
    arguments: Vec<serde_json::Value>,
    /// Every JSON-RPC message received, in order, as sent (specs/166, AC-1, AC-2).
    messages: Vec<serde_json::Value>,
    /// Scripted answers to the read tool, used in order before the normal answer: each is a
    /// result object, `input_required` or complete (specs/166).
    script: std::collections::VecDeque<serde_json::Value>,
    /// The next this many requests get HTTP 503, as a server having a bad moment.
    fail_next: usize,
    /// Fixed answers by tool name, as text, for tools other than the two canned ones (spec 382:
    /// Linear's `save_issue`).
    named: std::collections::HashMap<String, String>,
    /// Calls of this tool get HTTP 403 for a missing scope, as Google's Calendar server answers
    /// `create_event` without the write scope (spec 232, B1): with the RFC 6750 header, or with
    /// only a body naming it.
    scope_refused: Option<(String, ScopeRefusal)>,
    /// Every request waits this long before it is answered, as a far server's round trip
    /// (#476: the timing breakdown of a cold and a warm search).
    delay: std::time::Duration,
    /// Requests that name a session get HTTP 404, as a server that dropped its sessions.
    forget_sessions: bool,
    /// Set when the stand-in plays Google ([`StandIn::google`]).
    google: Option<Google>,
    /// Set when the stand-in plays GitHub's issues server ([`StandIn::try_github`]): its seed,
    /// and the issues the run closed, by name.
    github: Option<(github::Seed, Vec<String>)>,
    /// Scripts on single tools (R-8).
    scripts: Scripts,
}

/// Google mode: the accounts with their seeds, and the preset whose forbidden tools are refused.
struct Google {
    accounts: Vec<Account>,
    preset: hyperme_core::registry::Connector,
    /// How many drafts and events the stand-in made, for their ids.
    made: usize,
}

impl Google {
    fn account(&mut self, label: &str) -> Option<&mut Account> {
        self.accounts.iter_mut().find(|a| a.label == label)
    }

    /// R-4: a tool the preset forbids, or one whose name says it sends.
    fn forbids(&self, tool: &str) -> bool {
        self.preset.forbids(tool) || hyperme_core::registry::send_like(tool)
    }
}

/// One Google account the stand-in serves (R-10): the token that names it and its seed.
#[derive(Debug, Clone)]
pub struct Account {
    /// The name the record gives the account; never the token.
    pub label: String,
    /// The bearer token that names this account.
    pub token: String,
    pub seed: Seed,
}

/// How the fake says a token lacks a scope.
#[derive(Debug, Clone, Copy)]
pub enum ScopeRefusal {
    /// `WWW-Authenticate: Bearer error="insufficient_scope"`.
    Header,
    /// A 403 whose challenge names no error: `WWW-Authenticate: Bearer realm="x"`.
    BareHeader,
    /// No header; a Google-style JSON error body.
    Body,
}

#[derive(Clone)]
struct Tools {
    seen: Arc<Mutex<Seen>>,
}

fn tool(name: &'static str) -> Tool {
    let schema: JsonObject = serde_json::from_value(serde_json::json!({"type": "object"})).unwrap();
    Tool::new(name, "synthetic test tool", Arc::new(schema))
}

impl ServerHandler for Tools {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
    }

    fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        context: RequestContext<RoleServer>,
    ) -> impl Future<Output = Result<ListToolsResult, ErrorData>> + MaybeSendFuture + '_ {
        let seen = self.seen.lock().unwrap();
        let names: Vec<&'static str> = if seen.google.is_some() {
            google::tools_at(path(&context))
        } else if seen.github.is_some() {
            github::TOOLS.to_vec()
        } else {
            vec![READ_TOOL, WRITE_TOOL]
        };
        std::future::ready(Ok(ListToolsResult::with_all_items(
            names.into_iter().map(tool).collect(),
        )))
    }

    fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> impl Future<Output = Result<CallToolResponse, ErrorData>> + MaybeSendFuture + '_ {
        let name = request.name.to_string();
        let marks = marks(&context);
        let mut seen = self.seen.lock().unwrap();
        seen.calls.push(name.clone());
        let arguments = serde_json::Value::Object(request.arguments.clone().unwrap_or_default());
        seen.arguments.push(arguments.clone());
        if seen.google.as_ref().is_some_and(|g| g.forbids(&name)) {
            marks.set_forbidden();
            return std::future::ready(Err(ErrorData::invalid_request(
                format!("{name} is forbidden: the stand-in never sends"),
                None,
            )));
        }
        if (name == READ_TOOL || name == THREAD_TOOL || name == WRITE_TOOL)
            && let Some(scripted) = seen.script.pop_front()
        {
            marks.set_scripted();
            let response = if scripted["resultType"] == "input_required" {
                CallToolResponse::InputRequired(serde_json::from_value(scripted).unwrap())
            } else {
                CallToolResponse::Complete(serde_json::from_value(scripted).unwrap())
            };
            return std::future::ready(Ok(response));
        }
        let choice = request
            .input_responses
            .as_ref()
            .and_then(|r| serde_json::to_value(r).ok())
            .and_then(|r| {
                r["approval_choice"]["content"]["approval_choice"]
                    .as_str()
                    .map(str::to_owned)
            });
        let account = marks.account();
        let turn = seen.scripts.turn(
            &name,
            account.as_deref(),
            request.request_state.as_deref(),
            choice.as_deref(),
        );
        if turn.is_some() {
            marks.set_scripted();
        }
        match turn {
            Some(Turn::ToolError) => {
                return std::future::ready(Ok(CallToolResponse::Complete(CallToolResult::error(
                    vec![ContentBlock::text("A scripted failure")],
                ))));
            }
            Some(Turn::Ask(form)) => {
                return std::future::ready(Ok(CallToolResponse::InputRequired(
                    serde_json::from_value(form).unwrap(),
                )));
            }
            Some(Turn::Denied) => {
                return std::future::ready(Ok(CallToolResponse::Complete(
                    serde_json::from_value(script::canceled()).unwrap(),
                )));
            }
            Some(Turn::Allowed) | None => {}
        }
        if let Some((seed, closed)) = seen.github.as_mut() {
            let result = match github::call(seed, closed, &name, &arguments) {
                Ok(answer) => CallToolResult::success(vec![ContentBlock::text(answer.to_string())]),
                Err(message) => CallToolResult::error(vec![ContentBlock::text(message)]),
            };
            return std::future::ready(Ok(CallToolResponse::Complete(result)));
        }
        if let Some(google) = seen.google.as_mut() {
            let result = match marks.account() {
                Some(label) => google_call(google, &label, &name, &arguments),
                None => CallToolResult::error(vec![ContentBlock::text("no account")]),
            };
            return std::future::ready(Ok(CallToolResponse::Complete(result)));
        }
        let text = match name.as_str() {
            READ_TOOL => seen
                .answer
                .clone()
                .unwrap_or_else(|| "3 synthetic events".to_owned()),
            WRITE_TOOL => seen
                .named
                .get(WRITE_TOOL)
                .cloned()
                .unwrap_or_else(|| "synthetic draft".to_owned()),
            other => seen
                .named
                .get(other)
                .cloned()
                .unwrap_or_else(|| "unknown tool".to_owned()),
        };
        std::future::ready(Ok(CallToolResponse::Complete(CallToolResult::success(
            vec![ContentBlock::text(text)],
        ))))
    }
}

/// The path the request was sent to, as rmcp hands it on (`http::request::Parts`).
fn path(context: &RequestContext<RoleServer>) -> &str {
    context
        .extensions
        .get::<hyper::http::request::Parts>()
        .map(|parts| parts.uri.path())
        .unwrap_or_default()
}

/// This request's marks, which the front server put in the request's own extensions.
fn marks(context: &RequestContext<RoleServer>) -> Marks {
    context
        .extensions
        .get::<hyper::http::request::Parts>()
        .and_then(|parts| parts.extensions.get::<Marks>())
        .cloned()
        .unwrap_or_default()
}

/// A Google tool call for `label`'s seed: a JSON answer as text, as Google's servers send it,
/// or an error result.
fn google_call(
    google: &mut Google,
    label: &str,
    name: &str,
    arguments: &serde_json::Value,
) -> CallToolResult {
    google.made += 1;
    let made = google.made;
    let Some(account) = google.account(label) else {
        return CallToolResult::error(vec![ContentBlock::text("no account")]);
    };
    match google::call(&mut account.seed, name, arguments, made) {
        Ok(answer) => CallToolResult::success(vec![ContentBlock::text(answer.to_string())]),
        Err(message) => CallToolResult::error(vec![ContentBlock::text(message)]),
    }
}

/// Which lifecycles the fake speaks.
#[derive(Clone, Copy)]
enum Mode {
    Both,
    /// Like Google: no `initialize`.
    Stateless,
    /// An older server: no `server/discover`.
    Legacy,
}

/// The running server.
#[derive(Clone)]
pub struct StandIn {
    /// `http://127.0.0.1:<port>`.
    base: String,
    url: String,
    seen: Arc<Mutex<Seen>>,
    record: Record,
    /// Google mode: Google's OAuth end points (R-9), on a port of their own, in the same record.
    oauth: Option<oauth::FakeOAuth>,
}

impl std::fmt::Debug for StandIn {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StandIn")
            .field("url", &self.url)
            .finish_non_exhaustive()
    }
}

/// The fake's old name, kept so the tests that knew it read as before.
pub type FakeMcp = StandIn;

impl StandIn {
    /// Serves on a random loopback port, accepting the bearer tokens `accept` allows.
    pub async fn start(accept: Accept) -> Self {
        Self::start_with(accept, false).await
    }

    /// Like Google's servers (slice 1): `initialize` gets "Method not supported", so only the
    /// stateless lifecycle (`server/discover`) works.
    pub async fn start_stateless(accept: Accept) -> Self {
        Self::start_with(accept, true).await
    }

    /// An older server: `server/discover` gets "Method not found", so only `initialize`
    /// works (specs/166, R-1a).
    pub async fn start_legacy(accept: Accept) -> Self {
        Self::start_with_mode(accept, Mode::Legacy).await
    }

    async fn start_with(accept: Accept, refuse_initialize: bool) -> Self {
        let mode = if refuse_initialize {
            Mode::Stateless
        } else {
            Mode::Both
        };
        Self::start_with_mode(accept, mode).await
    }

    /// Plays Google's Gmail and Calendar servers for `accounts` (R-1, R-10): Google's stateless
    /// lifecycle, a bearer token accepted only when it names an account, each tool answered from
    /// that account's seed, and the preset's forbidden tools refused and marked (R-4). The
    /// record is also appended to `record_file` as it grows, when one is given (R-6).
    pub async fn google(accounts: Vec<Account>, record_file: Option<PathBuf>) -> Self {
        Self::try_google(accounts, record_file)
            .await
            .expect("loopback ports for the stand-in")
    }

    /// As [`StandIn::google`], with a port that cannot be bound as an error, so a rig scenario
    /// is refused rather than run with Google's real addresses (R-11). A record file that
    /// already exists is a restart within one run (R-15): a `start` line is appended to it first.
    /// Each account's [`StandIn::refresh_token`] refreshes to its token at the OAuth end points,
    /// so an account the scenario starts signed in works as one the app signed in (R-13).
    pub async fn try_google(
        accounts: Vec<Account>,
        record_file: Option<PathBuf>,
    ) -> std::io::Result<Self> {
        let preset = hyperme_core::registry::Registry::load(None, &[])
            .expect("the built-in presets load")
            .get("google")
            .expect("the Google preset is built in")
            .clone();
        match &record_file {
            Some(file) if file.exists() => record::start_line(file)?,
            // Made at the first start, so a restart finds it and marks itself.
            Some(file) => drop(std::fs::File::create(file)?),
            None => {}
        }
        let tokens: Vec<String> = accounts.iter().map(|a| a.token.clone()).collect();
        let accept: Accept = Arc::new(move |token| tokens.iter().any(|t| t == token));
        let fixed: Vec<(String, String)> = accounts
            .iter()
            .map(|a| (Self::refresh_token(&a.label), a.token.clone()))
            .collect();
        let seen = Seen {
            google: Some(Google {
                accounts,
                preset,
                made: 0,
            }),
            ..Seen::default()
        };
        let record = Record::new(record_file);
        let oauth = oauth::FakeOAuth::try_start_with(Some(record.clone())).await?;
        for (refresh, access) in &fixed {
            oauth.fix_refresh(refresh, access);
        }
        Ok(StandIn {
            oauth: Some(oauth),
            ..Self::try_serve(accept, Mode::Stateless, seen, record).await?
        })
    }

    /// Plays GitHub's issues server for one account (spec 1049 AC-8): the bearer `token` only,
    /// `search_issues`, `issue_read` and `issue_write`'s close answered from `seed`
    /// ([`github::call`]), every request in the record, appended to `record_file` as it grows
    /// when one is given (a `start` line first on a restart, as Google's). A port that cannot be
    /// bound is an error, so a rig scenario is refused rather than run with GitHub's address.
    pub async fn try_github(
        token: String,
        seed: github::Seed,
        record_file: Option<PathBuf>,
    ) -> std::io::Result<Self> {
        match &record_file {
            Some(file) if file.exists() => record::start_line(file)?,
            Some(file) => drop(std::fs::File::create(file)?),
            None => {}
        }
        let accept: Accept = Arc::new(move |given| given == token);
        let seen = Seen {
            github: Some((seed, Vec::new())),
            ..Seen::default()
        };
        Self::try_serve(accept, Mode::Both, seen, Record::new(record_file)).await
    }

    /// GitHub mode: the issues server's address.
    pub fn github_url(&self) -> String {
        format!("{}{}", self.base, github::PATH)
    }

    /// GitHub mode: the issues this run closed, `owner/repo#number`, in order.
    pub fn github_closed(&self) -> Vec<String> {
        self.seen
            .lock()
            .unwrap()
            .github
            .as_ref()
            .map(|(_, closed)| closed.clone())
            .unwrap_or_default()
    }

    /// GitHub mode: opens the closed issue `name` (`owner/repo#number`) again, as someone at
    /// GitHub would (issue #1138). False when the seed holds no closed issue of that name, or
    /// this is not GitHub mode.
    pub fn github_reopen(&self, name: &str) -> bool {
        self.seen
            .lock()
            .unwrap()
            .github
            .as_mut()
            .is_some_and(|(seed, _)| github::reopen(seed, name))
    }

    /// Google mode: the refresh token of the account `label`, which a rig scenario puts in the
    /// in-memory keychain for an account it starts signed in (R-13). Invented, and the same for
    /// every run.
    pub fn refresh_token(label: &str) -> String {
        format!("standin-refresh-{label}")
    }

    async fn start_with_mode(accept: Accept, mode: Mode) -> Self {
        Self::serve(accept, mode, Seen::default(), Record::new(None)).await
    }

    async fn serve(accept: Accept, mode: Mode, seen: Seen, record: Record) -> Self {
        Self::try_serve(accept, mode, seen, record)
            .await
            .expect("a loopback port for the stand-in")
    }

    async fn try_serve(
        accept: Accept,
        mode: Mode,
        seen: Seen,
        record: Record,
    ) -> std::io::Result<Self> {
        // R-7: loopback only, on a port the system picks.
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let base = format!("http://{}", listener.local_addr()?);
        let url = format!("{base}/mcp");
        let seen = Arc::new(Mutex::new(seen));
        let tools = Tools { seen: seen.clone() };
        let mcp: StreamableHttpService<Tools, LocalSessionManager> = StreamableHttpService::new(
            move || Ok(tools.clone()),
            Default::default(),
            StreamableHttpServerConfig::default().with_json_response(true),
        );
        let shared = seen.clone();
        let kept = record.clone();
        tokio::spawn(async move {
            loop {
                let Ok((stream, _)) = listener.accept().await else {
                    return;
                };
                let (mcp, seen, accept, record) =
                    (mcp.clone(), shared.clone(), accept.clone(), kept.clone());
                tokio::spawn(async move {
                    let service = service_fn(move |request: Request<Incoming>| {
                        let (mcp, seen, accept, record) =
                            (mcp.clone(), seen.clone(), accept.clone(), record.clone());
                        async move {
                            Ok::<_, Infallible>(
                                front(request, &mcp, &seen, &accept, mode, &record).await,
                            )
                        }
                    });
                    let _ = http1::Builder::new()
                        .serve_connection(TokioIo::new(stream), service)
                        .await;
                });
            }
        });
        Ok(StandIn {
            base,
            url,
            seen,
            record,
            oauth: None,
        })
    }

    pub fn url(&self) -> &str {
        &self.url
    }

    /// Google mode: the Gmail server's address, which lists the Gmail tools.
    pub fn gmail_url(&self) -> String {
        format!("{}{}", self.base, google::GMAIL_PATH)
    }

    /// Google mode: the Calendar server's address, which lists the Calendar tools.
    pub fn calendar_url(&self) -> String {
        format!("{}{}", self.base, google::CALENDAR_PATH)
    }

    /// Google mode: the OAuth end points that play Google's `auth_url`, `token_url` and
    /// `revoke_url` (R-9). By default a sign-in is granted every scope it asks for, and no
    /// refresh-token expiry is ever sent.
    pub fn oauth(&self) -> Option<&oauth::FakeOAuth> {
        self.oauth.as_ref()
    }

    /// Google mode: from now on a sign-in is granted only `scopes`, as a person unticking boxes
    /// on Google's consent page (R-9, the `grant_only` script).
    pub fn grant_only(&self, scopes: &[&str]) {
        if let Some(oauth) = &self.oauth {
            oauth.set_granted(oauth::Granted::These(scopes.join(" ")));
        }
    }

    /// Where the record is served as JSON lines (R-6), with no token asked.
    pub fn calls_url(&self) -> String {
        format!("{}{}", self.base, record::CALLS_PATH)
    }

    /// Every request received, one JSON object each, in order (R-5).
    pub fn record(&self) -> Vec<serde_json::Value> {
        self.record.lines()
    }

    /// Google mode: `label`'s seed as it stands, with what the run changed (R-3).
    pub fn seed(&self, label: &str) -> Option<Seed> {
        let mut seen = self.seen.lock().unwrap();
        seen.google
            .as_mut()?
            .account(label)
            .map(|account| account.seed.clone())
    }

    /// Google mode: a new reply on `thread` in every account's seed that holds it, dated
    /// `at_ms` ([`Seed::add_reply`]); returns how many seeds took it.
    pub fn add_reply(&self, thread: &str, at_ms: i64) -> usize {
        let mut seen = self.seen.lock().unwrap();
        let Some(google) = seen.google.as_mut() else {
            return 0;
        };
        google
            .accounts
            .iter_mut()
            .map(|account| account.seed.add_reply(thread, at_ms))
            .filter(|took| *took)
            .count()
    }

    /// Google mode: the event `id` moved in every account's seed that holds it
    /// ([`Seed::move_event`]); returns how many seeds took it.
    pub fn move_event(&self, id: &str, start: &str, end: &str) -> usize {
        let mut seen = self.seen.lock().unwrap();
        let Some(google) = seen.google.as_mut() else {
            return 0;
        };
        google
            .accounts
            .iter_mut()
            .map(|account| account.seed.move_event(id, start, end))
            .filter(|took| *took)
            .count()
    }

    pub fn auth_headers(&self) -> Vec<String> {
        self.seen.lock().unwrap().auth.clone()
    }

    pub fn unauthorized(&self) -> usize {
        self.seen.lock().unwrap().unauthorized
    }

    /// Makes the read tool answer with this text, such as synthetic JSON.
    pub fn set_answer(&self, text: &str) {
        self.seen.lock().unwrap().answer = Some(text.to_owned());
    }

    /// Makes the tool `name` answer with this text, such as a recorded JSON answer.
    pub fn answer_tool(&self, name: &str, text: &str) {
        self.seen
            .lock()
            .unwrap()
            .named
            .insert(name.to_owned(), text.to_owned());
    }

    /// The arguments of each tool call, in order.
    pub fn arguments(&self) -> Vec<serde_json::Value> {
        self.seen.lock().unwrap().arguments.clone()
    }

    /// Queues scripted answers to the read tool, the thread read or the draft write (result
    /// objects, see `Seen::script`).
    pub fn script(&self, answers: Vec<serde_json::Value>) {
        self.seen.lock().unwrap().script.extend(answers);
    }

    /// Refuses calls of `tool` with HTTP 403 for a missing scope.
    pub fn refuse_scope(&self, tool: &str, how: ScopeRefusal) {
        self.seen.lock().unwrap().scope_refused = Some((tool.to_owned(), how));
    }

    /// Adds a script on one tool (R-8). Scripts are meant to be set before the calls they change.
    pub fn add_script(&self, script: Script) {
        self.seen.lock().unwrap().scripts.add(script);
    }

    /// Answers the calls [`Script::Hold`] holds, and takes those scripts away.
    pub fn release(&self) {
        self.seen.lock().unwrap().scripts.release();
    }

    /// Answers the next `n` requests with HTTP 503.
    pub fn fail_next(&self, n: usize) {
        self.seen.lock().unwrap().fail_next = n;
    }

    /// Makes every request wait `delay` before it is answered.
    pub fn set_delay(&self, delay: std::time::Duration) {
        self.seen.lock().unwrap().delay = delay;
    }

    /// From now on, a request that names a session gets HTTP 404 (the session is gone), until
    /// a new session is opened; then sessions are kept again.
    pub fn forget_sessions(&self) {
        self.seen.lock().unwrap().forget_sessions = true;
    }

    /// How many HTTP requests reached the server, any method.
    pub fn requests(&self) -> usize {
        self.seen.lock().unwrap().auth.len()
    }

    /// Every JSON-RPC message received, in order.
    pub fn messages(&self) -> Vec<serde_json::Value> {
        self.seen.lock().unwrap().messages.clone()
    }

    /// The `params` of every `tools/call` received, in order.
    pub fn tool_calls(&self) -> Vec<serde_json::Value> {
        self.messages()
            .into_iter()
            .filter(|m| m["method"] == "tools/call")
            .map(|m| m["params"].clone())
            .collect()
    }

    /// The tools called, in order.
    pub fn calls(&self) -> Vec<String> {
        self.seen.lock().unwrap().calls.clone()
    }
}

type Body = http_body_util::combinators::BoxBody<Bytes, Infallible>;

/// The front server: serves the record, else answers the request and records it once.
async fn front(
    request: Request<Incoming>,
    mcp: &StreamableHttpService<Tools, LocalSessionManager>,
    seen: &Mutex<Seen>,
    accept: &Accept,
    mode: Mode,
    record: &Record,
) -> Response<Body> {
    if request.method() == Method::GET && request.uri().path() == record::CALLS_PATH {
        return Response::builder()
            .status(StatusCode::OK)
            .header("content-type", "application/jsonl")
            .body(Full::new(Bytes::from(record.text())).boxed())
            .unwrap();
    }
    let method = request.method().to_string();
    let path = request.uri().path().to_owned();
    let marks = Marks::default();
    let mut message = serde_json::Value::Null;
    let response = answer(request, mcp, seen, accept, mode, &marks, &mut message).await;
    record.push(&method, &path, response.status().as_u16(), &message, &marks);
    response
}

async fn answer(
    request: Request<Incoming>,
    mcp: &StreamableHttpService<Tools, LocalSessionManager>,
    seen: &Mutex<Seen>,
    accept: &Accept,
    mode: Mode,
    marks: &Marks,
    message: &mut serde_json::Value,
) -> Response<Body> {
    let delay = seen.lock().unwrap().delay;
    if !delay.is_zero() {
        tokio::time::sleep(delay).await;
    }
    let named_session = request.headers().contains_key("mcp-session-id");
    {
        let mut seen = seen.lock().unwrap();
        if seen.forget_sessions {
            if named_session {
                seen.auth.push(String::new());
                return Response::builder()
                    .status(StatusCode::NOT_FOUND)
                    .body(Full::new(Bytes::new()).boxed())
                    .unwrap();
            }
            seen.forget_sessions = false;
        }
    }
    let header = request
        .headers()
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
        .to_owned();
    let token = header.strip_prefix("Bearer ");
    let allowed = token.is_some_and(|token| accept(token));
    {
        let mut seen = seen.lock().unwrap();
        if allowed && let Some(google) = &seen.google {
            let account = google
                .accounts
                .iter()
                .find(|a| Some(a.token.as_str()) == token);
            marks.set_account(account.map(|a| a.label.clone()));
        }
        seen.auth.push(header);
        if !allowed {
            seen.unauthorized += 1;
        }
    }
    if !allowed {
        return Response::builder()
            .status(StatusCode::UNAUTHORIZED)
            .header("www-authenticate", "Bearer error=\"invalid_token\"")
            .body(Full::new(Bytes::new()).boxed())
            .unwrap();
    }
    {
        let mut seen = seen.lock().unwrap();
        if seen.fail_next > 0 {
            seen.fail_next -= 1;
            return Response::builder()
                .status(StatusCode::SERVICE_UNAVAILABLE)
                .body(Full::new(Bytes::new()).boxed())
                .unwrap();
        }
    }
    let (mut parts, body) = request.into_parts();
    let bytes = body
        .collect()
        .await
        .map(|b| b.to_bytes())
        .unwrap_or_default();
    *message = serde_json::from_slice(&bytes).unwrap_or_default();
    let message = &*message;
    if !message.is_null() {
        seen.lock().unwrap().messages.push(message.clone());
    }
    parts.extensions.insert(marks.clone());
    if message["method"] == "tools/call"
        && let Some(tool) = message["params"]["name"].as_str()
    {
        let held = || {
            let args = &message["params"]["arguments"];
            seen.lock().unwrap().scripts.held(tool, args)
        };
        let limit = tokio::time::Instant::now() + script::HOLD_LIMIT;
        while held() && tokio::time::Instant::now() < limit {
            marks.set_scripted();
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
        let delay = seen.lock().unwrap().scripts.delay(tool);
        if let Some(delay) = delay {
            marks.set_scripted();
            tokio::time::sleep(delay).await;
        }
        if seen.lock().unwrap().scripts.take_http_failure(tool) {
            marks.set_scripted();
            return Response::builder()
                .status(StatusCode::SERVICE_UNAVAILABLE)
                .body(Full::new(Bytes::new()).boxed())
                .unwrap();
        }
    }
    let refusal = seen.lock().unwrap().scope_refused.clone();
    if let Some((tool, how)) = refusal
        && message["method"] == "tools/call"
        && message["params"]["name"] == tool.as_str()
    {
        let builder = Response::builder().status(StatusCode::FORBIDDEN);
        let (builder, body) = match how {
            ScopeRefusal::Header => (
                builder.header(
                    "www-authenticate",
                    "Bearer error=\"insufficient_scope\", scope=\"https://example.test/write\"",
                ),
                String::new(),
            ),
            ScopeRefusal::BareHeader => (
                builder.header("www-authenticate", "Bearer realm=\"x\""),
                String::new(),
            ),
            ScopeRefusal::Body => (
                builder.header("content-type", "application/json"),
                serde_json::json!({"error": {"code": 403, "message": "Request had insufficient authentication scopes.", "status": "PERMISSION_DENIED"}}).to_string(),
            ),
        };
        return builder.body(Full::new(Bytes::from(body)).boxed()).unwrap();
    }
    let refused = match mode {
        Mode::Both => None,
        Mode::Stateless => Some("initialize"),
        Mode::Legacy => Some("server/discover"),
    };
    if refused.is_some_and(|method| message["method"] == method) {
        let error = serde_json::json!({
            "jsonrpc": "2.0",
            "id": message["id"],
            "error": { "code": -32601, "message": "Method not supported" },
        });
        return Response::builder()
            .status(StatusCode::OK)
            .header("content-type", "application/json")
            .body(Full::new(Bytes::from(error.to_string())).boxed())
            .unwrap();
    }
    mcp.handle(Request::from_parts(parts, Full::new(bytes)))
        .await
}
