//! A stand-in for the model an agent asks (spec 507, R-12): it answers Anthropic's Messages API
//! on loopback, and "calls" exactly the tools a test wrote down, one turn after another. No key,
//! no network, nothing spent.

use std::convert::Infallible;
use std::io;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use http_body_util::{BodyExt, Full, LengthLimitError, Limited};
use hyper::body::{Bytes, Incoming};
use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper::{Method, Request, Response, StatusCode};
use hyper_util::rt::TokioIo;
use serde_json::{Value, json};
use tokio::net::TcpListener;
use tokio::sync::Semaphore;

use crate::trace;

/// The key an agent is given for this model.
pub const MADE_UP_KEY: &str = "made-up-for-a-stand-in";

/// Any program on this Mac can reach the port. More than this at once waits, a longer request is not
/// read, and more than this in all is not kept: it can spoil a check, and not fill the memory. Parsed,
/// a request can take many times its length, so it is kept as it came and one is read at a time.
pub(crate) const AT_ONCE: usize = 16;
const LONGEST: usize = 4 << 20;
const MOST: usize = 64 << 20;
/// What keeping one takes besides its own bytes, at most, so that many empty ones count too.
const EACH: usize = 1 << 10;

/// The tools the model calls in one turn, each with its input.
pub type Turn = Vec<(&'static str, Value)>;

/// How much was kept, and whether something was too long to keep.
#[derive(Debug, Default)]
struct Kept {
    bytes: AtomicUsize,
    lost: AtomicBool,
    /// Held while a request is parsed.
    reading: Mutex<()>,
}

/// What a request asked; null when it was not kept or is no JSON.
pub(crate) fn read(asked: &Bytes) -> Value {
    serde_json::from_slice(asked).unwrap_or_default()
}

#[derive(Debug)]
pub struct Model {
    port: u16,
    asked: Arc<Mutex<Vec<Bytes>>>,
    other_key: Arc<AtomicBool>,
    kept: Arc<Kept>,
    server: tokio::task::JoinHandle<()>,
}

impl Model {
    pub async fn start(turns: Vec<Turn>) -> io::Result<Model> {
        Model::serve(turns, None).await
    }

    /// One that answers every request with an error of this status and kind.
    pub async fn refusing(status: u16, kind: &'static str) -> io::Result<Model> {
        Model::serve(Vec::new(), Some((status, kind))).await
    }

    async fn serve(turns: Vec<Turn>, refusal: Option<(u16, &'static str)>) -> io::Result<Model> {
        let listener = TcpListener::bind(("127.0.0.1", 0)).await?;
        let port = listener.local_addr()?.port();
        let asked: Arc<Mutex<Vec<Bytes>>> = Arc::default();
        let (turns, record) = (Arc::new(turns), Arc::clone(&asked));
        let other_key: Arc<AtomicBool> = Arc::default();
        let seen = Arc::clone(&other_key);
        let kept: Arc<Kept> = Arc::default();
        let keeps = Arc::clone(&kept);
        let places = Arc::new(Semaphore::new(AT_ONCE));
        let server = tokio::spawn(async move {
            while let Ok(place) = Arc::clone(&places).acquire_owned().await {
                let Ok((stream, _)) = listener.accept().await else {
                    return;
                };
                let (turns, record) = (Arc::clone(&turns), Arc::clone(&record));
                let open = AT_ONCE - places.available_permits();
                trace::line("size", &json!({"model_at_once": open}));
                let keeps = Arc::clone(&keeps);
                let seen = Arc::clone(&seen);
                let answer = service_fn(move |request| {
                    if holds_other_key(&request) {
                        seen.store(true, Ordering::Relaxed);
                    }
                    let (turns, record) = (Arc::clone(&turns), Arc::clone(&record));
                    answer(request, turns, refusal, record, Arc::clone(&keeps))
                });
                tokio::spawn(async move {
                    let served =
                        http1::Builder::new().serve_connection(TokioIo::new(stream), answer);
                    let _ = served.await;
                    drop(place);
                });
            }
        });
        Ok(Model {
            port,
            asked,
            other_key,
            kept,
            server,
        })
    }

    pub fn address(&self) -> String {
        format!("http://127.0.0.1:{}", self.port)
    }

    /// The body of every request so far, as it came: all that would have left for the model.
    pub(crate) fn asked(&self) -> Vec<Bytes> {
        self.asked.lock().unwrap().clone()
    }

    /// Whether a request was too long to keep. What it held is not known, so nothing was shown.
    pub fn lost(&self) -> bool {
        self.kept.lost.load(Ordering::Relaxed)
    }

    /// Whether a request brought a key that is not the made-up one: a login of the user's. Only
    /// yes or no is kept, never the key.
    pub fn other_key(&self) -> bool {
        self.other_key.load(Ordering::Relaxed)
    }
}

impl Drop for Model {
    fn drop(&mut self) {
        self.server.abort();
    }
}

fn holds_other_key(request: &Request<Incoming>) -> bool {
    ["x-api-key", "authorization"].iter().any(|name| {
        request.headers().get_all(*name).iter().any(|value| {
            let value = value.as_bytes();
            let key = value.strip_prefix(b"Bearer ").unwrap_or(value);
            key != MADE_UP_KEY.as_bytes()
        })
    })
}

async fn answer(
    request: Request<Incoming>,
    turns: Arc<Vec<Turn>>,
    refusal: Option<(u16, &'static str)>,
    record: Arc<Mutex<Vec<Bytes>>>,
    kept: Arc<Kept>,
) -> Result<Response<Full<Bytes>>, Infallible> {
    let reply = |status: StatusCode, kind: &str, body: String| {
        Response::builder()
            .status(status)
            .header("content-type", kind)
            .body(Full::new(Bytes::from(body)))
            .unwrap()
    };
    if request.method() == Method::HEAD {
        return Ok(reply(StatusCode::OK, "text/plain", String::new()));
    }
    if request.method() != Method::POST {
        return Ok(reply(StatusCode::NOT_FOUND, "text/plain", String::new()));
    }
    let counting = request.uri().path().ends_with("/count_tokens");
    let lost = |lost: bool| {
        if lost {
            kept.lost.store(true, Ordering::Relaxed);
        }
        Bytes::new()
    };
    let body = Limited::new(request.into_body(), LONGEST).collect().await;
    let body = match body.map(|body| body.to_bytes()) {
        Ok(body) => {
            let before = kept.bytes.fetch_add(body.len() + EACH, Ordering::Relaxed);
            let size = json!({"request": body.len(), "run": before + body.len()});
            trace::line("size", &size);
            // A copy: what came shares the connection's own buffer, which can be far larger.
            match before > MOST {
                true => lost(true),
                false => Bytes::copy_from_slice(&body),
            }
        }
        Err(error) => lost(error.is::<LengthLimitError>()),
    };
    record.lock().unwrap().push(body.clone());
    if let Some((status, kind)) = refusal {
        let error = json!({"type": "error", "error": {"type": kind, "message": "not now"}});
        let status = StatusCode::from_u16(status).unwrap();
        let mut answer = reply(status, "application/json", error.to_string());
        // As the API says when another try would give the same.
        let again = hyper::header::HeaderValue::from_static("false");
        answer.headers_mut().insert("x-should-retry", again);
        return Ok(answer);
    }
    if counting {
        let body = json!({"input_tokens": 10}).to_string();
        return Ok(reply(StatusCode::OK, "application/json", body));
    }
    let events = {
        let _one = kept.reading.lock().unwrap();
        events(&read(&body), &turns)
    };
    Ok(reply(StatusCode::OK, "text/event-stream", events))
}

/// The turn the conversation is at, as the stream of events the API sends.
fn events(body: &Value, turns: &[Turn]) -> String {
    let list = |value: &Value| value.as_array().cloned().unwrap_or_default();
    // An agent asks the model small things of its own too, without its tools.
    let ours = list(&body["tools"])
        .iter()
        .any(|tool| tool["name"] == "Read");
    let done = list(&body["messages"])
        .iter()
        .filter(|message| message["role"] == "assistant")
        .filter(|message| {
            list(&message["content"])
                .iter()
                .any(|b| b["type"] == "tool_use")
        })
        .count();
    let calls = turns.get(done).filter(|_| ours);
    let mut events = vec![json!({"type": "message_start", "message": {
        "id": format!("msg_{done}"), "type": "message", "role": "assistant",
        "model": body["model"], "content": [], "stop_reason": null, "stop_sequence": null,
        "usage": {"input_tokens": 10, "output_tokens": 1},
    }})];
    let mut block = |index: usize, start: Value, delta: Value| {
        events.push(json!({"type": "content_block_start", "index": index, "content_block": start}));
        events.push(json!({"type": "content_block_delta", "index": index, "delta": delta}));
        events.push(json!({"type": "content_block_stop", "index": index}));
    };
    match calls {
        Some(calls) => {
            for (at, (name, input)) in calls.iter().enumerate() {
                block(
                    at,
                    json!({"type": "tool_use", "id": format!("toolu_{done}_{at}"), "name": name, "input": {}}),
                    json!({"type": "input_json_delta", "partial_json": input.to_string()}),
                );
            }
        }
        None => block(
            0,
            json!({"type": "text", "text": ""}),
            json!({"type": "text_delta", "text": "ok"}),
        ),
    }
    let stop = if calls.is_some() {
        "tool_use"
    } else {
        "end_turn"
    };
    events.push(json!({"type": "message_delta",
        "delta": {"stop_reason": stop, "stop_sequence": null}, "usage": {"output_tokens": 5}}));
    events.push(json!({"type": "message_stop"}));
    events
        .iter()
        .map(|event| {
            format!(
                "event: {}\ndata: {event}\n\n",
                event["type"].as_str().unwrap()
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    use super::*;

    /// Spec 507, Check it, R-23: a login that reaches the stand-in is noticed, in either header.
    #[tokio::test]
    async fn a_key_that_is_not_the_made_up_one_is_noticed() {
        for (header, other) in [
            (format!("x-api-key: {MADE_UP_KEY}"), false),
            (format!("Authorization: Bearer {MADE_UP_KEY}"), false),
            ("x-api-key: another".to_owned(), true),
            ("Authorization: Bearer another".to_owned(), true),
        ] {
            let model = Model::start(Vec::new()).await.unwrap();
            let mut stream = tokio::net::TcpStream::connect(("127.0.0.1", model.port))
                .await
                .unwrap();
            let request =
                format!("GET / HTTP/1.1\r\nHost: here\r\n{header}\r\nConnection: close\r\n\r\n");
            stream.write_all(request.as_bytes()).await.unwrap();
            stream.read_to_end(&mut Vec::new()).await.unwrap();
            assert_eq!(model.other_key(), other, "{header}");
        }
    }

    /// Spec 507, Check it, R-27: what is too long is not kept, and the check hears that it is missing.
    #[tokio::test]
    async fn a_request_that_is_too_long_is_not_kept() {
        for (length, lost) in [(LONGEST, false), (LONGEST + 1, true)] {
            let model = Model::start(Vec::new()).await.unwrap();
            let mut stream = tokio::net::TcpStream::connect(("127.0.0.1", model.port))
                .await
                .unwrap();
            let request = format!(
                "POST /v1/messages HTTP/1.1\r\nHost: here\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n"
            );
            stream.write_all(request.as_bytes()).await.unwrap();
            let body = format!("\"{}\"", "x".repeat(length - 2));
            // It may close before all of it came.
            let _ = stream.write_all(body.as_bytes()).await;
            let _ = stream.read_to_end(&mut Vec::new()).await;
            assert_eq!(model.lost(), lost, "{length}");
            assert_eq!(read(&model.asked()[0]).is_null(), lost, "{length}");
        }
    }
}
