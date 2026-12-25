//! A relay on loopback between the app's chat client and OpenRouter (issue #1074).
//!
//! The app's `OpenAiChat` sends what the app sends and nothing more, so it cannot name an
//! OpenRouter host. This relay adds, to each chat request, `provider.order` with the one host
//! chosen for that model and `allow_fallbacks: false` (openrouter.ai/docs/guides/routing/
//! provider-selection), so a run never mixes hosts. It also writes one JSON line per request:
//! the host that served it, the cost OpenRouter charged (`usage.cost`, docs: usage accounting),
//! the tokens and the time from the relay to OpenRouter and back. The `Authorization` header is
//! passed through and never written anywhere.
//!
//! It stops forwarding, with a 402, once the costs it has seen reach the cap, so a run cannot
//! spend past the owner's budget.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use anyhow::{Context, Result, anyhow, bail};
use futures_util::StreamExt;
use hyperme_core::own_runs::check_openrouter_model;
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::time::Instant;

pub const UPSTREAM: &str = "https://openrouter.ai/api/v1";

/// What the relay needs: the host per model, the cap and where the lines go.
pub struct Relay {
    pub routes: HashMap<String, String>,
    pub cap_usd: f64,
    pub log: PathBuf,
}

struct Shared {
    relay: Relay,
    http: reqwest::Client,
    spent: Mutex<f64>,
}

/// `MODEL=HOST`, for example `openai/gpt-oss-20b=groq`. A closed model is refused, so the relay
/// never has a route for one.
pub fn parse_route(spec: &str) -> Result<(String, String)> {
    match spec.split_once('=') {
        Some((model, host)) if !model.is_empty() && !host.is_empty() => {
            check_openrouter_model(model).map_err(|e| anyhow!(e))?;
            Ok((model.to_owned(), host.to_owned()))
        }
        _ => bail!("{spec}: expected MODEL=HOST, for example openai/gpt-oss-20b=groq"),
    }
}

/// Starts the relay and returns its base URL, `http://127.0.0.1:PORT/v1`.
pub async fn start(relay: Relay, http: reqwest::Client, upstream: String) -> Result<String> {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let base = format!("http://{}/v1", listener.local_addr()?);
    let shared = Arc::new(Shared {
        relay,
        http,
        spent: Mutex::new(0.0),
    });
    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            let shared = shared.clone();
            let upstream = upstream.clone();
            tokio::spawn(async move {
                let _ = serve(stream, &shared, &upstream).await;
            });
        }
    });
    Ok(base)
}

/// One request read off a keep-alive connection.
struct Incoming {
    method: String,
    path: String,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

async fn read_one(stream: &mut TcpStream, buf: &mut Vec<u8>) -> Result<Option<Incoming>> {
    let head_end = loop {
        if let Some(i) = find(buf, b"\r\n\r\n") {
            break i;
        }
        let mut chunk = [0u8; 16384];
        let n = stream.read(&mut chunk).await?;
        if n == 0 {
            return Ok(None);
        }
        buf.extend_from_slice(&chunk[..n]);
    };
    let head = String::from_utf8_lossy(&buf[..head_end]).into_owned();
    let mut lines = head.split("\r\n");
    let first = lines.next().context("empty request")?;
    let mut parts = first.split(' ');
    let method = parts.next().unwrap_or("").to_owned();
    let path = parts.next().unwrap_or("").to_owned();
    let mut headers = Vec::new();
    let mut length = 0usize;
    for line in lines {
        if let Some((name, value)) = line.split_once(':') {
            let (name, value) = (name.trim().to_ascii_lowercase(), value.trim().to_owned());
            if name == "content-length" {
                length = value.parse().unwrap_or(0);
            }
            headers.push((name, value));
        }
    }
    let start = head_end + 4;
    while buf.len() < start + length {
        let mut chunk = [0u8; 16384];
        let n = stream.read(&mut chunk).await?;
        if n == 0 {
            bail!("connection closed mid-body");
        }
        buf.extend_from_slice(&chunk[..n]);
    }
    let body = buf[start..start + length].to_vec();
    buf.drain(..start + length);
    Ok(Some(Incoming {
        method,
        path,
        headers,
        body,
    }))
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

async fn serve(mut stream: TcpStream, shared: &Shared, upstream: &str) -> Result<()> {
    let mut buf = Vec::new();
    while let Some(request) = read_one(&mut stream, &mut buf).await? {
        relay_one(&mut stream, shared, upstream, request).await?;
    }
    Ok(())
}

/// The body with the model's host pinned. A model with no route is refused, so a typo never
/// runs on whatever host OpenRouter picks.
pub fn pin(body: &[u8], routes: &HashMap<String, String>) -> Result<(Vec<u8>, String, String)> {
    let mut json: Value = serde_json::from_slice(body).context("request body is not JSON")?;
    let model = json["model"].as_str().unwrap_or("").to_owned();
    let host = routes
        .get(&model)
        .with_context(|| format!("no --openrouter-route for {model}"))?
        .clone();
    // `data_collection: deny` keeps every call off hosts that may store or train on prompts:
    // part 2 sends the owner's own dictations.
    json["provider"] =
        json!({"order": [host], "allow_fallbacks": false, "data_collection": "deny"});
    Ok((serde_json::to_vec(&json)?, model, host))
}

/// The host that served the answer, its cost and tokens, from a whole JSON body or from the
/// last SSE chunks of a streamed one.
pub fn accounting(body: &[u8]) -> Value {
    let text = String::from_utf8_lossy(body);
    let mut provider = Value::Null;
    let mut usage = Value::Null;
    let mut take = |v: &Value| {
        if v["provider"].is_string() {
            provider = v["provider"].clone();
        }
        if v["usage"].is_object() {
            usage = v["usage"].clone();
        }
    };
    if let Ok(v) = serde_json::from_str::<Value>(&text) {
        take(&v);
    } else {
        for line in text.lines() {
            if let Some(data) = line.strip_prefix("data: ")
                && let Ok(v) = serde_json::from_str::<Value>(data)
            {
                take(&v);
            }
        }
    }
    json!({
        "served_by": provider,
        "cost_usd": usage["cost"],
        "input": usage["prompt_tokens"],
        "output": usage["completion_tokens"],
        "reasoning": usage["completion_tokens_details"]["reasoning_tokens"],
    })
}

async fn relay_one(
    stream: &mut TcpStream,
    shared: &Shared,
    upstream: &str,
    request: Incoming,
) -> Result<()> {
    let tail = request.path.strip_prefix("/v1").unwrap_or(&request.path);
    let url = format!("{upstream}{tail}");
    let auth = request
        .headers
        .iter()
        .find(|(n, _)| n == "authorization")
        .map(|(_, v)| v.clone())
        .unwrap_or_default();
    let sent_unix_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    // The wall-clock time, so a call that spans a sleep of the Mac can be found afterwards.
    let mut line = json!({"path": tail, "sent_unix_ms": sent_unix_ms});
    let builder = if request.method == "POST" {
        let spent = *shared.spent.lock().unwrap();
        if spent >= shared.relay.cap_usd {
            let body = format!(
                "{{\"error\":{{\"message\":\"flowbench relay: the cap of USD {} is reached\"}}}}",
                shared.relay.cap_usd
            );
            return write(stream, 402, "application/json", body.as_bytes()).await;
        }
        let (body, model, host) = match pin(&request.body, &shared.relay.routes) {
            Ok(pinned) => pinned,
            Err(e) => {
                let body = json!({"error": {"message": e.to_string()}}).to_string();
                return write(stream, 400, "application/json", body.as_bytes()).await;
            }
        };
        line["model"] = json!(model);
        line["host"] = json!(host);
        shared
            .http
            .post(&url)
            .header("content-type", "application/json")
            .body(body)
    } else {
        shared.http.get(&url)
    };
    let started = Instant::now();
    let resp = builder
        .header("authorization", auth)
        .header("x-title", "flowbench")
        .send()
        .await;
    let resp = match resp {
        Ok(r) => r,
        Err(e) => {
            let body = json!({"error": {"message": format!("relay: {e}")}}).to_string();
            return write(stream, 502, "application/json", body.as_bytes()).await;
        }
    };
    let status = resp.status().as_u16();
    let content_type = resp
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("application/json")
        .to_owned();
    let mut first_ms = None;
    let mut whole = Vec::new();
    if content_type.starts_with("text/event-stream") {
        let head = format!(
            "HTTP/1.1 {status} X\r\ncontent-type: {content_type}\r\ntransfer-encoding: chunked\r\n\r\n"
        );
        // A client that hangs up (the app's cleanup deadline) must not lose the call's cost and
        // log line: keep reading the upstream to its end, and mark the line instead.
        let mut client_closed = stream.write_all(head.as_bytes()).await.is_err();
        let mut body = resp.bytes_stream();
        while let Some(chunk) = body.next().await {
            let chunk = chunk?;
            first_ms.get_or_insert(started.elapsed().as_millis());
            whole.extend_from_slice(&chunk);
            if !client_closed {
                let framed = [
                    format!("{:x}\r\n", chunk.len()).as_bytes(),
                    &chunk[..],
                    b"\r\n",
                ]
                .concat();
                client_closed = stream.write_all(&framed).await.is_err();
            }
        }
        if !client_closed {
            client_closed = stream.write_all(b"0\r\n\r\n").await.is_err();
        }
        line["client_closed"] = json!(client_closed);
    } else {
        whole = resp.bytes().await?.to_vec();
        write(stream, status, &content_type, &whole).await?;
    }
    if request.method == "POST" {
        let account = accounting(&whole);
        if let Some(cost) = account["cost_usd"].as_f64() {
            *shared.spent.lock().unwrap() += cost;
        }
        line["status"] = json!(status);
        line["upstream_ms"] = json!(started.elapsed().as_millis());
        line["first_chunk_ms"] = json!(first_ms);
        for (k, v) in account.as_object().into_iter().flatten() {
            line[k] = v.clone();
        }
        line["spent_usd"] = json!(*shared.spent.lock().unwrap());
        if status >= 400 {
            line["error"] = json!(
                String::from_utf8_lossy(&whole)
                    .chars()
                    .take(300)
                    .collect::<String>()
            );
        }
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&shared.relay.log)
        {
            use std::io::Write;
            let _ = writeln!(f, "{line}");
        }
    }
    Ok(())
}

async fn write(stream: &mut TcpStream, status: u16, content_type: &str, body: &[u8]) -> Result<()> {
    let head = format!(
        "HTTP/1.1 {status} X\r\ncontent-type: {content_type}\r\ncontent-length: {}\r\n\r\n",
        body.len()
    );
    stream.write_all(head.as_bytes()).await?;
    stream.write_all(body).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Owner's rule of 24 December 2026: the relay takes no route for a closed model, so none
    /// passes through it, from flowbench or from another tool with `--relay-only`.
    #[test]
    fn a_route_for_a_closed_model_is_refused() {
        assert!(parse_route("openai/gpt-oss-20b=groq").is_ok());
        let error = parse_route("anthropic/claude-haiku-5.5=anthropic").unwrap_err();
        assert!(error.to_string().contains("Anthropic's own API"), "{error}");
    }

    #[test]
    fn pins_the_one_host_and_no_fallback() {
        let routes = HashMap::from([("openai/gpt-oss-20b".to_owned(), "groq".to_owned())]);
        let (body, model, host) =
            pin(br#"{"model":"openai/gpt-oss-20b","messages":[]}"#, &routes).unwrap();
        let v: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(
            (model.as_str(), host.as_str()),
            ("openai/gpt-oss-20b", "groq")
        );
        assert_eq!(
            v["provider"],
            json!({"order": ["groq"], "allow_fallbacks": false, "data_collection": "deny"})
        );
        assert!(pin(br#"{"model":"other/x"}"#, &routes).is_err());
    }

    #[test]
    fn reads_cost_and_host_from_whole_and_streamed_answers() {
        let whole = br#"{"provider":"Groq","usage":{"prompt_tokens":10,"completion_tokens":2,"cost":0.0001}}"#;
        let a = accounting(whole);
        assert_eq!(a["served_by"], "Groq");
        assert_eq!(a["cost_usd"], 0.0001);
        let sse = b"data: {\"provider\":\"Groq\",\"choices\":[]}\n\ndata: {\"usage\":{\"prompt_tokens\":3,\"completion_tokens\":1,\"cost\":0.5}}\n\ndata: [DONE]\n\n";
        let b = accounting(sse);
        assert_eq!(
            (b["served_by"].as_str(), b["cost_usd"].as_f64()),
            (Some("Groq"), Some(0.5))
        );
    }

    #[tokio::test]
    async fn relays_pinned_and_stops_at_the_cap() {
        let answer =
            r#"{"provider":"Groq","usage":{"prompt_tokens":1,"completion_tokens":1,"cost":2.0}}"#;
        let (upstream, served) =
            crate::testserver::serve(vec![crate::testserver::ok("application/json", answer)]).await;
        let dir = std::env::temp_dir().join(format!("orproxy-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let relay = Relay {
            routes: HashMap::from([("m".to_owned(), "groq".to_owned())]),
            cap_usd: 1.0,
            log: dir.join("log.jsonl"),
        };
        let base = start(relay, reqwest::Client::new(), upstream)
            .await
            .unwrap();
        let http = reqwest::Client::new();
        let first = http
            .post(format!("{base}/chat/completions"))
            .bearer_auth("test-key")
            .body(r#"{"model":"m"}"#)
            .send()
            .await
            .unwrap();
        assert_eq!(first.status(), 200);
        let sent = served.await.unwrap();
        assert!(sent[0].contains(r#""allow_fallbacks":false"#));
        assert!(
            sent[0]
                .to_ascii_lowercase()
                .contains("authorization: bearer test-key")
        );
        let log = std::fs::read_to_string(dir.join("log.jsonl")).unwrap();
        assert!(!log.contains("test-key"));
        let second = http
            .post(format!("{base}/chat/completions"))
            .body(r#"{"model":"m"}"#)
            .send()
            .await
            .unwrap();
        assert_eq!(second.status(), 402);
    }

    /// A client that hangs up mid-stream (the app's cleanup deadline) still leaves the call's
    /// cost in the log and the cap, marked `client_closed` (#1074 critic, item 4).
    #[tokio::test]
    async fn logs_the_cost_when_the_client_hangs_up_mid_stream() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        use tokio::net::{TcpListener, TcpStream};
        let upstream = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let upstream_url = format!("http://{}/v1", upstream.local_addr().unwrap());
        tokio::spawn(async move {
            let (mut s, _) = upstream.accept().await.unwrap();
            let mut buf = [0u8; 4096];
            let _ = s.read(&mut buf).await.unwrap();
            s.write_all(
                b"HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\nconnection: close\r\n\r\n",
            )
            .await
            .unwrap();
            for part in [
                "data: {\"provider\":\"Groq\",\"choices\":[]}\n\n",
                "data: {\"choices\":[]}\n\n",
                "data: {\"usage\":{\"prompt_tokens\":3,\"completion_tokens\":1,\"cost\":0.25}}\n\ndata: [DONE]\n\n",
            ] {
                s.write_all(part.as_bytes()).await.unwrap();
                s.flush().await.unwrap();
                tokio::time::sleep(std::time::Duration::from_millis(200)).await;
            }
        });
        let dir = std::env::temp_dir().join(format!("orproxy-hangup-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let log = dir.join("log.jsonl");
        let _ = std::fs::remove_file(&log);
        let relay = Relay {
            routes: HashMap::from([("m".to_owned(), "groq".to_owned())]),
            cap_usd: 1.0,
            log: log.clone(),
        };
        let base = start(relay, reqwest::Client::new(), upstream_url)
            .await
            .unwrap();
        let addr = base.trim_start_matches("http://").trim_end_matches("/v1");
        let mut client = TcpStream::connect(addr).await.unwrap();
        let body = r#"{"model":"m","stream":true}"#;
        client
            .write_all(
                format!(
                    "POST /v1/chat/completions HTTP/1.1\r\nhost: x\r\ncontent-type: application/json\r\ncontent-length: {}\r\n\r\n{body}",
                    body.len()
                )
                .as_bytes(),
            )
            .await
            .unwrap();
        let mut first = [0u8; 64];
        assert!(client.read(&mut first).await.unwrap() > 0);
        drop(client);
        let mut line = String::new();
        for _ in 0..40 {
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
            line = std::fs::read_to_string(&log).unwrap_or_default();
            if !line.is_empty() {
                break;
            }
        }
        let v: Value = serde_json::from_str(line.trim()).expect("one log line");
        assert_eq!(v["cost_usd"], 0.25);
        assert_eq!(v["client_closed"], true);
        assert_eq!(v["spent_usd"], 0.25);
    }
}
