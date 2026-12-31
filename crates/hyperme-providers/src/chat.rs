//! One model host: its HTTP client, key and error handling, shared by cleanup and every task on
//! the same provider and endpoint, whatever protocol they speak (spec 560, R-7). OpenAI-compatible
//! hosts take the key as a Bearer header; Anthropic's Messages API takes it as `x-api-key` (issue
//! #547); the header goes on each request. Sharing it shares the connection pool, so the
//! classifier (specs/27-voice-commands, C-8) and the tasks on the same host find the connection
//! the cleanup warm-up opened on key-down (R-34). No host follows a redirect (R-7).

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime};

use hyperme_core::config::on_this_mac;
use hyperme_core::traits::{Error, ErrorKind};
use reqwest::StatusCode;
use reqwest::header::{AUTHORIZATION, HeaderMap, HeaderName, HeaderValue};
use serde::Serialize;

use crate::cleanup::{model_not_found, provider_error};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// The longest wait a `retry-after` is taken for (issue #1036): a larger or broken value costs
/// at most one request an hour to the limited model.
const LONGEST_WAIT: Duration = Duration::from_secs(60 * 60);

/// The Messages API version the provider layer sends (spec 560, R-16): the one Anthropic's docs
/// use (platform.claude.com/docs, checked 6 December 2026). It refuses `temperature`, `top_p` and
/// `top_k`, which no request sends.
const ANTHROPIC_VERSION: &str = "2026-10-21";

/// A host and the key for it. Cloning it shares the client and its connections.
#[derive(Clone)]
pub struct ChatHost {
    http: Arc<reqwest::Client>,
    /// The provider name from the config, used in messages (R-21).
    provider: String,
    /// Base URL, without a trailing slash.
    endpoint: String,
    /// The key's header (`Authorization` or `x-api-key`), marked sensitive, and any other header
    /// the protocol needs. Empty for a server that needs no key, such as one on this Mac.
    auth: HeaderMap,
    /// Issue #1036: per model, until when the provider said to wait after a 429 (its
    /// `retry-after`). Until then a request for that model fails at once with
    /// [`ErrorKind::Limited`] and nothing is sent, so a fallback answers with no wasted wait.
    /// Shared by every clone, as the client is: cleanup, the classifier and the tasks on the host.
    /// Wall-clock time, so a Mac asleep through the wait finds it over on waking. A settings
    /// change builds new hosts, and the wait starts empty again: one more 429 at most.
    limits: Arc<Mutex<HashMap<String, SystemTime>>>,
}

impl fmt::Debug for ChatHost {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ChatHost")
            .field("provider", &self.provider)
            .field("endpoint", &self.endpoint)
            .finish_non_exhaustive()
    }
}

impl ChatHost {
    /// `key` comes from the keychain, sent as a Bearer header; empty for a server that needs
    /// none.
    pub fn new(provider: &str, endpoint: &str, key: &str) -> Result<Self, Error> {
        let mut auth = HeaderMap::new();
        if !key.is_empty() {
            auth.insert(AUTHORIZATION, secret(provider, &format!("Bearer {key}"))?);
        }
        Self::with_headers(provider, endpoint, auth)
    }

    /// Anthropic's Messages API: the key as `x-api-key`, and the API version.
    pub fn anthropic(provider: &str, endpoint: &str, key: &str) -> Result<Self, Error> {
        let mut auth = HeaderMap::new();
        auth.insert(HeaderName::from_static("x-api-key"), secret(provider, key)?);
        auth.insert(
            HeaderName::from_static("anthropic-version"),
            HeaderValue::from_static(ANTHROPIC_VERSION),
        );
        Self::with_headers(provider, endpoint, auth)
    }

    /// One client for the provider and endpoint (R-7). It follows no redirect: reqwest drops
    /// `Authorization` on a redirect to another host, but not `x-api-key`, and a redirect would
    /// cost the dictation a second request.
    fn with_headers(provider: &str, endpoint: &str, auth: HeaderMap) -> Result<Self, Error> {
        Self::with_client(provider, endpoint, auth, reqwest::Client::builder())
    }

    /// [`Self::with_headers`] on `client`, so a test can give it a proxy.
    fn with_client(
        provider: &str,
        endpoint: &str,
        auth: HeaderMap,
        client: reqwest::ClientBuilder,
    ) -> Result<Self, Error> {
        let http = direct_on_this_mac(client, endpoint)
            .connect_timeout(CONNECT_TIMEOUT)
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|e| {
                provider_error(
                    provider,
                    ErrorKind::Other,
                    format!("could not set up HTTP: {e}"),
                )
            })?;
        Ok(ChatHost {
            http: Arc::new(http),
            provider: provider.to_owned(),
            endpoint: endpoint.trim_end_matches('/').to_owned(),
            auth,
            limits: Arc::default(),
        })
    }

    pub fn provider(&self) -> &str {
        &self.provider
    }

    pub fn endpoint(&self) -> &str {
        &self.endpoint
    }

    /// Both use one client, so one's warm connection serves the other.
    pub fn shares_connections_with(&self, other: &ChatHost) -> bool {
        Arc::ptr_eq(&self.http, &other.http)
    }

    fn authorized(&self, request: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        request.headers(self.auth.clone())
    }

    pub(crate) fn error(&self, kind: ErrorKind, what: impl fmt::Display) -> Error {
        provider_error(&self.provider, kind, what)
    }

    /// `role` names what the host is for in the message: "cleanup", "commands".
    pub(crate) fn network(&self, role: &str, error: &reqwest::Error) -> Error {
        // reqwest's message names the URL, which holds no key.
        self.error(
            ErrorKind::Network,
            format!("could not reach the {role} host: {error}"),
        )
    }

    /// Sends `body` for `model` to `{endpoint}/{path}`, unless the provider's limit for `model`
    /// is still on (issue #1036). The response is not checked yet.
    pub(crate) async fn post(
        &self,
        role: &str,
        path: &str,
        body: &impl Serialize,
        model: &str,
    ) -> Result<reqwest::Response, Error> {
        self.not_limited(model)?;
        self.authorized(self.http.post(format!("{}/{path}", self.endpoint)))
            .json(body)
            .send()
            .await
            .map_err(|e| self.network(role, &e))
    }

    /// Opens the connection ahead of time (R-2, R-34): `GET /models`, its body read so the
    /// connection goes back to the pool.
    pub(crate) async fn warm(&self, role: &str, model: &str) -> Result<(), Error> {
        self.not_limited(model)?;
        let response = self
            .authorized(self.http.get(format!("{}/models", self.endpoint)))
            .send()
            .await
            .map_err(|e| self.network(role, &e))?;
        let response = self.ensure_ok(response, model).await?;
        response.bytes().await.map_err(|e| self.network(role, &e))?;
        Ok(())
    }

    /// Passes a successful response through; turns any other into an error that never shows
    /// the key (R-21).
    pub(crate) async fn ensure_ok(
        &self,
        response: reqwest::Response,
        model: &str,
    ) -> Result<reqwest::Response, Error> {
        let status = response.status();
        if status.is_success() {
            return Ok(response);
        }
        // A 429 here answers the warm-up's `GET /models`, not the model: it sets no wait
        // (review 1 of PR 1039).
        let body = response.text().await.unwrap_or_default();
        Err(self.failure(status, &body, model))
    }

    /// Issue #1036: after a 429, waits as long as its `retry-after` says (in seconds, as Groq
    /// sends it; at most [`LONGEST_WAIT`]) before `model` is asked again. A 429 without one, or
    /// with one that is not a number of seconds, sets no wait: each request asks again.
    pub(crate) fn note_limit(&self, response: &reqwest::Response, model: &str) {
        if response.status() != StatusCode::TOO_MANY_REQUESTS {
            return;
        }
        let Some(wait) = response
            .headers()
            .get(reqwest::header::RETRY_AFTER)
            .and_then(|v| v.to_str().ok())
            .and_then(wait_of)
        else {
            return;
        };
        self.limits
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(model.to_owned(), SystemTime::now() + wait);
    }

    /// `Limited`, with no request, while the wait after a 429 for `model` is on.
    fn not_limited(&self, model: &str) -> Result<(), Error> {
        let mut limits = self.limits.lock().unwrap_or_else(PoisonError::into_inner);
        match limits.get(model) {
            // A wait further off than the longest one was set before the clock went back: it is
            // dropped, so the main provider is never skipped past the cap (review 1 of PR 1039).
            Some(until)
                if SystemTime::now() < *until && *until <= SystemTime::now() + LONGEST_WAIT =>
            {
                Err(self.limit_reached(model))
            }
            Some(_) => {
                limits.remove(model);
                Ok(())
            }
            None => Ok(()),
        }
    }

    fn limit_reached(&self, model: &str) -> Error {
        self.error(
            ErrorKind::Limited,
            format!("the rate limit or quota for {model} is reached"),
        )
    }

    /// The error for a failed answer whose body was read. The body of a 401 can echo part of
    /// the key, so it is never shown.
    pub(crate) fn failure(&self, status: StatusCode, body: &str, model: &str) -> Error {
        if status == StatusCode::UNAUTHORIZED || status == StatusCode::FORBIDDEN {
            return self.error(
                ErrorKind::Auth,
                "the key was rejected. Check it in Settings",
            );
        }
        // Before the rate limit: some say it with a 429, and waiting would not help.
        if too_long(status, body) {
            return self.too_long(Some(status), model);
        }
        // Spec 560, AC-4: a failure names its status, here after the words.
        if status == StatusCode::TOO_MANY_REQUESTS {
            let mut error = self.limit_reached(model);
            error
                .message
                .push_str(&format!(" (HTTP {})", status.as_u16()));
            return error;
        }
        if model_not_found(status, body) {
            return self.error(
                ErrorKind::Other,
                format!("the model {model} was not found. Pick another in Settings"),
            );
        }
        let body: String = body.chars().take(300).collect();
        self.error(ErrorKind::Other, format!("HTTP {status}: {}", body.trim()))
    }
}

/// Whether an error says that the request is more than the provider takes in one, by the model's
/// size or the plan's limit (issue #1618). Only the error's own code and message are read: the rest
/// of a body can hold the user's words. Groq answers 413; the other words are OpenAI's, Anthropic's,
/// Gemini's, OpenRouter's and llama.cpp's, for a 400 or a 429.
pub(crate) fn too_long(status: StatusCode, body: &str) -> bool {
    if status == StatusCode::PAYLOAD_TOO_LARGE {
        return true;
    }
    let Ok(body) = serde_json::from_str::<serde_json::Value>(body) else {
        return says_too_long(body);
    };
    // Gemini may put it in a list of one.
    let error = match &body[0]["error"] {
        serde_json::Value::Null => &body["error"],
        first => first,
    };
    error["code"] == TOO_LONG_CODE || error["message"].as_str().is_some_and(says_too_long)
}

const TOO_LONG_CODE: &str = "context_length_exceeded";

/// The same, of an error's message alone.
pub(crate) fn says_too_long(message: &str) -> bool {
    let message = message.to_lowercase();
    [
        "request too large",
        "prompt is too long",
        "maximum context length",
        "exceeds the context window",
        "input token count",
        "exceed context limit",
        "exceeds the available context size",
    ]
    .iter()
    .any(|words| message.contains(words))
}

impl ChatHost {
    /// `status`, when there is one: in a stream the error comes after a good one.
    pub(crate) fn too_long(&self, status: Option<StatusCode>, model: &str) -> Error {
        let status = status.map_or(String::new(), |s| format!(" (HTTP {})", s.as_u16()));
        self.error(
            ErrorKind::TooLong,
            format!("the request is more than {model} takes in one{status}"),
        )
    }

    /// `text` with the key, if it holds it, replaced: for an error body that echoes the request
    /// (spec 560, R-8).
    pub(crate) fn redact(&self, text: &str) -> String {
        let mut out = text.to_owned();
        for value in self.auth.values().filter(|v| v.is_sensitive()) {
            let Ok(value) = value.to_str() else { continue };
            let key = value.strip_prefix("Bearer ").unwrap_or(value);
            if !key.is_empty() {
                out = out.replace(key, "[key]");
            }
        }
        out
    }
}

/// `client` for `endpoint`: with no proxy when that is a server on this Mac, so what the app says
/// stays on this Mac never goes to the proxy of the environment (issue #1407). For any other
/// address it is left as it came. Every client that sends the user's words or a
/// model server's key is built through it.
pub(crate) fn direct_on_this_mac(
    client: reqwest::ClientBuilder,
    endpoint: &str,
) -> reqwest::ClientBuilder {
    if on_this_mac(endpoint) {
        client.no_proxy()
    } else {
        client
    }
}

/// The wait a `retry-after` value names: a positive number of seconds, at most
/// [`LONGEST_WAIT`]. Zero, a date or anything else is none (issue #1036).
fn wait_of(value: &str) -> Option<Duration> {
    value
        .trim()
        .parse::<f64>()
        .ok()
        .filter(|s| s.is_finite() && *s > 0.0)
        .map(|s| Duration::from_secs_f64(s.min(LONGEST_WAIT.as_secs_f64())))
}

/// A header value holding a key, marked sensitive so no `Debug` print shows it.
fn secret(provider: &str, value: &str) -> Result<HeaderValue, Error> {
    let mut header = HeaderValue::from_str(value).map_err(|_| {
        provider_error(
            provider,
            ErrorKind::Auth,
            "the key has characters a header cannot carry. Check it in Settings",
        )
    })?;
    header.set_sensitive(true);
    Ok(header)
}

/// Servers for the proxy tests (issue #1407), here, in `cleanup.rs` and in `mcp.rs`.
#[cfg(test)]
pub(crate) mod proxy_test {
    use std::sync::{Arc, Mutex};

    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    /// The first line of each request a server got.
    pub(crate) type Seen = Arc<Mutex<Vec<String>>>;

    /// A loopback server that answers `{}` to everything: its address, and what it got.
    pub(crate) async fn server() -> (String, Seen) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let seen = Seen::default();
        let log = seen.clone();
        tokio::spawn(async move {
            while let Ok((mut stream, _)) = listener.accept().await {
                let mut head = Vec::new();
                while !head.ends_with(b"\r\n\r\n") {
                    head.push(stream.read_u8().await.unwrap());
                }
                let head = String::from_utf8(head).unwrap();
                log.lock()
                    .unwrap()
                    .push(head.lines().next().unwrap().to_owned());
                let answer = "HTTP/1.1 200 OK\r\ncontent-length: 2\r\nconnection: close\r\n\r\n{}";
                stream.write_all(answer.as_bytes()).await.unwrap();
            }
        });
        (address, seen)
    }

    /// A client builder with `proxy` for every address, as the environment would give it.
    pub(crate) fn through(proxy: &str) -> reqwest::ClientBuilder {
        reqwest::Client::builder().proxy(reqwest::Proxy::all(proxy).unwrap())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Issue #1407: a model server on this Mac gets its request with a proxy set, and the proxy
    /// nothing; a host elsewhere is still reached through the proxy.
    #[tokio::test]
    async fn only_a_server_on_this_mac_is_reached_without_the_proxy() {
        let (local, local_seen) = proxy_test::server().await;
        let (proxy, proxy_seen) = proxy_test::server().await;
        let warm = async |endpoint: &str| {
            let client = proxy_test::through(&proxy);
            ChatHost::with_client("local", endpoint, HeaderMap::new(), client)
                .unwrap()
                .warm("tasks", "a-model")
                .await
                .unwrap();
        };
        warm(&format!("{local}/v1")).await;
        assert_eq!(*proxy_seen.lock().unwrap(), Vec::<String>::new());
        assert_eq!(*local_seen.lock().unwrap(), ["GET /v1/models HTTP/1.1"]);
        warm("http://example.invalid/v1").await;
        assert_eq!(
            *proxy_seen.lock().unwrap(),
            ["GET http://example.invalid/v1/models HTTP/1.1"]
        );
    }

    /// Issue #1036: a `retry-after` past an hour waits an hour, no more; one under it waits as
    /// long as it says; zero, a negative number, a date or junk is no wait.
    #[test]
    fn retry_after_is_seconds_capped_at_an_hour() {
        assert_eq!(wait_of("7200"), Some(Duration::from_secs(3600)));
        assert_eq!(wait_of(" 600 "), Some(Duration::from_secs(600)));
        assert_eq!(wait_of("1.5"), Some(Duration::from_millis(1500)));
        for none in ["0", "-3", "inf", "NaN", "Wed, 17 Dec 2026 10:00:00 GMT", ""] {
            assert_eq!(wait_of(none), None, "{none}");
        }
    }

    /// Issue #1036 (review 1 of PR 1039): a wait further off than the longest one, as after the
    /// clock went back, is dropped and the model is asked; a wait inside it holds.
    #[test]
    fn a_wait_past_the_longest_is_dropped() {
        let host = ChatHost::new("groq", "http://127.0.0.1:1/v1", "").unwrap();
        let set = |model: &str, ahead: Duration| {
            host.limits
                .lock()
                .unwrap()
                .insert(model.to_owned(), SystemTime::now() + ahead);
        };
        set("far", LONGEST_WAIT * 2);
        set("near", Duration::from_secs(60));
        assert!(host.not_limited("far").is_ok());
        assert!(!host.limits.lock().unwrap().contains_key("far"));
        assert_eq!(
            host.not_limited("near").unwrap_err().kind,
            ErrorKind::Limited
        );
    }

    /// AC-4 (#547): the key's header is marked sensitive on both kinds of host, so no `Debug`
    /// print of a request shows it.
    #[test]
    fn the_key_header_is_sensitive() {
        let bearer = ChatHost::new("openai", "https://example.invalid/v1", "k").unwrap();
        assert!(bearer.auth[AUTHORIZATION].is_sensitive());
        let claude = ChatHost::anthropic("anthropic", "https://example.invalid/v1", "k").unwrap();
        assert!(claude.auth["x-api-key"].is_sensitive());
        assert!(!format!("{:?}", claude.auth).contains("\"k\""));
        assert!(!claude.auth.contains_key(AUTHORIZATION));
    }
}
