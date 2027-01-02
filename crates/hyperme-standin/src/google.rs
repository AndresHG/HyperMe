//! Google's Gmail and Calendar tools as the stand-in plays them (R-1 to R-3), with invented
//! values. Every answer is drawn by the functions here, from a [`Seed`] or from the fixed values
//! the connector tests use. For the four tools with a committed live shape ([`TOOLS`]),
//! `crates/hyperme-providers/tests/fake_shapes.rs` holds [`answer`] to its file in
//! `tests/fixtures/live-shapes/` (T-3 AC-9, spec 975 AC-2), so no test leans on a key the live
//! server does not send. The tools in [`UNSHAPED`] have no committed shape: they answer in the
//! shape the Google preset's comments quote, or an empty object where it quotes none.

use serde::Deserialize;
use serde_json::{Map, Value, json};
use time::format_description::well_known::Rfc3339;
use time::{OffsetDateTime, UtcOffset};

/// The tools whose answers have a committed live shape, each with its file name.
pub const TOOLS: [&str; 4] = [
    "search_threads",
    "list_events",
    "create_draft",
    "create_event",
];

/// The tools the stand-in serves with no committed live shape (R-2: listed, not silent).
pub const UNSHAPED: [&str; 10] = [
    "get_thread",
    "get_message",
    "list_labels",
    "list_drafts",
    "get_draft",
    "list_filters",
    "get_event",
    "list_calendars",
    "search_events",
    "suggest_time",
];

/// Where the Gmail server answers, as Google's `/mcp/v1`.
pub const GMAIL_PATH: &str = "/gmail/mcp/v1";
/// Where the Calendar server answers, as Google's `/mcp/v1self`.
pub const CALENDAR_PATH: &str = "/calendar/mcp/v1self";

const GMAIL_TOOLS: [&str; 8] = [
    "search_threads",
    "get_thread",
    "get_message",
    "list_labels",
    "list_drafts",
    "get_draft",
    "list_filters",
    "create_draft",
];

const CALENDAR_TOOLS: [&str; 6] = [
    "list_events",
    "get_event",
    "list_calendars",
    "search_events",
    "suggest_time",
    "create_event",
];

/// The tools listed at `path`: the Calendar server's, the Gmail server's, or both elsewhere.
pub(crate) fn tools_at(path: &str) -> Vec<&'static str> {
    if path.starts_with("/calendar") {
        CALENDAR_TOOLS.to_vec()
    } else if path.starts_with("/gmail") {
        GMAIL_TOOLS.to_vec()
    } else {
        GMAIL_TOOLS.iter().chain(&CALENDAR_TOOLS).copied().collect()
    }
}

/// One account's mail and calendar, as the run starts; the run's drafts and events are added to
/// it (R-3).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Seed {
    pub threads: Vec<Thread>,
    pub drafts: Vec<Draft>,
    /// The calendar's own reminders, on each page beside its events; with none the key is left out.
    pub default_reminders: Vec<Reminder>,
    pub events: Vec<Event>,
    /// `list_events` sends no more than this many a page, whatever the call asks (spec 922
    /// AC-14, AC-19): Google may send fewer than `pageSize`, and a small seed then has pages.
    pub events_a_page: Option<usize>,
    /// The agent's search of mail gets no more than this many threads (spec 922 AC-19); 0 is the
    /// empty page that says more follow, which Google's reference allows.
    pub threads_a_page: Option<usize>,
    /// How many mails that search says were held back.
    pub mails_held_back: usize,
    /// A sender is sent as Google's reference has it (spec 922 AC-14a): the address alone, and its
    /// name in `addressDisplayNames`.
    pub names_apart: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Thread {
    pub id: String,
    /// Oldest first.
    pub messages: Vec<Message>,
    /// In the trash: only `in:trash` finds it.
    pub trashed: bool,
}

/// A message; a field left `None` is left out of every answer.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Message {
    pub id: Option<String>,
    pub subject: Option<String>,
    pub sender: Option<String>,
    pub to: Vec<String>,
    pub snippet: Option<String>,
    pub body: Option<String>,
    /// Milliseconds since 1970, which Google sends as a string.
    pub internal_date: Option<i64>,
    pub labels: Vec<String>,
    /// The names of its attachments, which only an opened thread has.
    pub attachments: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Draft {
    pub id: String,
    pub message_id: String,
    pub thread_id: String,
    pub to: Vec<String>,
    pub cc: Vec<String>,
    pub subject: String,
    pub body: String,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Event {
    pub id: String,
    pub summary: String,
    /// RFC 3339 times, or bare dates for an all-day event, the end the day after its last.
    pub start: String,
    pub end: String,
    pub status: String,
    pub html_link: Option<String>,
    /// The organiser's address; the account's own when set.
    pub organizer: Option<String>,
    /// Sent as Google sends them, only when set (no committed live shape has the first two), so
    /// a test sees that what the app must not pass on (spec 922 AC-16) did reach the app.
    pub description: Option<String>,
    pub location: Option<String>,
    pub attendees: Vec<Attendee>,
    /// A rig run places it later on the run's own day (`app/src-tauri/src/rig/google.rs`,
    /// `later_today`), so a seed whose dates are moved to the past still has an event to come
    /// today (spec 1049 AC-7); `start` and `end` then give only its length.
    pub later_today: bool,
    /// `useDefaultReminders`. The committed live shape has no reminders yet (specs/1291-alerts,
    /// AC-29), so an event says something of them only when its seed does.
    pub uses_default_reminders: Option<bool>,
    /// `overrideReminders`: the event's own.
    pub reminders: Vec<Reminder>,
}

/// One reminder, as `list_events` documents it.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Reminder {
    /// `popup` or `email`.
    pub method: String,
    /// Minutes before the start.
    pub minutes: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Attendee {
    pub email: String,
    pub name: Option<String>,
}

impl Seed {
    /// A new message on `thread` from its first sender to its first message's addressees,
    /// dated `at_ms`, in the inbox and unread, as a reply that came while the app runs (spec 1049
    /// AC-8: "a new reply on that thread shows it again"); `false` when the seed has no such
    /// thread or it is in the trash.
    pub fn add_reply(&mut self, thread: &str, at_ms: i64) -> bool {
        let Some(found) = self
            .threads
            .iter_mut()
            .find(|t| t.id == thread && !t.trashed)
        else {
            return false;
        };
        let Some(first) = found.messages.first().cloned() else {
            return false;
        };
        let n = found.messages.len();
        found.messages.push(Message {
            id: Some(format!("{thread}-reply-{n}")),
            subject: first.subject.map(|s| format!("Re: {s}")),
            sender: first.sender,
            to: first.to,
            snippet: Some("One more thing about this.".to_owned()),
            body: Some("One more thing about this.".to_owned()),
            internal_date: Some(at_ms),
            labels: vec!["INBOX".to_owned(), "UNREAD".to_owned()],
            attachments: Vec::new(),
        });
        true
    }

    /// The event `id` moved to these RFC 3339 times, as someone moves it in Google Calendar while
    /// the app runs (specs/1291-alerts, AC-27); `false` when the seed has no such event.
    pub fn move_event(&mut self, id: &str, start: &str, end: &str) -> bool {
        let Some(event) = self.events.iter_mut().find(|e| e.id == id) else {
            return false;
        };
        event.start = start.to_owned();
        event.end = end.to_owned();
        true
    }

    /// Three invented threads (T-1 and T-2 of the 0.3.1 steps waiting in the inbox, one in the
    /// trash), one draft and two events, all on 10 and 11 December 2026.
    pub fn sample() -> Seed {
        let message = |id: &str, subject: &str, sender: &str, body: &str, at: i64| Message {
            id: Some(id.to_owned()),
            subject: Some(subject.to_owned()),
            sender: Some(sender.to_owned()),
            to: vec!["rig@example.org".to_owned()],
            snippet: Some(body.to_owned()),
            body: Some(body.to_owned()),
            internal_date: Some(at),
            labels: vec!["INBOX".to_owned(), "UNREAD".to_owned()],
            attachments: Vec::new(),
        };
        Seed {
            threads: vec![
                Thread {
                    id: "thread-t1".to_owned(),
                    messages: vec![message(
                        "message-t1",
                        "Lunch on Thursday?",
                        "Sam Rivera <sam.rivera@example.com>",
                        "Are you free for lunch on Thursday at one?",
                        1_796_900_000_000,
                    )],
                    trashed: false,
                },
                Thread {
                    id: "thread-t2".to_owned(),
                    messages: vec![message(
                        "message-t2",
                        "Slides for the review",
                        "Alex Moreno <alex.moreno@example.com>",
                        "Could you send the slides before Friday?",
                        1_796_903_600_000,
                    )],
                    trashed: false,
                },
                Thread {
                    id: "thread-trashed".to_owned(),
                    messages: vec![message(
                        "message-trashed",
                        "An old newsletter",
                        "News <news@example.com>",
                        "This week in invented news.",
                        1_796_800_000_000,
                    )],
                    trashed: true,
                },
            ],
            drafts: vec![Draft {
                id: "draft-seed-1".to_owned(),
                message_id: "message-draft-seed-1".to_owned(),
                thread_id: "thread-draft-seed-1".to_owned(),
                to: vec!["sam.rivera@example.com".to_owned()],
                cc: Vec::new(),
                subject: "Notes".to_owned(),
                body: "An invented draft.".to_owned(),
            }],
            default_reminders: Vec::new(),
            events: vec![
                Event {
                    id: "event-standup".to_owned(),
                    summary: "Invented standup".to_owned(),
                    start: "2026-12-11T09:00:00Z".to_owned(),
                    end: "2026-12-11T09:15:00Z".to_owned(),
                    status: "confirmed".to_owned(),
                    html_link: Some("https://calendar.example/event-standup".to_owned()),
                    organizer: Some("rig@example.org".to_owned()),
                    ..Event::default()
                },
                Event {
                    id: "event-review".to_owned(),
                    summary: "Invented review".to_owned(),
                    start: "2026-12-11T15:00:00Z".to_owned(),
                    end: "2026-12-11T16:00:00Z".to_owned(),
                    status: "confirmed".to_owned(),
                    ..Event::default()
                },
            ],
            events_a_page: None,
            threads_a_page: None,
            mails_held_back: 0,
            names_apart: false,
        }
    }
}

/// The stand-in's answer for `tool`, one of [`TOOLS`], from [`Seed::sample`]: what
/// `fake_shapes_match_live` holds to the committed shapes.
pub fn answer(tool: &str) -> Value {
    let mut seed = Seed::sample();
    let args = match tool {
        "search_threads" => json!({"query": "in:inbox", "view": "THREAD_VIEW_MINIMAL"}),
        "create_draft" => json!({"to": ["sam.rivera@example.com"], "subject": "Re: Lunch",
                                 "body": "Thursday works.", "threadId": "thread-t1"}),
        "create_event" => json!({"summary": "Invented event",
                                 "startTime": "2026-12-11T06:00:00Z",
                                 "endTime": "2026-12-11T06:15:00Z"}),
        _ => json!({}),
    };
    call(&mut seed, tool, &args, 1).unwrap_or_else(|e| panic!("no answer for {tool}: {e}"))
}

/// Answers one tool call from `seed`, changing it as Google would (R-3). `made` makes the ids of
/// what the call creates unique for the run. An `Err` is the error result's text.
pub(crate) fn call(
    seed: &mut Seed,
    tool: &str,
    args: &Value,
    made: usize,
) -> Result<Value, String> {
    let text = |key: &str| args[key].as_str().unwrap_or_default().to_owned();
    match tool {
        "search_threads" => Ok(search(seed, args)),
        "get_thread" => {
            let id = text("threadId");
            let thread = seed
                .threads
                .iter()
                .find(|t| t.id == id && not_drafts(t).next().is_some())
                .ok_or_else(|| format!("Thread {id} not found"))?;
            Ok(json!({
                "id": thread.id,
                "messages": not_drafts(thread)
                    .map(|m| full_message(m, seed.names_apart))
                    .collect::<Vec<_>>(),
            }))
        }
        "list_drafts" => Ok(json!({
            "drafts": seed.drafts.iter().map(listed_draft).collect::<Vec<_>>(),
        })),
        "get_draft" => {
            let id = text("draftId");
            seed.drafts
                .iter()
                .find(|d| d.id == id)
                .map(listed_draft)
                .ok_or_else(|| format!("Draft {id} not found"))
        }
        "create_draft" => {
            let thread_id = args["threadId"]
                .as_str()
                .map(str::to_owned)
                .unwrap_or_else(|| format!("thread-standin-{made}"));
            let draft = Draft {
                id: format!("draft-standin-{made}"),
                message_id: format!("message-standin-{made}"),
                thread_id,
                to: addresses(&args["to"]),
                cc: addresses(&args["cc"]),
                subject: text("subject"),
                body: text("body"),
            };
            let answer = created_draft(&draft);
            seed.drafts.push(draft);
            Ok(answer)
        }
        "list_events" => Ok(listed_events(seed, args)),
        "get_event" => {
            let id = text("eventId");
            seed.events
                .iter()
                .find(|e| e.id == id)
                .map(listed_event)
                .ok_or_else(|| format!("Event {id} not found"))
        }
        "create_event" => {
            let event = Event {
                id: format!("event-standin-{made}"),
                summary: text("summary"),
                start: made_at(args, "startTime"),
                end: made_at(args, "endTime"),
                status: "confirmed".to_owned(),
                html_link: Some("https://calendar.example/event".to_owned()),
                organizer: Some("fixtures-test@example.org".to_owned()),
                ..Event::default()
            };
            let answer = created_event(&Event {
                start: in_utc(&event.start),
                end: in_utc(&event.end),
                ..event.clone()
            });
            seed.events.push(event);
            Ok(answer)
        }
        "get_message" | "list_labels" | "list_filters" | "list_calendars" | "search_events"
        | "suggest_time" => Ok(json!({})),
        other => Err(format!("The stand-in has no tool {other}")),
    }
}

/// The messages of `thread` that `search_threads` and `get_thread` give: Google leaves drafts out
/// of both, so a thread with nothing else is in neither (issue 1694).
fn not_drafts(thread: &Thread) -> impl Iterator<Item = &Message> {
    let draft = |m: &Message| m.labels.iter().any(|l| l == "DRAFT");
    thread.messages.iter().filter(move |m| !draft(m))
}

/// `search_threads` over the seed: `in:trash` finds the trashed threads, `in:inbox` the others
/// with a message labelled `INBOX`, anything else every thread not trashed that [`holds`] the
/// query, the seed's one page of them; newest first. The view `THREAD_VIEW_IDS_ONLY` sends only ids
/// (issue #694), any other the minimal view.
fn search(seed: &Seed, args: &Value) -> Value {
    let query = args["query"].as_str().unwrap_or_default();
    let words: Vec<&str> = query.split_whitespace().collect();
    let mut found: Vec<&Thread> = seed
        .threads
        .iter()
        .filter(|t| not_drafts(t).next().is_some())
        .filter(|t| {
            if words.contains(&"in:trash") {
                t.trashed
            } else if words.contains(&"in:inbox") {
                !t.trashed && not_drafts(t).any(|m| m.labels.iter().any(|l| l == "INBOX"))
            } else {
                !t.trashed && (words.is_empty() || holds(t, query))
            }
        })
        .collect();
    let last = |t: &Thread| not_drafts(t).last().and_then(|m| m.internal_date);
    found.sort_by_key(|t| std::cmp::Reverse(last(t)));
    if args["view"] == "THREAD_VIEW_IDS_ONLY" {
        return json!({
            "threads": found.iter().map(|t| json!({"id": t.id})).collect::<Vec<_>>(),
            "resultCountEstimate": found.len(),
        });
    }
    if words.iter().any(|word| word.starts_with("in:")) {
        return threads(&found, seed.names_apart);
    }
    let all = found.len();
    found.truncate(seed.threads_a_page.unwrap_or(all));
    let mut out = threads(&found, seed.names_apart);
    if found.len() < all {
        out["nextPageToken"] = json!("more");
    }
    if seed.mails_held_back > 0 {
        out["omittedContent"] = json!({"omittedReasonCounts":
            [{"reason": "DATA_PROTECTION_POLICY", "omittedCount": seed.mails_held_back}]});
    }
    out
}

/// Whether one message of `thread` has all that `query` asks for, in any case, as Gmail reads the
/// agent's (spec 922, R-16): `from:` its sender, `newer_than:` so many days, and each word, a whole
/// one, or in quotes as it is written. Any other operator narrows nothing.
fn holds(thread: &Thread, query: &str) -> bool {
    let mut terms = vec![String::new()];
    let mut quoted = false;
    for c in query.to_lowercase().chars() {
        quoted ^= c == '"';
        match c.is_whitespace() && !quoted {
            true => terms.push(String::new()),
            false => terms.last_mut().expect("one").push(c),
        }
    }
    let now = OffsetDateTime::now_utc().unix_timestamp();
    let has = |m: &Message, term: &str| {
        let sender = m.sender.as_deref().unwrap_or_default().to_lowercase();
        let fields = [&m.subject, &m.snippet, &m.body].into_iter().flatten();
        let text: String = fields.map(|field| field.to_lowercase() + "\n").collect();
        if let Some(from) = term.strip_prefix("from:") {
            return sender.contains(from.trim_matches('"'));
        }
        if let Some(days) = term.strip_prefix("newer_than:") {
            let days = days.strip_suffix('d').and_then(|days| days.parse().ok());
            let since = days.map(|days: i64| (now - days * 86_400) * 1_000);
            return since.is_none_or(|since| m.internal_date.is_some_and(|at| at >= since));
        }
        let whole = |text: &str| {
            let mut words = text.split(|c: char| !c.is_alphanumeric());
            words.any(|word| word == term)
        };
        if !term.starts_with('"') {
            return term.contains(':') || whole(&text) || whole(&sender);
        }
        let words = term.trim_matches('"');
        text.contains(words) || sender.contains(words)
    };
    let mut messages = not_drafts(thread);
    messages.any(|m| terms.iter().all(|term| has(m, term)))
}

/// Threads in the minimal view, as `search_threads` answers them.
fn threads(found: &[&Thread], names_apart: bool) -> Value {
    let threads: Vec<Value> = found
        .iter()
        .map(|t| {
            let messages = not_drafts(t).map(|m| minimal_message(m, names_apart));
            json!({ "id": t.id, "messages": messages.collect::<Vec<_>>() })
        })
        .collect();
    json!({ "threads": threads, "resultCountEstimate": found.len() })
}

fn minimal_message(m: &Message, names_apart: bool) -> Value {
    let mut out = Map::new();
    put(&mut out, "subject", &m.subject);
    put(&mut out, "sender", &m.sender);
    let sender = m.sender.as_deref().filter(|_| names_apart);
    if let Some((name, address)) = sender.and_then(|s| s.strip_suffix('>')?.split_once(" <")) {
        let name = json!({"emailAddress": address, "displayName": name});
        out.insert("sender".to_owned(), json!(address));
        out.insert("addressDisplayNames".to_owned(), json!([name]));
    }
    put(&mut out, "snippet", &m.snippet);
    if let Some(at) = m.internal_date {
        out.insert("internalDate".to_owned(), json!(at.to_string()));
    }
    if !m.labels.is_empty() {
        out.insert("labelIds".to_owned(), json!(m.labels));
    }
    Value::Object(out)
}

/// A message as `get_thread` answers it, in the fields the preset's thread read names.
fn full_message(m: &Message, names_apart: bool) -> Value {
    let mut out = match minimal_message(m, names_apart) {
        Value::Object(map) => map,
        _ => Map::new(),
    };
    put(&mut out, "id", &m.id);
    put(&mut out, "plaintextBody", &m.body);
    if !m.to.is_empty() {
        out.insert("toRecipients".to_owned(), json!(m.to));
    }
    if !m.attachments.is_empty() {
        let names = m.attachments.iter();
        let attachments = names.map(|name| json!({"id": "attachment", "filename": name}));
        out.insert("attachments".to_owned(), attachments.collect());
    }
    Value::Object(out)
}

fn put(out: &mut Map<String, Value>, key: &str, value: &Option<String>) {
    if let Some(value) = value {
        out.insert(key.to_owned(), json!(value));
    }
}

/// `to` or `cc` as Google's tools take them: a list, or one string of addresses.
fn addresses(value: &Value) -> Vec<String> {
    match value {
        Value::Array(items) => items
            .iter()
            .filter_map(|v| v.as_str().map(str::to_owned))
            .collect(),
        Value::String(text) => text
            .split(',')
            .map(|a| a.trim().to_owned())
            .filter(|a| !a.is_empty())
            .collect(),
        _ => Vec::new(),
    }
}

fn listed_draft(d: &Draft) -> Value {
    json!({
        "id": d.id,
        "messageId": d.message_id,
        "threadId": d.thread_id,
        "subject": d.subject,
        "toRecipients": d.to,
    })
}

/// What `create_draft` answers for `d`.
fn created_draft(d: &Draft) -> Value {
    json!({
        "id": d.id,
        "messageId": d.message_id,
        "threadId": d.thread_id,
        "viewUrl": "https://mail.example/drafts/fake"
    })
}

fn listed_event(e: &Event) -> Value {
    let mut out = Map::new();
    out.insert("id".to_owned(), json!(e.id));
    out.insert("summary".to_owned(), json!(e.summary));
    // Google's own shape: `date` for an all-day event, `dateTime` for a timed one.
    let at = |text: &str| {
        let field = if text.contains('T') {
            "dateTime"
        } else {
            "date"
        };
        json!({ field: text })
    };
    out.insert("start".to_owned(), at(&e.start));
    out.insert("end".to_owned(), at(&e.end));
    put(&mut out, "htmlLink", &e.html_link);
    out.insert("status".to_owned(), json!(e.status));
    if let Some(email) = &e.organizer {
        out.insert(
            "organizer".to_owned(),
            json!({"email": email, "self": true}),
        );
    }
    if let Some(uses) = e.uses_default_reminders {
        out.insert("useDefaultReminders".to_owned(), json!(uses));
    }
    if !e.reminders.is_empty() {
        out.insert("overrideReminders".to_owned(), reminders(&e.reminders));
    }
    put(&mut out, "description", &e.description);
    put(&mut out, "location", &e.location);
    if !e.attendees.is_empty() {
        let attendees = e.attendees.iter().map(|a| {
            let mut one = Map::new();
            one.insert("email".to_owned(), json!(a.email));
            put(&mut one, "displayName", &a.name);
            Value::Object(one)
        });
        out.insert("attendees".to_owned(), attendees.collect());
    }
    Value::Object(out)
}

fn reminders(all: &[Reminder]) -> Value {
    all.iter()
        .map(|r| json!({"method": r.method, "minutes": r.minutes}))
        .collect()
}

/// `list_events` over the seed, by the arguments the app sends: the events that overlap
/// `startTime` to `endTime`; of those, the ones that hold every word of `fullText`, in any case,
/// in what Google searches (title, description, place, guests); in `orderBy`'s order, or the
/// seed's; one page of them, with the next page's token while more follow. An argument left out
/// narrows nothing.
fn listed_events(seed: &Seed, args: &Value) -> Value {
    let at = |text: &str| OffsetDateTime::parse(text, &Rfc3339).ok();
    let bound = |key: &str| args[key].as_str().and_then(at);
    let (from, to) = (bound("startTime"), bound("endTime"));
    let words: Vec<String> = args["fullText"]
        .as_str()
        .unwrap_or_default()
        .split_whitespace()
        .map(str::to_lowercase)
        .collect();
    let mut found: Vec<&Event> = seed
        .events
        .iter()
        .filter(|e| from.is_none_or(|from| at(&e.end).is_none_or(|end| end > from)))
        .filter(|e| to.is_none_or(|to| at(&e.start).is_none_or(|start| start < to)))
        .filter(|e| {
            let text = searched(e);
            words.iter().all(|w| text.contains(w))
        })
        .collect();
    match args["orderBy"].as_str() {
        Some("startTime") => found.sort_by_key(|e| at(&e.start)),
        Some("startTimeDesc") => found.sort_by_key(|e| std::cmp::Reverse(at(&e.start))),
        _ => {}
    }
    let number = |value: &Value| value.as_u64().and_then(|n| usize::try_from(n).ok());
    let asked = number(&args["pageSize"]).unwrap_or(found.len());
    let size = asked.min(seed.events_a_page.unwrap_or(asked)).max(1);
    let first = args["pageToken"]
        .as_str()
        .and_then(|token| token.parse().ok())
        .unwrap_or(0)
        .min(found.len());
    let end = (first + size).min(found.len());
    let mut out = events(found[first..end].iter().copied(), &seed.default_reminders);
    if end < found.len() {
        out["nextPageToken"] = json!(end.to_string());
    }
    out
}

/// The text of `e` that `fullText` is looked for in, in lower case.
fn searched(e: &Event) -> String {
    let mut text = vec![e.summary.as_str()];
    text.extend(e.description.as_deref());
    text.extend(e.location.as_deref());
    for guest in &e.attendees {
        text.push(&guest.email);
        text.extend(guest.name.as_deref());
    }
    text.join("\n").to_lowercase()
}

/// `list_events`' answer for these events of a calendar with these reminders of its own.
fn events<'a>(events: impl IntoIterator<Item = &'a Event>, defaults: &[Reminder]) -> Value {
    let mut out = Map::new();
    if !defaults.is_empty() {
        out.insert("defaultReminders".to_owned(), reminders(defaults));
    }
    let listed = events.into_iter().map(listed_event).collect();
    out.insert("events".to_owned(), listed);
    Value::Object(out)
}

/// The time `key` of a `create_event` call, with its offset, as Google lists the event later
/// (docs/results/2026-12-04-calendar-create-event.md, line 77; a call with a `timeZone` was not tried
/// there). One sent with no offset is read in the call's `timeZone`, else in the account's, which is UTC
/// here. Only zones of a fixed offset are known, as the end-to-end tests run in (`Etc/GMT-11`); an all-day
/// event, or a time of another zone, is kept as sent.
fn made_at(args: &Value, key: &str) -> String {
    let sent = args[key].as_str().unwrap_or_default();
    let local = || {
        if args["allDay"] == true || OffsetDateTime::parse(sent, &Rfc3339).is_ok() {
            return None;
        }
        let hours: i8 = match args["timeZone"].as_str().unwrap_or("UTC") {
            "UTC" | "GMT" | "Etc/UTC" | "Etc/GMT" => 0,
            // These names count hours west of Greenwich: `Etc/GMT-11` is 11 hours ahead.
            zone => -zone.strip_prefix("Etc/GMT")?.parse::<i8>().ok()?,
        };
        let ahead = UtcOffset::from_hms(hours, 0, 0).ok()?;
        let time = OffsetDateTime::parse(&format!("{sent}Z"), &Rfc3339).ok()?;
        time.replace_offset(ahead).format(&Rfc3339).ok()
    };
    local().unwrap_or_else(|| sent.to_owned())
}

/// `time` in UTC with `Z`, the form of `create_event`'s answer (the same record, line 77); as it is when
/// it has no offset.
fn in_utc(time: &str) -> String {
    OffsetDateTime::parse(time, &Rfc3339)
        .ok()
        .and_then(|t| t.to_offset(UtcOffset::UTC).format(&Rfc3339).ok())
        .unwrap_or_else(|| time.to_owned())
}

/// What `create_event` answers for `e`.
fn created_event(e: &Event) -> Value {
    let organizer = e
        .organizer
        .as_deref()
        .unwrap_or("fixtures-test@example.org");
    json!({
        "created": "2026-12-10T20:00:00Z",
        "creator": {"email": organizer, "self": true},
        "end": {"dateTime": e.end, "timeZone": "UTC"},
        "eventType": "default",
        "htmlLink": e.html_link.as_deref().unwrap_or("https://calendar.example/event"),
        "id": e.id,
        "organizer": {"email": organizer, "self": true},
        "start": {"dateTime": e.start, "timeZone": "UTC"},
        "status": e.status,
        "summary": e.summary,
        "updated": "2026-12-10T20:00:00Z"
    })
}

// The fixed answers the connector tests script, drawn by the same functions as the seed's.

/// One inbox thread from an invented sender. The draft `create_draft` makes is not in it: a search
/// lists no draft.
pub fn search_threads() -> Value {
    let inbox = Thread {
        id: "thread-fake-1".to_owned(),
        messages: vec![Message {
            subject: Some("Invented subject".to_owned()),
            sender: Some("Sam Rivera <sam.rivera@example.com>".to_owned()),
            snippet: Some("Invented snippet".to_owned()),
            internal_date: Some(1_796_900_000_000),
            labels: vec!["INBOX".to_owned(), "UNREAD".to_owned()],
            ..Message::default()
        }],
        trashed: false,
    };
    threads(&[&inbox], false)
}

/// One invented event, plus an event for each `(id, summary)` in `more`.
pub fn list_events(more: &[(&str, &str)]) -> Value {
    let mut all = vec![Event {
        id: "event-fake-0".to_owned(),
        summary: "Invented standup".to_owned(),
        start: "2026-12-11T09:00:00Z".to_owned(),
        end: "2026-12-11T09:15:00Z".to_owned(),
        status: "confirmed".to_owned(),
        html_link: Some("https://calendar.example/event-fake-0".to_owned()),
        organizer: Some("fixtures-test@example.org".to_owned()),
        ..Event::default()
    }];
    for (id, summary) in more {
        all.push(Event {
            id: (*id).to_owned(),
            summary: (*summary).to_owned(),
            start: "2026-12-11T06:00:00Z".to_owned(),
            end: "2026-12-11T06:15:00Z".to_owned(),
            status: "confirmed".to_owned(),
            ..Event::default()
        });
    }
    events(&all, &[])
}

/// A draft `create_draft` made, with the id `id`.
pub fn create_draft(id: &str) -> Value {
    created_draft(&Draft {
        id: id.to_owned(),
        message_id: "message-fake-1".to_owned(),
        thread_id: "thread-fake-2".to_owned(),
        ..Draft::default()
    })
}

/// An event `create_event` made, with the id `id`.
pub fn create_event(id: &str, summary: &str) -> Value {
    created_event(&Event {
        id: id.to_owned(),
        summary: summary.to_owned(),
        start: "2026-12-11T06:00:00Z".to_owned(),
        end: "2026-12-11T06:15:00Z".to_owned(),
        status: "confirmed".to_owned(),
        ..Event::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Spec 232 AC-16: an event made with a local time is answered in UTC, and listed with its offset.
    #[test]
    fn an_event_made_is_answered_in_utc() {
        for (zone, answered, listed) in [
            (
                json!("Etc/GMT-11"),
                "2026-12-11T01:00:00Z",
                "2026-12-11T12:00:00+11:00",
            ),
            (
                json!("Etc/GMT+9"),
                "2026-12-11T21:00:00Z",
                "2026-12-11T12:00:00-09:00",
            ),
            (Value::Null, "2026-12-11T12:00:00Z", "2026-12-11T12:00:00Z"),
        ] {
            let mut seed = Seed::default();
            let args = json!({"summary": "Pier walk", "startTime": "2026-12-11T12:00:00",
                              "endTime": "2026-12-11T12:00:00", "timeZone": zone});
            let made = call(&mut seed, "create_event", &args, 1).unwrap();
            let list = call(&mut seed, "list_events", &json!({}), 2).unwrap();
            for at in ["start", "end"] {
                assert_eq!(made[at]["dateTime"], json!(answered), "{zone}");
                assert_eq!(list["events"][0][at]["dateTime"], json!(listed), "{zone}");
            }
        }
    }

    /// Spec 1291 AC-27: reminders are where Google documents them, the calendar's beside the
    /// events and an event's own on it, and an event moved is listed at its new time.
    #[test]
    fn reminders_are_listed_as_documented() {
        let reminder = |method: &str, minutes| Reminder {
            method: method.to_owned(),
            minutes,
        };
        let mut seed = Seed {
            default_reminders: vec![reminder("email", 30)],
            events: vec![Event {
                id: "own".to_owned(),
                uses_default_reminders: Some(false),
                reminders: vec![reminder("popup", 5)],
                ..Event::default()
            }],
            ..Seed::default()
        };
        assert!(!seed.move_event("none", "", ""));
        assert!(seed.move_event("own", "2026-12-11T09:00:00Z", "2026-12-11T09:30:00Z"));
        let listed = call(&mut seed, "list_events", &json!({}), 1).unwrap();
        assert_eq!(
            listed["defaultReminders"],
            json!([{"method": "email", "minutes": 30}])
        );
        let event = &listed["events"][0];
        assert_eq!(event["useDefaultReminders"], json!(false));
        assert_eq!(
            event["overrideReminders"],
            json!([{"method": "popup", "minutes": 5}])
        );
        assert_eq!(event["start"]["dateTime"], json!("2026-12-11T09:00:00Z"));
    }

    /// Issue 1694 AC-1: as Google, no search and no thread read gives a draft; the draft list does.
    #[test]
    fn drafts_are_in_no_search_and_no_thread() {
        let message = |id: &str, body: &str, label: &str| Message {
            id: Some(id.to_owned()),
            body: Some(body.to_owned()),
            labels: vec![label.to_owned()],
            ..Message::default()
        };
        let thread = |id: &str, messages| Thread {
            id: id.to_owned(),
            messages,
            trashed: false,
        };
        let mut seed = Seed {
            threads: vec![
                thread(
                    "mixed",
                    vec![
                        message("sent", "The boat is ready.", "INBOX"),
                        message("reply", "Wonderful news.", "DRAFT"),
                    ],
                ),
                thread(
                    "only",
                    vec![message("alone", "A farewell speech.", "DRAFT")],
                ),
            ],
            drafts: Seed::sample().drafts,
            ..Seed::default()
        };
        let mut ask = |tool: &str, args: Value| call(&mut seed, tool, &args, 1);
        for query in ["farewell", "wonderful"] {
            let found = ask("search_threads", json!({ "query": query })).unwrap();
            assert_eq!(found["threads"], json!([]), "{query}");
        }
        let found = ask("search_threads", json!({"query": ""})).unwrap();
        assert_eq!(found["threads"].as_array().unwrap().len(), 1);
        assert_eq!(found["threads"][0]["id"], "mixed");
        let messages = found["threads"][0]["messages"].as_array().unwrap();
        assert_eq!(messages.len(), 1);
        assert_eq!(messages[0]["labelIds"], json!(["INBOX"]));
        let ids = json!({"query": "", "view": "THREAD_VIEW_IDS_ONLY"});
        let found = ask("search_threads", ids).unwrap();
        assert_eq!(found["threads"], json!([{"id": "mixed"}]));
        let read = ask("get_thread", json!({"threadId": "mixed"})).unwrap();
        assert_eq!(read["messages"].as_array().unwrap().len(), 1);
        assert_eq!(read["messages"][0]["id"], "sent");
        assert!(ask("get_thread", json!({"threadId": "only"})).is_err());
        let drafts = ask("list_drafts", json!({})).unwrap();
        assert_eq!(drafts["drafts"][0]["id"], "draft-seed-1");
    }
}
