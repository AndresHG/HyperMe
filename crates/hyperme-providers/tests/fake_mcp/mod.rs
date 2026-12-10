//! A fake remote MCP server on loopback for the connector tests (specs/97-google-connectors,
//! design.md, "Tests"): rmcp's own streamable HTTP server with two canned tools, behind a small
//! hyper server that answers 401 to any bearer token the test does not accept. No network, no
//! key, synthetic data only.

#![allow(dead_code)]

pub mod google;

use std::convert::Infallible;
use std::sync::{Arc, Mutex};

use http_body_util::{BodyExt, Full};
use hyper::body::{Bytes, Incoming};
use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper::{Request, Response, StatusCode};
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
}

/// How the fake says a token lacks a scope.
#[derive(Clone, Copy)]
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
        _context: RequestContext<RoleServer>,
    ) -> impl Future<Output = Result<ListToolsResult, ErrorData>> + MaybeSendFuture + '_ {
        std::future::ready(Ok(ListToolsResult::with_all_items(vec![
            tool(READ_TOOL),
            tool(WRITE_TOOL),
        ])))
    }

    fn call_tool(
        &self,
        request: CallToolRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> impl Future<Output = Result<CallToolResponse, ErrorData>> + MaybeSendFuture + '_ {
        let name = request.name.to_string();
        let mut seen = self.seen.lock().unwrap();
        seen.calls.push(name.clone());
        seen.arguments.push(serde_json::Value::Object(
            request.arguments.clone().unwrap_or_default(),
        ));
        if (name == READ_TOOL || name == THREAD_TOOL || name == WRITE_TOOL)
            && let Some(scripted) = seen.script.pop_front()
        {
            let response = if scripted["resultType"] == "input_required" {
                CallToolResponse::InputRequired(serde_json::from_value(scripted).unwrap())
            } else {
                CallToolResponse::Complete(serde_json::from_value(scripted).unwrap())
            };
            return std::future::ready(Ok(response));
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
pub struct FakeMcp {
    url: String,
    seen: Arc<Mutex<Seen>>,
}

impl FakeMcp {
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

    async fn start_with_mode(accept: Accept, mode: Mode) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/mcp", listener.local_addr().unwrap());
        let seen = Arc::new(Mutex::new(Seen::default()));
        let tools = Tools { seen: seen.clone() };
        let mcp: StreamableHttpService<Tools, LocalSessionManager> = StreamableHttpService::new(
            move || Ok(tools.clone()),
            Default::default(),
            StreamableHttpServerConfig::default().with_json_response(true),
        );
        let shared = seen.clone();
        tokio::spawn(async move {
            loop {
                let Ok((stream, _)) = listener.accept().await else {
                    return;
                };
                let (mcp, seen, accept) = (mcp.clone(), shared.clone(), accept.clone());
                tokio::spawn(async move {
                    let service = service_fn(move |request: Request<Incoming>| {
                        let (mcp, seen, accept) = (mcp.clone(), seen.clone(), accept.clone());
                        async move {
                            Ok::<_, Infallible>(answer(request, &mcp, &seen, &accept, mode).await)
                        }
                    });
                    let _ = http1::Builder::new()
                        .serve_connection(TokioIo::new(stream), service)
                        .await;
                });
            }
        });
        FakeMcp { url, seen }
    }

    pub fn url(&self) -> &str {
        &self.url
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

async fn answer(
    request: Request<Incoming>,
    mcp: &StreamableHttpService<Tools, LocalSessionManager>,
    seen: &Mutex<Seen>,
    accept: &Accept,
    mode: Mode,
) -> Response<http_body_util::combinators::BoxBody<Bytes, Infallible>> {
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
    let allowed = header
        .strip_prefix("Bearer ")
        .is_some_and(|token| accept(token));
    {
        let mut seen = seen.lock().unwrap();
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
    let (parts, body) = request.into_parts();
    let bytes = body
        .collect()
        .await
        .map(|b| b.to_bytes())
        .unwrap_or_default();
    let message: serde_json::Value = serde_json::from_slice(&bytes).unwrap_or_default();
    if !message.is_null() {
        seen.lock().unwrap().messages.push(message.clone());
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
