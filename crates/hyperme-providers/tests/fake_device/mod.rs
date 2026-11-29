//! A fake of GitHub's device-flow endpoints on loopback (#339, AC-10): `POST /device/code`
//! hands out a code, `POST /token` answers each poll from a script (pending, slow down, denied,
//! expired, a token) and refreshes with a known refresh token. No network, no real token.

#![allow(dead_code)]

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};

use reqwest::Url;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

/// One scripted answer to a poll.
#[derive(Clone, Debug)]
pub enum Poll {
    Pending,
    /// A 307 to `/elsewhere` on the same server, which a client must not follow.
    Redirect,
    /// A server error page, not JSON: a blip on the way.
    Garbage,
    /// `slow_down`, with the new interval when `Some`.
    SlowDown(Option<u64>),
    Denied,
    Expired,
    /// A token that does not expire.
    Token,
    /// A token with a refresh token, as with "Expire user access tokens" on.
    Expiring,
}

#[derive(Default)]
struct State {
    script: VecDeque<Poll>,
    requests: Vec<(String, HashMap<String, String>)>,
    interval: u64,
    expires_in: u64,
    refresh_tokens: Vec<String>,
    /// Refresh works only with a client secret, as GitHub documents.
    refresh_needs_secret: bool,
    /// The page the code answer names.
    verification: String,
    next: u32,
}

#[derive(Clone)]
pub struct FakeDevice {
    base: String,
    state: Arc<Mutex<State>>,
}

impl FakeDevice {
    pub async fn start(script: Vec<Poll>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let state = Arc::new(Mutex::new(State {
            script: script.into(),
            interval: 5,
            expires_in: 900,
            verification: "https://github.com/login/device".to_owned(),
            ..State::default()
        }));
        let shared = state.clone();
        tokio::spawn(async move {
            loop {
                let Ok((stream, _)) = listener.accept().await else {
                    return;
                };
                let shared = shared.clone();
                tokio::spawn(async move { serve(stream, shared).await });
            }
        });
        FakeDevice { base, state }
    }

    pub fn device_url(&self) -> String {
        format!("{}/device/code", self.base)
    }

    pub fn token_url(&self) -> String {
        format!("{}/token", self.base)
    }

    pub fn set_expires_in(&self, seconds: u64) {
        self.state.lock().unwrap().expires_in = seconds;
    }

    /// Names another page in the code answer, as a tampered answer would.
    pub fn set_verification(&self, url: &str) {
        self.state.lock().unwrap().verification = url.to_owned();
    }

    pub fn refresh_needs_secret(&self) {
        self.state.lock().unwrap().refresh_needs_secret = true;
    }

    /// Every request, by path, with its form.
    pub fn requests(&self) -> Vec<(String, HashMap<String, String>)> {
        self.state.lock().unwrap().requests.clone()
    }

    pub fn polls(&self) -> usize {
        self.requests()
            .iter()
            .filter(|(path, form)| {
                path == "/token"
                    && form.get("grant_type").map(String::as_str)
                        == Some("urn:ietf:params:oauth:grant-type:device_code")
            })
            .count()
    }
}

fn pairs(query: &str) -> HashMap<String, String> {
    let url = Url::parse(&format!("http://x/?{query}")).unwrap();
    url.query_pairs().into_owned().collect()
}

fn reply(status: &str, body: &str) -> String {
    format!(
        "HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
        body.len()
    )
}

fn error(code: &str) -> String {
    // GitHub answers poll errors with 200 and an `error` field.
    reply("200 OK", &serde_json::json!({ "error": code }).to_string())
}

async fn serve(mut stream: TcpStream, state: Arc<Mutex<State>>) {
    let (head, body) = read_request(&mut stream).await;
    let first = head.lines().next().unwrap_or_default().to_owned();
    let path = first.split(' ').nth(1).unwrap_or_default().to_owned();
    let form = pairs(&body);
    let response = {
        let mut s = state.lock().unwrap();
        s.requests.push((path.clone(), form.clone()));
        match path.as_str() {
            "/device/code" => reply(
                "200 OK",
                &serde_json::json!({
                    "device_code": "fake-device-code",
                    "user_code": "WDJB-MJHT",
                    "verification_uri": s.verification,
                    "expires_in": s.expires_in,
                    "interval": s.interval,
                })
                .to_string(),
            ),
            "/token" => match form.get("grant_type").map(String::as_str) {
                Some("urn:ietf:params:oauth:grant-type:device_code") => {
                    match s.script.pop_front().unwrap_or(Poll::Pending) {
                        Poll::Pending => error("authorization_pending"),
                        Poll::Redirect => "HTTP/1.1 307 Temporary Redirect\r\nlocation: /elsewhere\r\ncontent-length: 0\r\nconnection: close\r\n\r\n"
                            .to_owned(),
                        Poll::Garbage => "HTTP/1.1 502 Bad Gateway\r\ncontent-type: text/html\r\ncontent-length: 5\r\nconnection: close\r\n\r\n<html"
                            .to_owned(),
                        Poll::SlowDown(None) => error("slow_down"),
                        Poll::SlowDown(Some(interval)) => reply(
                            "200 OK",
                            &serde_json::json!({ "error": "slow_down", "interval": interval })
                                .to_string(),
                        ),
                        Poll::Denied => error("access_denied"),
                        Poll::Expired => error("expired_token"),
                        Poll::Token => {
                            s.next += 1;
                            reply(
                                "200 OK",
                                &serde_json::json!({
                                    "access_token": format!("fake-gh-token-{}", s.next),
                                    "token_type": "bearer",
                                    "scope": form.get("scope").cloned().unwrap_or_default(),
                                })
                                .to_string(),
                            )
                        }
                        Poll::Expiring => {
                            s.next += 1;
                            let refresh = format!("fake-gh-refresh-{}", s.next);
                            s.refresh_tokens.push(refresh.clone());
                            reply(
                                "200 OK",
                                &serde_json::json!({
                                    "access_token": format!("fake-gh-token-{}", s.next),
                                    "expires_in": 28800,
                                    "refresh_token": refresh,
                                    "refresh_token_expires_in": 15_897_600,
                                    "token_type": "bearer",
                                })
                                .to_string(),
                            )
                        }
                    }
                }
                Some("refresh_token") => {
                    let known = form
                        .get("refresh_token")
                        .is_some_and(|t| s.refresh_tokens.contains(t));
                    if s.refresh_needs_secret && !form.contains_key("client_secret") {
                        reply("200 OK", r#"{"error":"incorrect_client_credentials"}"#)
                    } else if known {
                        s.next += 1;
                        reply(
                            "200 OK",
                            &serde_json::json!({
                                "access_token": format!("fake-gh-token-{}", s.next),
                                "expires_in": 28800,
                                "token_type": "bearer",
                            })
                            .to_string(),
                        )
                    } else {
                        reply("200 OK", r#"{"error":"bad_refresh_token"}"#)
                    }
                }
                _ => error("unsupported_grant_type"),
            },
            _ => reply("404 Not Found", "{}"),
        }
    };
    let _ = stream.write_all(response.as_bytes()).await;
    let _ = stream.shutdown().await;
}

async fn read_request(stream: &mut TcpStream) -> (String, String) {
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
