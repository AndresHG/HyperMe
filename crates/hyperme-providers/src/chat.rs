//! One OpenAI-compatible chat host: its HTTP client, key and error handling, shared by cleanup
//! and the voice-command models. Sharing it shares the connection pool, so the classifier
//! (specs/27-voice-commands, C-8) and a Commands model on the same host find the connection the
//! cleanup warm-up opened on key-down (R-34).

use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use hyperme_core::traits::{Error, ErrorKind};
use reqwest::StatusCode;
use reqwest::header::{AUTHORIZATION, HeaderValue};
use serde_json::Value;

use crate::cleanup::{model_not_found, provider_error};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// A host and the key for it. Cloning it shares the client and its connections.
#[derive(Clone)]
pub struct ChatHost {
    http: Arc<reqwest::Client>,
    /// The provider name from the config, used in messages (R-21).
    provider: String,
    /// Base URL, without a trailing slash.
    endpoint: String,
    /// The `Authorization` header, marked sensitive. `None` for a server that needs no key, such
    /// as one on this Mac, so no header is sent at all.
    auth: Option<HeaderValue>,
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
    /// `key` comes from the keychain; empty for a server that needs none.
    pub fn new(provider: &str, endpoint: &str, key: &str) -> Result<Self, Error> {
        let auth = if key.is_empty() {
            None
        } else {
            let mut auth = HeaderValue::from_str(&format!("Bearer {key}")).map_err(|_| {
                provider_error(
                    provider,
                    ErrorKind::Auth,
                    "the key has characters a header cannot carry. Check it in Settings",
                )
            })?;
            auth.set_sensitive(true);
            Some(auth)
        };
        let http = reqwest::Client::builder()
            .connect_timeout(CONNECT_TIMEOUT)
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
        match &self.auth {
            Some(auth) => request.header(AUTHORIZATION, auth.clone()),
            None => request,
        }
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
        self.authorized(
            self.http
                .post(format!("{}/chat/completions", self.endpoint)),
        )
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
