//! Spec 975, slice 4 (R-14, 7.4): the browser every sign-in opens under a rig scenario. It
//! makes one GET to the stand-in Google connector's sign-in address, reads the redirect the
//! stand-in answers, and makes one GET to it, which must be the app's own `127.0.0.1` redirect
//! that the sign-in named. Any other address is refused, so Linear's and GitHub's sign-ins fail
//! under a scenario and no sign-in ever reaches a real browser.
//!
//! `Browser::open` is synchronous and the app's listener accepts the redirect only after it
//! returns (`oauth.rs`, `sign_in_detailed`), so the two fetches run on a task of their own.

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use url::Url;

/// The rig's browser (R-14).
#[derive(Debug, Default, Clone, Copy)]
pub struct RigBrowser;

impl hyperme_providers::oauth::Browser for RigBrowser {
    fn open(&self, url: &str) -> Result<(), String> {
        let auth = super::google::addresses().map(|a| a.auth);
        admitted(url, auth.as_deref())?;
        let url = url.to_owned();
        tauri::async_runtime::spawn(async move {
            if let Err(why) = follow(&url, auth.as_deref()).await {
                tracing::warn!("rig browser: {why}");
            }
        });
        Ok(())
    }
}

/// `url` when it is the stand-in's sign-in address `auth` (with its query), or the rig
/// browser's refusal.
pub fn admitted(url: &str, auth: Option<&str>) -> Result<Url, String> {
    let refuse = || {
        format!(
            "the rig browser opens only the stand-in Google connector's sign-in, not {}",
            without_query(url)
        )
    };
    let auth = auth.ok_or_else(refuse)?;
    let (parsed, auth) = (
        Url::parse(url).map_err(|_| refuse())?,
        Url::parse(auth).map_err(|_| refuse())?,
    );
    if place(&parsed) != place(&auth) || !loopback(&parsed) {
        return Err(refuse());
    }
    Ok(parsed)
}

/// What a sign-in does in a person's browser, done by the rig: the stand-in's sign-in page,
/// then the redirect it answers, which must be the `redirect_uri` the sign-in named and on the
/// app's own `127.0.0.1` listener. Returns the redirect it fetched.
pub async fn follow(url: &str, auth: Option<&str>) -> Result<String, String> {
    let sign_in = admitted(url, auth)?;
    let named = sign_in
        .query_pairs()
        .find(|(k, _)| k == "redirect_uri")
        .map(|(_, v)| v.into_owned())
        .ok_or("the sign-in names no redirect_uri")?;
    let (status, location) = get(&sign_in).await?;
    if !(300..400).contains(&status) {
        return Err(format!(
            "the stand-in's sign-in answered {status}, not a redirect"
        ));
    }
    let location = location.ok_or("the stand-in's redirect has no location")?;
    let redirect = Url::parse(&location).map_err(|e| format!("a redirect that is no URL: {e}"))?;
    let named = Url::parse(&named).map_err(|e| format!("a redirect_uri that is no URL: {e}"))?;
    if !loopback(&redirect) || place(&redirect) != place(&named) {
        return Err(format!(
            "the rig browser follows only the app's own redirect, not {}",
            without_query(&location)
        ));
    }
    get(&redirect).await?;
    Ok(location)
}

/// The scheme, host, port and path of `url`, without its query.
fn place(url: &Url) -> &str {
    &url[..url::Position::AfterPath]
}

/// `http` on `127.0.0.1`, with a port: the only addresses the rig browser fetches.
fn loopback(url: &Url) -> bool {
    url.scheme() == "http" && url.host_str() == Some("127.0.0.1") && url.port().is_some()
}

/// The address without its query, for a message: the query carries the sign-in's `state`.
fn without_query(url: &str) -> &str {
    url.split(['?', '#']).next().unwrap_or(url)
}

/// One HTTP/1.1 GET to a loopback `url`: its status and `location` header.
async fn get(url: &Url) -> Result<(u16, Option<String>), String> {
    let port = url.port().ok_or("no port")?;
    let mut tcp = tokio::net::TcpStream::connect(("127.0.0.1", port))
        .await
        .map_err(|e| format!("cannot reach 127.0.0.1:{port}: {e}"))?;
    let target = match url.query() {
        Some(q) => format!("{}?{q}", url.path()),
        None => url.path().to_owned(),
    };
    let request =
        format!("GET {target} HTTP/1.1\r\nhost: 127.0.0.1:{port}\r\nconnection: close\r\n\r\n");
    tcp.write_all(request.as_bytes())
        .await
        .map_err(|e| e.to_string())?;
    let mut bytes = Vec::new();
    let mut buffer = [0u8; 4096];
    // The head is enough: a listener that keeps the connection open after it is not waited on.
    loop {
        let read = tcp.read(&mut buffer).await.map_err(|e| e.to_string())?;
        if read == 0 {
            break;
        }
        bytes.extend_from_slice(&buffer[..read]);
        if bytes.windows(4).any(|w| w == b"\r\n\r\n") {
            break;
        }
    }
    let head = String::from_utf8_lossy(&bytes);
    let status = head
        .lines()
        .next()
        .and_then(|l| l.split(' ').nth(1))
        .and_then(|s| s.parse().ok())
        .ok_or("no HTTP answer")?;
    let location = head.lines().find_map(|l| {
        let (name, value) = l.split_once(':')?;
        name.trim()
            .eq_ignore_ascii_case("location")
            .then(|| value.trim().to_owned())
    });
    Ok((status, location))
}
