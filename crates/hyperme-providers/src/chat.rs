//! One model host: its HTTP client, key and error handling, shared by cleanup and the
//! voice-command models. OpenAI-compatible hosts take the key as a Bearer header; Anthropic's
//! Messages API takes it as `x-api-key` (issue #547). Sharing it shares the connection pool, so the classifier
//! (specs/27-voice-commands, C-8) and a Commands model on the same host find the connection the
//! cleanup warm-up opened on key-down (R-34).

use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use hyperme_core::traits::{Error, ErrorKind};
use reqwest::StatusCode;
use reqwest::header::{AUTHORIZATION, HeaderMap, HeaderName, HeaderValue};
use serde_json::Value;

use crate::cleanup::{model_not_found, provider_error};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// The Messages API version sent to Anthropic: docs.claude.com, "Versions"; the request sends no
/// sampling field, so the oldest stable version and the newest read it the same. Commands keep it
/// until spec 560's slice 2.
const ANTHROPIC_VERSION: &str = "2023-06-01";

/// The version the provider layer sends (spec 560, R-16): the one Anthropic's docs use
/// (platform.claude.com/docs, checked 6 December 2026). It refuses `temperature`, `top_p` and
/// `top_k`, which no request sends.
pub(crate) const ANTHROPIC_LAYER_VERSION: &str = "2026-10-21";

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
        Self::with_headers(
            provider,
            endpoint,
            auth,
            reqwest::redirect::Policy::default(),
        )
    }

    /// Anthropic's Messages API: the key as `x-api-key`, and the API version.
    pub fn anthropic(provider: &str, endpoint: &str, key: &str) -> Result<Self, Error> {
        Self::anthropic_at(provider, endpoint, key, ANTHROPIC_VERSION)
    }

    /// [`ChatHost::anthropic`] at another API `version`.
    pub(crate) fn anthropic_at(
        provider: &str,
        endpoint: &str,
        key: &str,
        version: &'static str,
    ) -> Result<Self, Error> {
        let mut auth = HeaderMap::new();
        auth.insert(HeaderName::from_static("x-api-key"), secret(provider, key)?);
        auth.insert(
            HeaderName::from_static("anthropic-version"),
            HeaderValue::from_static(version),
        );
        // reqwest drops `Authorization` on a redirect to another host, but not `x-api-key`, so
        // this host follows no redirect at all.
        Self::with_headers(provider, endpoint, auth, reqwest::redirect::Policy::none())
    }

    fn with_headers(
        provider: &str,
        endpoint: &str,
        auth: HeaderMap,
        redirect: reqwest::redirect::Policy,
    ) -> Result<Self, Error> {
        let http = reqwest::Client::builder()
            .connect_timeout(CONNECT_TIMEOUT)
            .redirect(redirect)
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

    /// Sends `body` to `/chat/completions`. The response is not checked yet.
    pub(crate) async fn post_chat(
        &self,
        role: &str,
        body: &Value,
    ) -> Result<reqwest::Response, Error> {
        self.post(role, "chat/completions", body).await
    }

    /// Sends `body` to `{endpoint}/{path}`. The response is not checked yet.
    pub(crate) async fn post(
        &self,
        role: &str,
        path: &str,
        body: &Value,
    ) -> Result<reqwest::Response, Error> {
        self.authorized(self.http.post(format!("{}/{path}", self.endpoint)))
            .json(body)
            .send()
            .await
            .map_err(|e| self.network(role, &e))
    }

    /// Opens the connection ahead of time (R-2, R-34): `GET /models`, its body read so the
    /// connection goes back to the pool.
    pub(crate) async fn warm(&self, role: &str, model: &str) -> Result<(), Error> {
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
        let body = response.text().await.unwrap_or_default();
        Err(self.failure(status, &body, model))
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

impl ChatHost {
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

#[cfg(test)]
mod tests {
    use super::*;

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
