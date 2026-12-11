//! The fake's answers for Google's MCP tools that HyperMe reads, with invented values, in the
//! shapes committed in `tests/fixtures/live-shapes/` (T-3 AC-9). `tests/fake_shapes.rs` holds
//! each one to its file, so a test that uses these answers cannot rely on a key the live
//! server does not send.

use serde_json::{Value, json};

/// The tools whose answers are here, each with its committed shape's file name.
pub const TOOLS: [&str; 4] = [
    "search_threads",
    "list_events",
    "create_draft",
    "create_event",
];

/// The answer for `tool`, one of [`TOOLS`].
pub fn answer(tool: &str) -> Value {
    match tool {
        "search_threads" => search_threads(),
        "list_events" => list_events(&[]),
        "create_draft" => create_draft("draft-fake-1"),
        "create_event" => create_event("event-fake-1", "Invented event"),
        other => panic!("no fake answer for {other}"),
    }
}

/// One inbox thread from an invented sender, and the thread of the draft `create_draft` makes.
pub fn search_threads() -> Value {
    json!({
        "threads": [{
            "id": "thread-fake-2",
            "messages": [{"subject": "hyperme-test: connector check", "labelIds": ["DRAFT"]}]
        }, {
            "id": "thread-fake-1",
            "messages": [{
                "subject": "Invented subject",
                "sender": "Sam Rivera <sam.rivera@example.com>",
                "snippet": "Invented snippet",
                "internalDate": "1796900000000",
                "labelIds": ["INBOX", "UNREAD"]
            }]
        }],
        "resultCountEstimate": 2
    })
}

/// One invented event, plus an event for each `(id, summary)` in `more`.
pub fn list_events(more: &[(&str, &str)]) -> Value {
    let mut events = vec![json!({
        "id": "event-fake-0",
        "summary": "Invented standup",
        "start": {"dateTime": "2026-12-11T09:00:00Z"},
        "end": {"dateTime": "2026-12-11T09:15:00Z"},
        "htmlLink": "https://calendar.example/event-fake-0",
        "status": "confirmed",
        "organizer": {"email": "fixtures-test@example.org", "self": true}
    })];
    for (id, summary) in more {
        events.push(json!({
            "id": id,
            "summary": summary,
            "start": {"dateTime": "2026-12-11T06:00:00Z"},
            "end": {"dateTime": "2026-12-11T06:15:00Z"},
            "status": "confirmed"
        }));
    }
    json!({ "events": events })
}

/// A draft `create_draft` made, with the id `id`.
pub fn create_draft(id: &str) -> Value {
    json!({
        "id": id,
        "messageId": "message-fake-1",
        "threadId": "thread-fake-2",
        "viewUrl": "https://mail.example/drafts/fake"
    })
}

/// An event `create_event` made, with the id `id`.
pub fn create_event(id: &str, summary: &str) -> Value {
    json!({
        "created": "2026-12-10T20:00:00Z",
        "creator": {"email": "fixtures-test@example.org", "self": true},
        "end": {"dateTime": "2026-12-11T06:15:00Z", "timeZone": "UTC"},
        "eventType": "default",
        "htmlLink": "https://calendar.example/event",
        "id": id,
        "organizer": {"email": "fixtures-test@example.org", "self": true},
        "start": {"dateTime": "2026-12-11T06:00:00Z", "timeZone": "UTC"},
        "status": "confirmed",
        "summary": summary,
        "updated": "2026-12-10T20:00:00Z"
    })
}
