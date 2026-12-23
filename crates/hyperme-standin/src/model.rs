//! A stand-in for the model an agent asks (spec 507, R-12): it answers Anthropic's Messages API
//! on loopback, and "calls" exactly the tools a test wrote down, one turn after another. No key,
//! no network, nothing spent.

use std::convert::Infallible;
use std::io;
use std::sync::{Arc, Mutex};

use http_body_util::{BodyExt, Full};
use hyper::body::{Bytes, Incoming};
use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper::{Method, Request, Response, StatusCode};
use hyper_util::rt::TokioIo;
use serde_json::{Value, json};
use tokio::net::TcpListener;

/// The tools the model calls in one turn, each with its input.
pub type Turn = Vec<(&'static str, Value)>;

#[derive(Debug)]
pub struct Model {
    port: u16,
    asked: Arc<Mutex<Vec<Value>>>,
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
        let asked: Arc<Mutex<Vec<Value>>> = Arc::default();
        let (turns, record) = (Arc::new(turns), Arc::clone(&asked));
        let server = tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                let (turns, record) = (Arc::clone(&turns), Arc::clone(&record));
                let answer = service_fn(move |request| {
                    answer(request, Arc::clone(&turns), refusal, Arc::clone(&record))
                });
                tokio::spawn(http1::Builder::new().serve_connection(TokioIo::new(stream), answer));
            }
        });
        Ok(Model {
            port,
            asked,
            server,
        })
    }

    pub fn address(&self) -> String {
        format!("http://127.0.0.1:{}", self.port)
    }

    /// The body of every request so far: all that would have left for the model.
    pub fn asked(&self) -> Vec<Value> {
        self.asked.lock().unwrap().clone()
    }
}

impl Drop for Model {
    fn drop(&mut self) {
        self.server.abort();
    }
}

async fn answer(
    request: Request<Incoming>,
    turns: Arc<Vec<Turn>>,
    refusal: Option<(u16, &'static str)>,
    record: Arc<Mutex<Vec<Value>>>,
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
    let body = match request.into_body().collect().await {
        Ok(body) => serde_json::from_slice(&body.to_bytes()).unwrap_or_default(),
        Err(_) => Value::Null,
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
    Ok(reply(
        StatusCode::OK,
        "text/event-stream",
        events(&body, &turns),
    ))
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
