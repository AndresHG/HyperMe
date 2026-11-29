//! The OAuth device flow ([RFC 8628](https://www.rfc-editor.org/rfc/rfc8628)) as GitHub runs it
//! (docs.github.com, "Authorizing OAuth apps", device flow), for "Sign in with GitHub" (#339).
//!
//! HyperMe asks for a device code with the app's public client ID and the scope the user chose,
//! shows the user code, and polls the token endpoint no faster than the interval GitHub gives
//! until the user approves in the browser. There is no client secret. No token or device code
//! appears in a `Debug` output or an error.

use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::time::Duration;

use hyperme_core::registry::DeviceEndpoints;
use reqwest::header::{ACCEPT, CONTENT_TYPE, HeaderValue};
use serde_json::Value;

use crate::oauth::OAuthError;

/// RFC 8628, 3.5: `slow_down` adds 5 seconds when the server gives no new interval.
const SLOW_DOWN_STEP: Duration = Duration::from_secs(5);

/// RFC 8628, 3.2: the interval when the server gives none.
const DEFAULT_INTERVAL: Duration = Duration::from_secs(5);

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

/// Waits between polls. The app sleeps; tests record the lengths and go on at once.
pub trait Pause: Send + Sync {
    fn pause(&self, length: Duration) -> Pin<Box<dyn Future<Output = ()> + Send + '_>>;
}

/// Sleeps on the Tokio clock.
#[derive(Debug, Default, Clone, Copy)]
pub struct Sleep;

impl Pause for Sleep {
    fn pause(&self, length: Duration) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        Box::pin(tokio::time::sleep(length))
    }
}

/// What the user needs to approve the sign-in. `Debug` hides the device code.
#[derive(Clone)]
pub struct DeviceCode {
    device_code: String,
    /// The code the user types at `verification_uri`, such as `WDJB-MJHT`.
    pub user_code: String,
    pub verification_uri: String,
    pub expires_in: Duration,
    pub interval: Duration,
}

impl fmt::Debug for DeviceCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DeviceCode")
            .field("user_code", &self.user_code)
            .field("verification_uri", &self.verification_uri)
            .field("expires_in", &self.expires_in)
            .field("interval", &self.interval)
            .finish_non_exhaustive()
    }
}

/// The token a finished sign-in gives. `Debug` shows only what GitHub granted.
#[derive(Clone)]
pub struct DeviceToken {
    pub(crate) access: String,
    /// Only when the app's tokens expire ("Expire user access tokens" on).
    pub(crate) refresh: Option<String>,
    /// The scopes GitHub granted, space- or comma-separated as it sends them.
    pub scope: String,
}

impl fmt::Debug for DeviceToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DeviceToken")
            .field("scope", &self.scope)
            .field("refresh", &self.refresh.is_some())
            .finish_non_exhaustive()
    }
}

/// The device flow of one app.
pub struct DeviceClient {
    endpoints: DeviceEndpoints,
    http: reqwest::Client,
}

impl fmt::Debug for DeviceClient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DeviceClient")
            .field("endpoints", &self.endpoints)
            .finish_non_exhaustive()
    }
}

impl DeviceClient {
    pub fn new(endpoints: &DeviceEndpoints) -> Self {
        // No redirects: a 307 on the token POST would resend the device code elsewhere.
        let http = reqwest::Client::builder()
            .connect_timeout(CONNECT_TIMEOUT)
            .timeout(REQUEST_TIMEOUT)
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .unwrap_or_default();
        DeviceClient {
            endpoints: endpoints.clone(),
            http,
        }
    }

    /// Asks for a device code with only `scopes` (AC-3).
    pub async fn start(&self, scopes: &[&str]) -> Result<DeviceCode, OAuthError> {
        let scope = scopes.join(" ");
        let json = self
            .post(
                &self.endpoints.device_url,
                &[
                    ("client_id", self.endpoints.client_id.as_str()),
                    ("scope", &scope),
                ],
            )
            .await?;
        if let Some(error) = json["error"].as_str() {
            return Err(OAuthError::Provider {
                status: 200,
                error: crate::oauth::oauth_code(error),
            });
        }
        let field = |name: &str| {
            json[name]
                .as_str()
                .filter(|v| !v.is_empty())
                .map(str::to_owned)
                .ok_or_else(|| OAuthError::Network(format!("the device code answer has no {name}")))
        };
        let verification_uri = field("verification_uri")?;
        if verification_uri != self.endpoints.verification_page {
            // HyperMe opens only the preset's page, never one the answer names.
            return Err(OAuthError::Config(
                "the sign-in answer named an unexpected page".to_owned(),
            ));
        }
        Ok(DeviceCode {
            device_code: field("device_code")?,
            user_code: field("user_code")?,
            verification_uri,
            expires_in: Duration::from_secs(json["expires_in"].as_u64().unwrap_or(900)),
            interval: json["interval"]
                .as_u64()
                .map_or(DEFAULT_INTERVAL, Duration::from_secs),
        })
    }

    /// Polls until the user approves, refuses, or the code expires (AC-4). Each poll comes after
    /// a pause of the current interval, so HyperMe never polls faster than GitHub allows.
    pub async fn wait(
        &self,
        code: &DeviceCode,
        pause: &dyn Pause,
    ) -> Result<DeviceToken, OAuthError> {
        let mut interval = code.interval;
        let mut waited = Duration::ZERO;
        loop {
            if waited + interval > code.expires_in {
                return Err(OAuthError::CodeExpired);
            }
            pause.pause(interval).await;
            waited += interval;
            let answer = self
                .post(
                    &self.endpoints.token_url,
                    &[
                        ("client_id", self.endpoints.client_id.as_str()),
                        ("device_code", code.device_code.as_str()),
                        ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
                    ],
                )
                .await;
            let json = match answer {
                Ok(json) => json,
                // A blip on the way: the next poll, an interval later, tries again until the
                // code expires (review of PR 342).
                Err(OAuthError::Network(_)) => continue,
                Err(other) => return Err(other),
            };
            match json["error"].as_str() {
                None => return token(&json),
                Some("authorization_pending") => {}
                Some("slow_down") => {
                    interval = json["interval"]
                        .as_u64()
                        .map_or(interval + SLOW_DOWN_STEP, Duration::from_secs);
                }
                Some("expired_token") => return Err(OAuthError::CodeExpired),
                Some("access_denied") => {
                    return Err(OAuthError::Denied("access_denied".to_owned()));
                }
                Some(other) => {
                    return Err(OAuthError::Provider {
                        status: 200,
                        error: crate::oauth::oauth_code(other),
                    });
                }
            }
        }
    }

    /// Posts a form and reads the JSON answer. GitHub answers JSON only when asked.
    async fn post(&self, url: &str, form: &[(&str, &str)]) -> Result<Value, OAuthError> {
        let response = self
            .http
            .post(url)
            .header(ACCEPT, HeaderValue::from_static("application/json"))
            .header(
                CONTENT_TYPE,
                HeaderValue::from_static("application/x-www-form-urlencoded"),
            )
            .body(crate::oauth::form(form))
            .send()
            .await
            .map_err(|error| OAuthError::Network(error.without_url().to_string()))?;
        let status = response.status();
        let body = response
            .text()
            .await
            .map_err(|error| OAuthError::Network(error.without_url().to_string()))?;
        let json: Value = serde_json::from_str(&body).map_err(|_| {
            OAuthError::Network(format!("GitHub answered {} without JSON", status.as_u16()))
        })?;
        if !status.is_success() && json["error"].is_null() {
            return Err(OAuthError::Provider {
                status: status.as_u16(),
                error: "no error code".to_owned(),
            });
        }
        Ok(json)
    }
}

fn token(json: &Value) -> Result<DeviceToken, OAuthError> {
    let access = json["access_token"]
        .as_str()
        .filter(|t| !t.is_empty())
        .ok_or_else(|| OAuthError::Network("the token answer has no access_token".to_owned()))?;
    Ok(DeviceToken {
        access: access.to_owned(),
        refresh: json["refresh_token"]
            .as_str()
            .filter(|t| !t.is_empty())
            .map(str::to_owned),
        scope: json["scope"].as_str().unwrap_or_default().to_owned(),
    })
}
