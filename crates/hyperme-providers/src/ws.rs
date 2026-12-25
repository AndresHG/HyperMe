//! What the streaming speech clients share: the WebSocket handshake with the key in its
//! `Authorization` header, and errors that name the provider and never the key (R-21, R-25).

use std::fmt;
use std::time::Duration;

use futures_util::stream::{SplitSink, SplitStream};
use futures_util::{SinkExt, StreamExt};
use hyperme_core::traits::{Error, ErrorKind};
use tokio::net::TcpStream;
use tokio::time::timeout;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::{HeaderValue, StatusCode};
use tokio_tungstenite::tungstenite::{self, Message};
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);

/// How long one message may wait for the connection to take it (#1481). It waits only once the
/// system's buffer is full, so this is ten seconds in which nothing moved: well past a hiccup, and
/// long before the system itself gives up, which takes minutes.
const STALLED: Duration = Duration::from_secs(10);

/// How long to wait for the final transcript after the end of speech, on top of the audio the
/// provider still has to work through.
const FINAL_TIMEOUT: Duration = Duration::from_secs(30);
/// How much faster than real time a provider works through queued audio, at least. AssemblyAI
/// says 1.25; the others give no figure, so they get the same (#1233).
const THROUGHPUT: f64 = 1.25;

/// How long to wait for the final transcript of `samples` samples at `rate`, in a session open
/// for `open_for`: 30 s, plus the time the provider needs for the audio sent faster than real
/// time. A live dictation, sent as it was spoken, waits the plain 30 s; a Retry of 300 s of saved
/// audio, sent at once, up to 270 s.
pub(crate) fn final_wait(samples: u64, rate: u32, open_for: Duration) -> Duration {
    let sent = Duration::from_secs_f64(samples as f64 / f64::from(rate));
    FINAL_TIMEOUT + sent.saturating_sub(open_for).div_f64(THROUGHPUT)
}

type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;
pub(crate) type Sink = SplitSink<Socket, Message>;
pub(crate) type Stream = SplitStream<Socket>;

pub(crate) fn provider_error(provider: &str, kind: ErrorKind, what: impl fmt::Display) -> Error {
    Error {
        kind,
        message: format!("{provider}: {what}"),
    }
}

/// R-21: which provider, and where to fix it, without the key.
pub(crate) fn auth_error(provider: &str) -> Error {
    provider_error(
        provider,
        ErrorKind::Auth,
        "the key was rejected. Check it in Settings",
    )
}

/// "Speechmatics is busy: too many sessions at once. Try again.": the provider refused a new
/// session for the plan's limit, `why` in its own terms. Words the pill and History can show as
/// they are (R-21).
pub(crate) fn busy_error(name: &str, why: &str) -> Error {
    Error {
        kind: ErrorKind::Busy,
        message: format!("{name} is busy: {why}. Try again."),
    }
}

/// The provider's id with a capital, for a message: "speechmatics" is "Speechmatics".
pub(crate) fn capitalised(provider: &str) -> String {
    let mut name = provider.chars();
    name.next()
        .map(|c| c.to_uppercase().chain(name).collect())
        .unwrap_or_default()
}

pub(crate) fn dropped(provider: &str, e: impl fmt::Display) -> Error {
    provider_error(
        provider,
        ErrorKind::Network,
        format!("the connection dropped: {e}"),
    )
}

/// Sends one message. A connection that takes nothing for [`STALLED`] counts as dropped, so the
/// session fails as on any other drop: the fallback, or the audio kept for Retry.
pub(crate) async fn send(provider: &str, sink: &mut Sink, message: Message) -> Result<(), Error> {
    match timeout(STALLED, sink.send(message)).await {
        Ok(sent) => sent.map_err(|e| dropped(provider, e)),
        Err(_) => Err(dropped(
            provider,
            format!("nothing went through for {} s", STALLED.as_secs()),
        )),
    }
}

/// Opens the socket with `Authorization: Bearer <key>`. A 401 is a key error; other refusals
/// give only the status, since a refusal's body can echo part of the key.
pub(crate) async fn connect(
    provider: &str,
    endpoint: &str,
    key: &str,
) -> Result<(Sink, Stream), Error> {
    connect_with(provider, endpoint, &format!("Bearer {key}")).await
}

/// Opens the socket with `authorization` as the whole `Authorization` header, for a provider
/// that takes the bare key (AssemblyAI). Errors as [`connect`]; neither names the endpoint,
/// which can hold the user's dictionary in its query.
pub(crate) async fn connect_with(
    provider: &str,
    endpoint: &str,
    authorization: &str,
) -> Result<(Sink, Stream), Error> {
    let mut request = endpoint.into_client_request().map_err(|e| {
        provider_error(
            provider,
            ErrorKind::Other,
            format!("the endpoint is not valid: {e}"),
        )
    })?;
    let mut auth = HeaderValue::from_str(authorization).map_err(|_| {
        provider_error(
            provider,
            ErrorKind::Auth,
            "the key has characters a header cannot carry. Check it in Settings",
        )
    })?;
    // Keeps the key out of any debug output of the request.
    auth.set_sensitive(true);
    request.headers_mut().insert("Authorization", auth);
    let connected = timeout(CONNECT_TIMEOUT, connect_async(request))
        .await
        .map_err(|_| provider_error(provider, ErrorKind::Network, "connecting timed out"))?;
    match connected {
        Ok((socket, _)) => Ok(socket.split()),
        Err(tungstenite::Error::Http(response))
            if response.status() == StatusCode::UNAUTHORIZED =>
        {
            Err(auth_error(provider))
        }
        Err(tungstenite::Error::Http(response)) => Err(provider_error(
            provider,
            ErrorKind::Other,
            format!("the connection was refused with HTTP {}", response.status()),
        )),
        Err(other) => Err(provider_error(
            provider,
            ErrorKind::Network,
            format!("could not connect: {other}"),
        )),
    }
}

/// The write half of a session's socket. Dropping it sends a Close frame on a spawned task:
/// Speechmatics counts a session against the plan's limit of sessions at once until it is
/// closed, and a socket dropped without one kept its place for seconds (29 November 2026);
/// AssemblyAI bills for the time a socket is open.
pub(crate) struct Closer(pub(crate) Option<Sink>);

impl Closer {
    /// Only while opening, before anything can take the sink.
    pub(crate) fn get(&mut self) -> &mut Sink {
        self.0
            .as_mut()
            .expect("the sink is taken only when the session ends")
    }
}

impl Drop for Closer {
    fn drop(&mut self) {
        let Some(mut sink) = self.0.take() else {
            return;
        };
        // Without a runtime (the app quitting) the socket just drops.
        if let Ok(runtime) = tokio::runtime::Handle::try_current() {
            runtime.spawn(async move {
                let _ = timeout(Duration::from_secs(2), sink.send(Message::Close(None))).await;
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Issue 1043 AC-4, #1233: the final wait grows with audio sent faster than real time, not
    /// with audio sent as it was spoken, so a stuck live dictation still fails at 30 s and a
    /// Retry is not cut off.
    #[test]
    fn the_final_wait_grows_with_the_backlog_only() {
        let s = Duration::from_secs;
        let wait = |sent: u64, open_for| final_wait(sent * 24_000, 24_000, open_for);
        assert_eq!(wait(300, s(301)), s(30), "a live dictation");
        assert_eq!(wait(300, Duration::ZERO), s(30 + 240), "a Retry");
    }
}
