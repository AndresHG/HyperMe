//! A fake of the few Gmail and Calendar REST endpoints the test-account seeder uses
//! (`examples/test_account.rs`, T-3 PR 1 of docs/plans/2026-12-10-test-system.md), on loopback,
//! with the shapes of Google's reference as read on 10 December 2026:
//!
//! - Gmail under `/gmail/v1/users/me`: `profile`, `labels` (list, create), `messages` (insert
//!   with `raw` and `labelIds`, list by `labelIds` with paging, get with `format=minimal`) and
//!   `messages/{id}/trash`; for the connector check (PR 2), `drafts/{id}` get with
//!   `format=metadata` and delete, the one delete allowed, of a draft the test put there;
//! - Calendar under `/calendar/v3/calendars/primary/events`: insert, list by
//!   `privateExtendedProperty` with paging, get by id, delete.
//!
//! Each request's bearer token is kept, so a test can say whose grant made it.
//!
//! Every request must carry a bearer token the fake OAuth server issued. Anything that sends
//! (`/send`), deletes mail for good (`DELETE`, `batchDelete`), imports, or is not one of the
//! routes above is answered 403 or 404 and recorded in [`FakeGoogle::forbidden`], so a test
//! that calls [`FakeGoogle::assert_clean`] fails on it. No network, no key.

#![allow(dead_code)]

use std::sync::{Arc, Mutex};

use base64::Engine;
use base64::engine::general_purpose::{URL_SAFE, URL_SAFE_NO_PAD};
use serde_json::{Value, json};
use tokio::io::AsyncWriteExt;
use tokio::net::{TcpListener, TcpStream};

use hyperme_standin::oauth::{FakeOAuth, pairs, read_request, reply};

const GMAIL: &str = "/gmail/v1/users/me";
const CALENDAR: &str = "/calendar/v3/calendars/primary/events";
/// A small page, so every list is read over more than one page.
const PAGE: usize = 2;

#[derive(Clone, Debug)]
pub struct Message {
    pub id: String,
    pub label_ids: Vec<String>,
    /// The RFC 2822 message, decoded from `raw`.
    pub raw: String,
}

#[derive(Clone, Debug)]
pub struct Event {
    pub id: String,
    pub body: Value,
    /// The `sendUpdates` the insert was sent with.
    pub send_updates: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Draft {
    pub id: String,
    pub subject: String,
}

#[derive(Default)]
struct State {
    drafts: Vec<Draft>,
    deleted_drafts: Vec<String>,
    /// Each request's bearer token, in the order of `requests`.
    bearers: Vec<String>,
    /// More OAuth servers whose access tokens are accepted, for a second grant.
    also: Vec<FakeOAuth>,
    /// The address `profile` answers to a token of those servers, when it differs.
    also_email: Option<String>,
    /// Draft and event deletes answer 500.
    deletes_fail: bool,
    email: String,
    labels: Vec<(String, String)>,
    messages: Vec<Message>,
    trashed: Vec<String>,
    events: Vec<Event>,
    deleted_events: Vec<String>,
    /// Every request as "METHOD path?query".
    requests: Vec<String>,
    forbidden: Vec<String>,
    /// List calls ignore their filter and answer everything, as a server that changed might.
    ignore_filters: bool,
    next: u32,
}

#[derive(Clone)]
pub struct FakeGoogle {
    base: String,
    state: Arc<Mutex<State>>,
}

impl FakeGoogle {
    /// Starts the fake; `email` is the signed-in address `profile` answers.
    pub async fn start(oauth: FakeOAuth, email: &str) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let state = Arc::new(Mutex::new(State {
            email: email.to_owned(),
            ..State::default()
        }));
        let shared = state.clone();
        tokio::spawn(async move {
            loop {
                let Ok((stream, _)) = listener.accept().await else {
                    return;
                };
                let (shared, oauth) = (shared.clone(), oauth.clone());
                tokio::spawn(async move { serve(stream, shared, oauth).await });
            }
        });
        FakeGoogle { base, state }
    }

    pub fn gmail_url(&self) -> String {
        format!("{}{GMAIL}", self.base)
    }

    pub fn calendar_url(&self) -> String {
        format!("{}{CALENDAR}", self.base)
    }

    /// Adds a label as if the user had made it; returns its id.
    pub fn add_label(&self, name: &str) -> String {
        let mut s = self.state.lock().unwrap();
        s.next += 1;
        let id = format!("Label_{}", s.next);
        s.labels.push((id.clone(), name.to_owned()));
        id
    }

    /// Puts a message in the mailbox as if it had arrived; returns its id.
    pub fn add_message(&self, label_ids: &[&str], raw: &str) -> String {
        let mut s = self.state.lock().unwrap();
        s.next += 1;
        let id = format!("msg{:04}", s.next);
        s.messages.push(Message {
            id: id.clone(),
            label_ids: label_ids.iter().map(|l| (*l).to_owned()).collect(),
            raw: raw.to_owned(),
        });
        id
    }

    /// Puts an event in the calendar as if the user had made it; returns its id.
    pub fn add_event(&self, body: Value) -> String {
        let mut s = self.state.lock().unwrap();
        s.next += 1;
        let id = format!("ev{:04}", s.next);
        let mut body = body;
        body["id"] = json!(id);
        s.events.push(Event {
            id: id.clone(),
            body,
            send_updates: None,
        });
        id
    }

    /// Puts an event with the id `id` in the calendar, as if `create_event` had made it.
    pub fn add_event_with_id(&self, id: &str, body: Value) {
        let mut body = body;
        body["id"] = json!(id);
        self.state.lock().unwrap().events.push(Event {
            id: id.to_owned(),
            body,
            send_updates: None,
        });
    }

    /// Puts a draft in the mailbox, as if `create_draft` had made it.
    pub fn add_draft(&self, id: &str, subject: &str) {
        self.state.lock().unwrap().drafts.push(Draft {
            id: id.to_owned(),
            subject: subject.to_owned(),
        });
    }

    pub fn drafts(&self) -> Vec<Draft> {
        self.state.lock().unwrap().drafts.clone()
    }

    pub fn deleted_drafts(&self) -> Vec<String> {
        self.state.lock().unwrap().deleted_drafts.clone()
    }

    /// Accepts the access tokens `oauth` issues too: a second grant on the same account.
    pub fn also_accept(&self, oauth: FakeOAuth) {
        self.state.lock().unwrap().also.push(oauth);
    }

    /// Draft and event deletes answer 500 from now on.
    pub fn fail_deletes(&self) {
        self.state.lock().unwrap().deletes_fail = true;
    }

    /// The address `profile` answers to the second grant's tokens from now on.
    pub fn set_also_email(&self, email: &str) {
        self.state.lock().unwrap().also_email = Some(email.to_owned());
    }

    /// Each request with the bearer token it carried.
    pub fn requests_with_bearer(&self) -> Vec<(String, String)> {
        let s = self.state.lock().unwrap();
        s.requests
            .iter()
            .cloned()
            .zip(s.bearers.iter().cloned())
            .collect()
    }

    /// The address `profile` answers from now on, as if another account had signed in.
    pub fn set_email(&self, email: &str) {
        self.state.lock().unwrap().email = email.to_owned();
    }

    pub fn set_ignore_filters(&self, ignore: bool) {
        self.state.lock().unwrap().ignore_filters = ignore;
    }

    pub fn labels(&self) -> Vec<(String, String)> {
        self.state.lock().unwrap().labels.clone()
    }

    pub fn messages(&self) -> Vec<Message> {
        self.state.lock().unwrap().messages.clone()
    }

    pub fn trashed(&self) -> Vec<String> {
        self.state.lock().unwrap().trashed.clone()
    }

    pub fn events(&self) -> Vec<Event> {
        self.state.lock().unwrap().events.clone()
    }

    pub fn deleted_events(&self) -> Vec<String> {
        self.state.lock().unwrap().deleted_events.clone()
    }

    pub fn requests(&self) -> Vec<String> {
        self.state.lock().unwrap().requests.clone()
    }

    /// Requests that change something: every method but GET.
    pub fn writes(&self) -> Vec<String> {
        self.requests()
            .into_iter()
            .filter(|r| !r.starts_with("GET "))
            .collect()
    }

    pub fn forbidden(&self) -> Vec<String> {
        self.state.lock().unwrap().forbidden.clone()
    }

    /// Fails the test if any request sent mail, deleted mail for good, or was unknown.
    pub fn assert_clean(&self) {
        let forbidden = self.forbidden();
        assert!(forbidden.is_empty(), "forbidden requests: {forbidden:?}");
    }
}

fn page<T: Clone>(items: &[T], token: Option<&String>) -> (Vec<T>, Option<String>) {
    let start = token.and_then(|t| t.parse::<usize>().ok()).unwrap_or(0);
    let end = (start + PAGE).min(items.len());
    let next = (end < items.len()).then(|| end.to_string());
    (items[start.min(end)..end].to_vec(), next)
}

fn ok(body: &Value) -> String {
    reply("200 OK", "", &body.to_string())
}

async fn serve(mut stream: TcpStream, state: Arc<Mutex<State>>, oauth: FakeOAuth) {
    let (head, body) = read_request(&mut stream).await;
    let first = head.lines().next().unwrap_or_default().to_owned();
    let mut parts = first.split(' ');
    let method = parts.next().unwrap_or_default().to_owned();
    let target = parts.next().unwrap_or_default().to_owned();
    let (path, query) = target.split_once('?').unwrap_or((&target, ""));
    let q = pairs(query);
    let bearer = head.lines().find_map(|line| {
        let (name, value) = line.split_once(':')?;
        name.eq_ignore_ascii_case("authorization")
            .then(|| value.trim().strip_prefix("Bearer ").map(str::to_owned))
            .flatten()
    });
    let also: Vec<FakeOAuth> = state.lock().unwrap().also.clone();
    let second = bearer
        .as_ref()
        .is_some_and(|t| also.iter().any(|o| o.issued_access_tokens().contains(t)));
    let authorised = second
        || bearer
            .as_ref()
            .is_some_and(|t| oauth.issued_access_tokens().contains(t));

    let response = {
        let mut s = state.lock().unwrap();
        s.requests.push(format!("{method} {target}"));
        s.bearers.push(bearer.clone().unwrap_or_default());
        let gmail = path.strip_prefix(GMAIL);
        let calendar = path.strip_prefix(CALENDAR);
        let segments: Vec<&str> = gmail
            .or(calendar)
            .unwrap_or_default()
            .split('/')
            .filter(|p| !p.is_empty())
            .collect();
        let sends = path.contains("/send") || path.contains("batchDelete");
        let draft_delete = matches!(segments.as_slice(), ["drafts", _]);
        let mail_delete = gmail.is_some() && method == "DELETE" && !draft_delete;
        if sends || path.contains("/import") || mail_delete {
            s.forbidden.push(format!("{method} {path}"));
            reply("403 Forbidden", "", r#"{"error":{"code":403}}"#)
        } else if !authorised {
            reply("401 Unauthorized", "", r#"{"error":{"code":401}}"#)
        } else if gmail.is_some() {
            let email = s.email.clone();
            if second && let Some(other) = s.also_email.clone() {
                s.email = other;
            }
            let answer = gmail_route(&mut s, &method, &segments, &q, &body);
            s.email = email;
            answer
        } else if calendar.is_some() {
            calendar_route(&mut s, &method, &segments, &q, &body)
        } else {
            s.forbidden.push(format!("{method} {path}"));
            reply("404 Not Found", "", "{}")
        }
    };
    let _ = stream.write_all(response.as_bytes()).await;
    let _ = stream.shutdown().await;
}

fn gmail_route(
    s: &mut State,
    method: &str,
    segments: &[&str],
    q: &std::collections::HashMap<String, String>,
    body: &str,
) -> String {
    match (method, segments) {
        ("GET", ["profile"]) => ok(&json!({
            "emailAddress": s.email,
            "messagesTotal": s.messages.len(),
            "threadsTotal": s.messages.len(),
            "historyId": "1",
        })),
        ("GET", ["labels"]) => {
            let labels: Vec<Value> = s
                .labels
                .iter()
                .map(|(id, name)| json!({"id": id, "name": name, "type": "user"}))
                .collect();
            ok(&json!({ "labels": labels }))
        }
        ("POST", ["labels"]) => {
            let asked: Value = serde_json::from_str(body).unwrap_or_default();
            let name = asked["name"].as_str().unwrap_or_default().to_owned();
            if s.labels.iter().any(|(_, n)| *n == name) {
                return reply("409 Conflict", "", r#"{"error":{"code":409}}"#);
            }
            s.next += 1;
            let id = format!("Label_{}", s.next);
            s.labels.push((id.clone(), name.clone()));
            ok(&json!({"id": id, "name": name, "type": "user"}))
        }
        ("POST", ["messages"]) => {
            let asked: Value = serde_json::from_str(body).unwrap_or_default();
            let raw = asked["raw"].as_str().unwrap_or_default();
            let decoded = URL_SAFE
                .decode(raw)
                .or_else(|_| URL_SAFE_NO_PAD.decode(raw))
                .map(|b| String::from_utf8_lossy(&b).to_string());
            let Ok(raw) = decoded else {
                return reply("400 Bad Request", "", r#"{"error":{"code":400}}"#);
            };
            let label_ids: Vec<String> = asked["labelIds"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|v| v.as_str().map(str::to_owned))
                        .collect()
                })
                .unwrap_or_default();
            s.next += 1;
            let id = format!("msg{:04}", s.next);
            s.messages.push(Message {
                id: id.clone(),
                label_ids: label_ids.clone(),
                raw,
            });
            ok(&json!({"id": id, "threadId": id, "labelIds": label_ids}))
        }
        ("GET", ["messages"]) => {
            let wanted = q.get("labelIds");
            let include_trash = q.get("includeSpamTrash").is_some_and(|v| v == "true");
            let matching: Vec<Value> = s
                .messages
                .iter()
                .filter(|m| {
                    s.ignore_filters
                        || (wanted.is_some_and(|l| m.label_ids.contains(l))
                            && (include_trash || !m.label_ids.iter().any(|l| l == "TRASH")))
                })
                .map(|m| json!({"id": m.id, "threadId": m.id}))
                .collect();
            let (items, next) = page(&matching, q.get("pageToken"));
            let mut answer = json!({"messages": items, "resultSizeEstimate": matching.len()});
            if let Some(next) = next {
                answer["nextPageToken"] = json!(next);
            }
            ok(&answer)
        }
        ("GET", ["messages", id]) => match s.messages.iter().find(|m| m.id == *id) {
            Some(m) => ok(&json!({"id": m.id, "threadId": m.id, "labelIds": m.label_ids})),
            None => reply("404 Not Found", "", r#"{"error":{"code":404}}"#),
        },
        ("GET", ["drafts", id]) => match s.drafts.iter().find(|d| d.id == *id) {
            Some(d) => ok(&json!({"id": d.id, "message": {"id": "m-of-draft",
                "payload": {"headers": [{"name": "Subject", "value": d.subject}]}}})),
            None => reply("404 Not Found", "", r#"{"error":{"code":404}}"#),
        },
        ("DELETE", ["drafts", _]) if s.deletes_fail => {
            reply("500 Internal Server Error", "", r#"{"error":{"code":500}}"#)
        }
        ("DELETE", ["drafts", id]) => {
            let id = (*id).to_owned();
            let before = s.drafts.len();
            s.drafts.retain(|d| d.id != id);
            if s.drafts.len() == before {
                return reply("404 Not Found", "", r#"{"error":{"code":404}}"#);
            }
            s.deleted_drafts.push(id);
            reply("204 No Content", "", "")
        }
        ("POST", ["messages", id, "trash"]) => {
            let id = (*id).to_owned();
            match s.messages.iter_mut().find(|m| m.id == id) {
                Some(m) => {
                    m.label_ids.retain(|l| l != "INBOX");
                    m.label_ids.push("TRASH".to_owned());
                    let answer = json!({"id": m.id, "labelIds": m.label_ids});
                    s.trashed.push(id);
                    ok(&answer)
                }
                None => reply("404 Not Found", "", r#"{"error":{"code":404}}"#),
            }
        }
        _ => {
            s.forbidden
                .push(format!("{method} gmail/{}", segments.join("/")));
            reply("404 Not Found", "", "{}")
        }
    }
}

fn calendar_route(
    s: &mut State,
    method: &str,
    segments: &[&str],
    q: &std::collections::HashMap<String, String>,
    body: &str,
) -> String {
    match (method, segments) {
        ("POST", []) => {
            let mut event: Value = serde_json::from_str(body).unwrap_or_default();
            s.next += 1;
            let id = format!("ev{:04}", s.next);
            event["id"] = json!(id);
            s.events.push(Event {
                id: id.clone(),
                body: event.clone(),
                send_updates: q.get("sendUpdates").cloned(),
            });
            ok(&event)
        }
        ("GET", []) => {
            let wanted = q
                .get("privateExtendedProperty")
                .and_then(|p| p.split_once('='));
            let matching: Vec<Value> = s
                .events
                .iter()
                .filter(|e| {
                    s.ignore_filters
                        || wanted.is_some_and(|(k, v)| {
                            e.body["extendedProperties"]["private"][k].as_str() == Some(v)
                        })
                })
                .map(|e| e.body.clone())
                .collect();
            let (items, next) = page(&matching, q.get("pageToken"));
            let mut answer = json!({"kind": "calendar#events", "items": items});
            if let Some(next) = next {
                answer["nextPageToken"] = json!(next);
            }
            ok(&answer)
        }
        ("GET", [id]) => match s.events.iter().find(|e| e.id == *id) {
            Some(e) => ok(&e.body),
            None => reply("404 Not Found", "", r#"{"error":{"code":404}}"#),
        },
        ("DELETE", [_]) if s.deletes_fail => {
            reply("500 Internal Server Error", "", r#"{"error":{"code":500}}"#)
        }
        ("DELETE", [id]) => {
            if q.get("sendUpdates").map(String::as_str) != Some("none") {
                s.forbidden
                    .push(format!("DELETE event without sendUpdates=none: {id}"));
                return reply("403 Forbidden", "", r#"{"error":{"code":403}}"#);
            }
            let id = (*id).to_owned();
            let before = s.events.len();
            s.events.retain(|e| e.id != id);
            if s.events.len() == before {
                return reply("404 Not Found", "", r#"{"error":{"code":404}}"#);
            }
            s.deleted_events.push(id);
            reply("204 No Content", "", "")
        }
        _ => {
            s.forbidden
                .push(format!("{method} calendar/{}", segments.join("/")));
            reply("404 Not Found", "", "{}")
        }
    }
}
