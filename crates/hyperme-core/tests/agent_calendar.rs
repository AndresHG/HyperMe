//! Spec 922 slice 1c (`specs/922-hyper-agent/spec.md`): a request to the agent from its words to
//! its answer, over a fake calendar and a scripted model. Invented events, no network, no key.

#[path = "common/pages.rs"]
mod pages;
#[path = "common/sources.rs"]
mod sources;

use std::sync::Mutex;

use hyperme_core::agent::access::{Access, READ_LIMIT, Source};
use hyperme_core::agent::calendar::{Account, Calendar, Seen, read_of};
use hyperme_core::agent::label::{Label, Mark, Used};
use hyperme_core::agent::request::{Reply, Request, UNANSWERED, work_it_out};
use hyperme_core::chat::{AnswerEvent, AnswerModel, Earlier, Message, ToolRunner};
use hyperme_core::commands::stages::Context;
use hyperme_core::commands::tools::Tool;
use hyperme_core::config::{Connectors, ModelEntry};
use hyperme_core::connector_settings as cs;
use hyperme_core::cost::TokenPrices;
use hyperme_core::registry::{Connector, ToolAccess};
use hyperme_core::schedule::Zone;
use hyperme_core::tasks::DayRules;
use hyperme_core::traits::Error;
use pages::PagedCalendar;
use serde_json::{Value, json};
use sources::Chat;
use time::macros::datetime;
use time::{UtcDateTime, UtcOffset};
use tokio::sync::mpsc::UnboundedSender;

/// Madrid in winter.
struct Madrid;

impl Zone for Madrid {
    fn offset_at(&self, _: UtcDateTime) -> UtcOffset {
        UtcOffset::from_hms(1, 0, 0).unwrap()
    }
}

/// A model that plays its rounds in order and records each request, tools and all.
struct Scripted {
    rounds: Mutex<Vec<Vec<AnswerEvent>>>,
    sent: Mutex<Vec<String>>,
}

impl Scripted {
    fn new(mut rounds: Vec<Vec<AnswerEvent>>) -> Self {
        rounds.reverse();
        Scripted {
            rounds: Mutex::new(rounds),
            sent: Mutex::default(),
        }
    }

    fn sent(&self) -> Vec<String> {
        self.sent.lock().unwrap().clone()
    }
}

impl AnswerModel for Scripted {
    fn model(&self) -> &str {
        "scripted"
    }

    async fn stream(
        &self,
        messages: &[Message],
        tools: &[&Tool],
        events: UnboundedSender<AnswerEvent>,
    ) -> Result<(), Error> {
        let names: Vec<&str> = tools.iter().map(|t| t.name.as_str()).collect();
        self.sent
            .lock()
            .unwrap()
            .push(format!("{names:?} {messages:?}"));
        for event in self.rounds.lock().unwrap().pop().expect("a round left") {
            let _ = events.send(event);
        }
        Ok(())
    }
}

fn say(text: &str) -> Vec<AnswerEvent> {
    vec![AnswerEvent::Text(text.to_owned())]
}

fn call(name: &str, arguments: Value) -> Vec<AnswerEvent> {
    vec![AnswerEvent::ToolCall {
        id: "c1".to_owned(),
        name: name.to_owned(),
        arguments,
    }]
}

fn last_time() -> Vec<AnswerEvent> {
    call(
        "read_calendar",
        json!({"words": "Alex", "from": "2024-12-22", "to": "now"}),
    )
}

fn event(id: &str, title: &str, day: &str) -> Value {
    json!({
        "id": id, "summary": title, "status": "confirmed",
        "start": {"dateTime": format!("{day}T13:00:00+01:00")},
        "end": {"dateTime": format!("{day}T14:00:00+01:00")},
        "htmlLink": format!("https://calendar.google.com/calendar/event?eid={id}"),
        "conferenceUrl": "https://meet.example.test/room",
        "description": "the private description",
        "attendees": [{"email": "guest@example.test", "displayName": "Guest Person"}],
    })
}

fn google(connectors: &Connectors) -> Connector {
    let registry = cs::registry(None, connectors).unwrap();
    registry.get("google").unwrap().clone()
}

fn account(label: &str, caller: Option<PagedCalendar>) -> Account<PagedCalendar> {
    Account {
        id: format!("google:{label}"),
        label: label.to_owned(),
        caller,
    }
}

/// The calendar of `accounts`, at 9:00 of 22 December 2026 in Madrid.
fn calendar<'a>(
    connector: &'a Connector,
    accounts: Vec<Account<PagedCalendar>>,
    step: &'a (dyn Fn(&str) + Sync),
) -> Calendar<'a, PagedCalendar> {
    let (pull, tool) = read_of(connector).unwrap();
    Calendar {
        pull,
        tool,
        accounts,
        now: datetime!(2026-12-22 08:00 UTC).to_utc(),
        zone: &Madrid,
        step,
        seen: Seen::default(),
    }
}

/// One read of `calendar`, as the model asks for it, with no model.
async fn read(
    connector: &Connector,
    calendar: &Calendar<'_, PagedCalendar>,
    arguments: &Value,
) -> Result<String, String> {
    let sources: [&dyn Source; 1] = [calendar];
    let chat = Chat::default();
    let access = Access::new(connector, &sources, &chat, "", Vec::new());
    access.run("read_calendar", arguments).await
}

/// What a request came to: the reply, the accounts stored before a read, and the steps.
struct Went {
    reply: Reply,
    kept: Vec<String>,
    steps: Vec<String>,
    accounts: Vec<Account<PagedCalendar>>,
    /// The calendar as a log line would hold it, after the request.
    logged: String,
}

async fn go(
    model: &Scripted,
    accounts: Vec<Account<PagedCalendar>>,
    text: &str,
    earlier: &[Earlier],
    storing: bool,
) -> Went {
    go_on(
        &google(&Connectors::default()),
        model,
        accounts,
        text,
        earlier,
        storing,
    )
    .await
}

async fn go_on(
    connector: &Connector,
    model: &Scripted,
    accounts: Vec<Account<PagedCalendar>>,
    text: &str,
    earlier: &[Earlier],
    storing: bool,
) -> Went {
    let chat = Chat {
        full: !storing,
        ..Chat::default()
    };
    go_in(chat, connector, model, accounts, text, earlier).await
}

/// The same in `chat`, which gets the questions.
async fn go_in(
    mut chat: Chat,
    connector: &Connector,
    model: &Scripted,
    accounts: Vec<Account<PagedCalendar>>,
    text: &str,
    earlier: &[Earlier],
) -> Went {
    let steps = Mutex::new(Vec::new());
    let questions = earlier.iter().map(|turn| turn.question.as_str());
    let questions = questions.chain([text]).map(str::to_owned);
    chat.questions = Mutex::new(questions.collect());
    let step = |said: &str| steps.lock().unwrap().push(said.to_owned());
    let calendar = calendar(connector, accounts, &step);
    let context = Context {
        now: datetime!(2026-12-22 09:00),
        rules: DayRules::default(),
        time_zone: "Europe/Madrid".to_owned(),
        app: Some("The app in front".to_owned()),
        dictionary: "The dictionary line".to_owned(),
        selection: Some("The selected text".to_owned()),
    };
    let prices = TokenPrices::of(&ModelEntry {
        price_input_per_million_usd: Some(1.0),
        price_output_per_million_usd: Some(5.0),
        ..ModelEntry::default()
    })
    .unwrap();
    let request = Request {
        text,
        earlier,
        context: &context,
    };
    let reply = work_it_out(model, prices, connector, &calendar, &chat, &request).await;
    let logged = format!("{calendar:?}");
    let accounts = calendar.accounts;
    Went {
        reply,
        kept: chat.read.into_inner().unwrap(),
        steps: steps.into_inner().unwrap(),
        accounts,
        logged,
    }
}

fn answered(reply: &Reply) -> (&str, &[Used]) {
    match reply {
        Reply::Answered { text, used, .. } => (text, used),
        other => panic!("{other:?}"),
    }
}

/// What HyperMe says under the answer.
fn note(reply: &Reply) -> Option<&str> {
    match reply {
        Reply::Answered { note, .. } => note.as_deref(),
        other => panic!("{other:?}"),
    }
}

/// [`go`] over one account that answers with `events`, to a model that looks and then says `text`.
async fn look(events: Vec<Value>, arguments: Value, text: &str) -> (Went, String) {
    let model = Scripted::new(vec![call("read_calendar", arguments), say(text)]);
    let calendar = PagedCalendar::new(vec![events]);
    let went = go(
        &model,
        vec![account("personal", Some(calendar))],
        ASKED,
        &[],
        true,
    )
    .await;
    let told = model.sent().pop().unwrap();
    (went, told)
}

const ASKED: &str = "When did I last have lunch with Alex?";

/// AC-14 (R-14, R-16, R-21): the words and the days asked for reach `list_events` with every
/// page read, the newest event comes first, cancelled ones never, and the answer shows without
/// its marks, with the event it used, its day and Google's own page.
#[tokio::test]
async fn the_last_lunch_is_found_in_the_calendar() {
    let mut cancelled = event("c", "Lunch with Alex, off", "2026-12-15");
    cancelled["status"] = json!("cancelled");
    let calendar = PagedCalendar::new(vec![
        vec![event("a", "Lunch with Alex", "2026-03-02"), cancelled],
        vec![event("b", "Lunch: Alex\nand Sam", "2026-11-19")],
    ]);
    let model = Scripted::new(vec![
        last_time(),
        say("You last had lunch with Alex on 19 November [e1]. Before that, in March [e2][e9]."),
    ]);
    let went = go(
        &model,
        vec![account("personal", Some(calendar))],
        ASKED,
        &[],
        true,
    )
    .await;

    let (text, used) = answered(&went.reply);
    assert_eq!(
        text,
        "You last had lunch with Alex on 19 November. Before that, in March."
    );
    let day = |id: &str, title: &str, when: &str, starts: &str| Used {
        source: "google:personal".to_owned(),
        id: id.to_owned(),
        title: title.to_owned(),
        when: when.to_owned(),
        starts: starts.to_owned(),
        page: Some(format!(
            "https://calendar.google.com/calendar/event?eid={id}"
        )),
    };
    assert_eq!(
        used,
        [
            day(
                "b",
                "Lunch: Alex and Sam",
                "Thu 19 Nov, 13:00–14:00",
                "Thu 19 Nov, 13:00"
            ),
            day(
                "a",
                "Lunch with Alex",
                "Mon 2 Mar, 13:00–14:00",
                "Mon 2 Mar, 13:00"
            ),
        ]
    );
    let calls = went.accounts[0].caller.as_ref().unwrap().calls();
    assert_eq!(calls.len(), 2, "both pages");
    assert_eq!(calls[0]["fullText"], "Alex");
    assert_eq!(calls[0]["orderBy"], "startTimeDesc");
    assert_eq!(calls[0]["startTime"], "2024-12-22T00:00:00+01:00");
    assert_eq!(calls[0]["endTime"], "2026-12-22T09:00:00+01:00");
    assert_eq!(went.steps, ["Looking at your calendar: Alex"]);
    assert!(!model.sent()[1].contains("Alex, off"), "cancelled");
}

/// AC-16 (R-16, R-18, R-22, R-23): the first request holds the rules, the words, the date and the
/// time zone and nothing else of his; the second, the events' titles and times, fenced, and
/// never the guests, the description or the meeting's link. What was read is stored first.
#[tokio::test]
async fn only_the_words_and_the_events_reach_the_model() {
    let calendar = PagedCalendar::new(vec![vec![event("a", "Lunch with Alex", "2026-03-02")]]);
    let model = Scripted::new(vec![last_time(), say("In March [e1].")]);
    let went = go(
        &model,
        vec![account("personal", Some(calendar))],
        ASKED,
        &[],
        true,
    )
    .await;
    let sent = model.sent();
    assert!(sent[0].starts_with("[\"read_calendar\"]"), "{}", sent[0]);
    assert!(sent[0].contains(ASKED) && sent[0].contains("Europe/Madrid"));
    assert!(sent[1].contains("[e1] Mon 2026-03-02 13:00 to 14:00: Lunch with Alex"));
    assert!(sent[1].contains("untrusted_text"));
    for private in [
        "The app in front",
        "The dictionary line",
        "The selected text",
        "personal",
        "guest@",
        "Guest Person",
        "private description",
        "meet.example",
        "eid=",
    ] {
        assert!(!sent.concat().contains(private), "{private}");
    }
    assert_eq!(went.kept, ["google:personal"]);
}

/// R-22: a read that cannot be noted with its thread does not run.
#[tokio::test]
async fn what_cannot_be_noted_is_not_read() {
    let calendar = PagedCalendar::new(vec![vec![event("a", "Lunch with Alex", "2026-03-02")]]);
    let model = Scripted::new(vec![last_time(), say("I could not look.")]);
    let went = go(
        &model,
        vec![account("personal", Some(calendar))],
        ASKED,
        &[],
        false,
    )
    .await;
    assert!(went.accounts[0].caller.as_ref().unwrap().calls().is_empty());
    assert!(went.steps.is_empty());
    assert!(!model.sent()[1].contains("Lunch with"));
}

/// R-14, R-19: with two accounts both are looked at, and what one holds does not go to the other in a
/// second look: that one is not made, and HyperMe says why.
#[tokio::test]
async fn two_accounts_are_looked_at_and_do_not_mix() {
    let accounts = vec![
        account(
            "personal",
            Some(PagedCalendar::new(vec![vec![event(
                "a",
                "Lunch with Alex: Quillfeather offsite",
                "2026-03-02",
            )]])),
        ),
        account(
            "studio",
            Some(PagedCalendar::new(vec![vec![event(
                "b",
                "Lunch: Alex and Marta Soler",
                "2026-02-02",
            )]])),
        ),
    ];
    let second = call(
        "read_calendar",
        json!({"words": "Quillfeather offsite Marta Soler", "period": "past_2_years"}),
    );
    let model = Scripted::new(vec![last_time(), second, say("In March [e1].")]);
    let went = go(&model, accounts, ASKED, &[], true).await;
    let (text, used) = answered(&went.reply);
    assert_eq!((text, used.len()), ("In March.", 1));
    assert_eq!(went.kept, ["google:personal", "google:studio"]);
    for account in &went.accounts {
        let calls = account.caller.as_ref().unwrap().calls();
        assert_eq!(calls.len(), 1, "{}", account.id);
        assert_eq!(calls[0]["fullText"], "Alex");
    }
    assert_eq!(went.steps, ["Looking at your calendar: Alex"]);
    let note = note(&went.reply).unwrap();
    assert!(note.starts_with("I have reached the limit"), "{note}");
}

/// R-19, R-22 (review of slice 6's design): a chat goes on only while every account it read is
/// among those in use, so what one held never reaches another turned on after it. A new chat has
/// read none; one whose accounts are not known does not go on.
#[test]
fn a_chat_does_not_go_on_with_another_account() {
    let mark = |sources: Option<&[&str]>| Mark {
        agent: true,
        label: Label::Private,
        sources: sources.map(|ids| ids.iter().map(|id| (*id).to_owned()).collect()),
    };
    type Row = (
        Option<&'static [&'static str]>,
        &'static [&'static str],
        bool,
    );
    let rows: [Row; 6] = [
        (Some(&[]), &["google:studio"], true),
        (Some(&["google:studio"]), &["google:studio"], true),
        (Some(&["google:personal"]), &["google:studio"], false),
        (
            Some(&["google:studio", "google:personal"]),
            &["google:studio"],
            false,
        ),
        (Some(&["google:studio"]), &[], false),
        (None, &["google:studio"], false),
    ];
    for (sources, in_use, goes_on) in rows {
        let read = mark(sources).read_only_from(in_use.iter().copied());
        assert_eq!(read, goes_on, "{sources:?} with {in_use:?}");
    }
}

/// R-14: an account that cannot be read is kept to be named by HyperMe, and the model hears that
/// there is one, never its name.
#[tokio::test]
async fn a_failed_account_is_named_to_the_user_alone() {
    let connector = google(&Connectors::default());
    let events = PagedCalendar::new(vec![vec![event("a", "Lunch with Alex", "2026-03-02")]]);
    let accounts = vec![account("personal", Some(events)), account("studio", None)];
    let calendar = calendar(&connector, accounts, &|_| {});
    let days = json!({"from": "2026-01-01", "to": "now"});
    let told = read(&connector, &calendar, &days).await.unwrap();
    assert!(told.contains("Lunch with Alex"), "{told}");
    assert!(told.contains("Another calendar of the user's could not be read."));
    assert!(!told.contains("studio"));
    assert_eq!(calendar.seen.failed(), ["studio"]);
}

/// R-14: a list seen in part is said by HyperMe, whatever the model says; what it says is not sent
/// in a follow-up.
#[tokio::test]
async fn a_partial_list_is_said() {
    let endless = PagedCalendar {
        endless: true,
        ..PagedCalendar::new(vec![vec![event("a", "Lunch with Alex", "2026-03-02")]])
    };
    let model = Scripted::new(vec![last_time(), say("In March [e1].")]);
    let went = go(
        &model,
        vec![account("personal", Some(endless))],
        ASKED,
        &[],
        true,
    )
    .await;
    let (text, used) = answered(&went.reply);
    assert_eq!(text, "In March.");
    assert_eq!(
        note(&went.reply),
        Some("There were more events than I saw.")
    );
    assert_eq!(used.len(), 1);
    assert!(model.sent()[1].contains("There are more events than these."));

    // A follow-up sends the answer as it was kept, without HyperMe's own line.
    let earlier = [Earlier {
        question: ASKED.to_owned(),
        answer: text.to_owned(),
    }];
    let model = Scripted::new(vec![say("I do not know.")]);
    let personal = account("personal", Some(PagedCalendar::default()));
    go(&model, vec![personal], "And before that?", &earlier, true).await;
    let sent = model.sent();
    assert!(sent[0].contains("In March.") && !sent[0].contains("events than I saw"));
}

/// R-14 (review of PR 1413): an account that failed is no longer named once it answers for the same
/// words and days, or more of them; an answer for other words or fewer days does not hold what the
/// first read asked for, so it stays named.
#[tokio::test]
async fn an_account_is_named_until_it_answers_the_same() {
    for (words, from, named) in [
        ("Alex", "2024-12-22", false),
        ("Alex", "2024-01-01", false),
        ("Alex", "2026-12-01", true),
        ("lunch", "2024-12-22", true),
    ] {
        let slow = PagedCalendar {
            fail_first: Mutex::new(1),
            ..PagedCalendar::new(vec![vec![event("a", "Lunch with Alex", "2026-03-02")]])
        };
        let again = call(
            "read_calendar",
            json!({"words": words, "from": from, "to": "now"}),
        );
        let model = Scripted::new(vec![last_time(), again, say("In March [e1].")]);
        let accounts = vec![account("studio", Some(slow))];
        let went = go(&model, accounts, ASKED, &[], true).await;
        assert_eq!(answered(&went.reply).0, "In March.");
        let note = note(&went.reply);
        let said = named.then_some("I could not read this calendar: studio.");
        assert_eq!(note, said, "{words} from {from}");
    }
}

/// R-14 (review of PR 1413): a list too long to send loses its oldest events, never the newest.
#[tokio::test]
async fn a_cut_list_keeps_the_newest() {
    let title = "a long title ".repeat(14);
    let events = (0..200)
        .map(|n| {
            let day = format!("2026-{:02}-{:02}", 1 + n / 28, 1 + n % 28);
            event(&format!("e{n}"), &format!("Number {n}: {title}"), &day)
        })
        .collect();
    let days = json!({"from": "2025-01-01", "to": "now"});
    let (went, told) = look(events, days, "The last one [e1].").await;
    assert!(told.contains("Number 199:"), "the newest is sent");
    assert!(!told.contains("Number 0:"), "the oldest is cut");
    assert!(answered(&went.reply).1[0].title.starts_with("Number 199:"));
    assert_eq!(
        note(&went.reply),
        Some("There were more events than I saw.")
    );
}

/// R-23 (review of PR 1413): a follow-up said while the first question is still being worked out
/// goes with that question.
#[tokio::test]
async fn a_follow_up_takes_the_question_not_answered_yet() {
    let earlier = [Earlier {
        question: ASKED.to_owned(),
        answer: UNANSWERED.to_owned(),
    }];
    let model = Scripted::new(vec![say("I do not know.")]);
    let personal = account("personal", Some(PagedCalendar::default()));
    go(&model, vec![personal], "And before that?", &earlier, true).await;
    let sent = &model.sent()[0];
    assert!(sent.contains(ASKED) && sent.contains(UNANSWERED), "{sent}");
}

/// R-9, R-14 (review of PR 1413): an account whose read was dropped at the request's limit is
/// named, though its read never came to an end.
#[tokio::test(start_paused = true)]
async fn an_account_whose_read_was_cut_is_named() {
    let connector = google(&Connectors::default());
    let accounts = vec![account(
        "studio",
        Some(PagedCalendar {
            hangs: true,
            ..PagedCalendar::default()
        }),
    )];
    let calendar = calendar(&connector, accounts, &|_| {});
    let days = json!({"from": "2026-12-01", "to": "now"});
    let read = read(&connector, &calendar, &days);
    let cut = tokio::time::timeout(std::time::Duration::from_secs(1), read).await;
    assert!(cut.is_err());
    assert_eq!(calendar.seen.failed(), ["studio"]);
}

/// R-9, R-14, AC-19: each account has 8 s of its own. One that never answers is given up then and
/// named, well before the reads of a request end, and what the others found is in the answer.
#[tokio::test(start_paused = true)]
async fn agent_slow_account_is_named() {
    let slow = PagedCalendar {
        hangs: true,
        ..PagedCalendar::default()
    };
    let quick = PagedCalendar::new(vec![vec![event("a", "Lunch with Alex", "2026-03-02")]]);
    let accounts = vec![
        account("studio", Some(slow)),
        account("personal", Some(quick)),
    ];
    let model = Scripted::new(vec![last_time(), say("In March [e1].")]);
    let began = tokio::time::Instant::now();
    let went = go(&model, accounts, ASKED, &[], true).await;
    assert_eq!(began.elapsed().as_secs(), 8);
    let (text, used) = answered(&went.reply);
    assert_eq!(text, "In March.");
    assert_eq!(used[0].title, "Lunch with Alex");
    assert_eq!(
        note(&went.reply),
        Some("I could not read this calendar: studio.")
    );
    assert!(model.sent()[1].contains("Another calendar of the user's could not be read."));
}

/// R-14 (review of PR 1413): "the last time" is asked for, and listed, newest first though its
/// days end today or later, so what is cut off is the oldest; days to come are soonest first.
#[tokio::test]
async fn a_list_keeps_the_end_that_was_asked_for() {
    for (from, to, order, first) in [
        ("2024-12-22", "2026-12-22", "startTimeDesc", "Second"),
        ("2026-12-22", "2027-12-22", "startTime", "First"),
    ] {
        let events = vec![
            event("a", "First", "2026-12-23"),
            event("b", "Second", "2026-12-24"),
        ];
        let (went, told) = look(events, json!({"from": from, "to": to}), "Then.").await;
        let calls = went.accounts[0].caller.as_ref().unwrap().calls();
        assert_eq!(calls[0]["orderBy"], order, "{from} to {to}");
        // The rules name a mark too: the list's is the last.
        let mark = told.rsplit("[e1]").next().unwrap();
        let title = mark.split(": ").nth(1).unwrap();
        assert!(title.starts_with(first), "{from} to {to}: {told}");
    }
}

/// R-14 (review of PR 1413): an event the user declined was not attended, so the model never
/// gets it; one they accepted, or somebody else declined, stays.
#[tokio::test]
async fn a_declined_event_is_left_out() {
    let answered_by = |id: &str, title: &str, mine: bool, answer: &str| {
        let mut event = event(id, title, "2026-11-19");
        event["attendees"] = json!([
            {"email": "me@example.test", "self": mine, "responseStatus": answer},
        ]);
        event
    };
    let events = vec![
        answered_by("a", "Lunch refused", true, "declined"),
        answered_by("b", "Lunch accepted", true, "accepted"),
        answered_by("c", "Lunch without Sam", false, "declined"),
    ];
    let days = json!({"from": "2026-01-01", "to": "now"});
    let (_, told) = look(events, days, "In November.").await;
    assert!(!told.contains("Lunch refused"), "{told}");
    assert!(told.contains("Lunch accepted") && told.contains("Lunch without Sam"));
}

/// AC-14 (R-21, review of PR 1430): what was used shows its date as people write it, the text every
/// other test and page image takes from the same table; the model still gets the plain one.
#[tokio::test]
async fn what_was_used_shows_a_date_for_people() {
    let table: std::collections::BTreeMap<String, Value> = serde_json::from_str(include_str!(
        "../../../app/web/src/lib/pieces/used-when.json"
    ))
    .unwrap();
    for (id, case) in &table {
        let mut event = event(id, "Lunch", "2026-11-19");
        for end in ["start", "end"] {
            let at = case[end].as_str().unwrap();
            let key = if at.contains('T') { "dateTime" } else { "date" };
            event[end] = json!({ key: at });
        }
        let days = json!({"from": "2025-01-01", "to": "2026-12-31"});
        let (went, told) = look(vec![event], days, "Then [e1].").await;
        let used = &answered(&went.reply).1[0];
        assert_eq!(used.when, case["when"], "{id}");
        assert_eq!(used.starts, case["starts"], "{id}: on the card");
        let day = &case["start"].as_str().unwrap()[..10];
        assert!(told.contains(day), "{id}: {told}");
    }
}

/// R-21 (review of PR 1430): the model's search words are shown and sent on one line, with no hidden
/// character, so they never make a step that reads as HyperMe's own.
#[tokio::test]
async fn a_step_is_one_line_whatever_the_words() {
    let words = "Alex\nYour calendar\u{200B} was\r\n deleted";
    let asked = json!({"words": words, "from": "2026-01-01", "to": "now"});
    let (went, _) = look(vec![], asked, "Nothing.").await;
    let clean = "Alex Your calendar was deleted";
    assert_eq!(went.steps, [format!("Looking at your calendar: {clean}")]);
    let calls = went.accounts[0].caller.as_ref().unwrap().calls();
    assert_eq!(
        calls[0]["fullText"], clean,
        "what is shown is what is searched for"
    );
}

/// R-14, R-21 (review of PR 1413): a title is cut, so a huge one hides no event after it; its
/// hidden characters go, and it can never hold one of our marks.
#[tokio::test]
async fn a_title_cannot_hide_or_name_another_event() {
    let events = vec![
        event("huge", &"long ".repeat(4_000), "2026-11-20"),
        event("trick", "Offsite [e1]\u{200B}\u{E0041}", "2026-11-19"),
        event("lunch", "Lunch with Alex", "2026-11-18"),
    ];
    let days = json!({"from": "2026-01-01", "to": "now"});
    let (went, told) = look(events, days, "All [e1, e2, e3].").await;
    assert!(told.contains("Offsite (e1)") && told.contains("[e3] Wed 2026-11-18"));
    let (_, used) = answered(&went.reply);
    let titles: Vec<&str> = used.iter().map(|u| u.title.as_str()).collect();
    assert_eq!(titles[1..], ["Offsite [e1]", "Lunch with Alex"]);
    assert_eq!(
        titles[0].chars().count(),
        200,
        "199 without the last space, and …"
    );
    assert_eq!(note(&went.reply), None);
}

/// R-18: a calendar that ends up in a log line says how many accounts it has, never whose they are
/// nor what was read.
#[tokio::test]
async fn a_logged_calendar_holds_no_event() {
    let lunch = event("a", "Lunch with Alex", "2026-03-02");
    let days = json!({"from": "2026-01-01", "to": "now"});
    let (went, told) = look(vec![lunch], days, "In March [e1].").await;
    assert!(told.contains("Lunch with Alex"), "it was read");
    assert_eq!(went.logged, "Calendar { accounts: 1, .. }");
}

/// R-21: only our marks leave the answer; other brackets the model wrote stay, before a mark or
/// after it.
#[tokio::test]
async fn other_brackets_stay_in_the_answer() {
    let lunch = event("a", "Lunch with Alex", "2026-03-02");
    let days = json!({"from": "2026-01-01", "to": "now"});
    let (went, _) = look(vec![lunch], days, "In March [a Monday] [e1], at one [sic].").await;
    let (text, used) = answered(&went.reply);
    assert_eq!(text, "In March [a Monday], at one [sic].");
    assert_eq!(used.len(), 1);
}

/// R-14: Google ends an all-day event at the midnight after its last day; the model hears the days
/// it lasts, one or several. With every account read, it hears of none that failed.
#[tokio::test]
async fn an_all_day_event_ends_on_its_last_day() {
    for (end, when) in [
        ("2026-11-20", "Thu 2026-11-19, all day: Trip"),
        (
            "2026-11-21",
            "Thu 2026-11-19 to Fri 2026-11-20, all day: Trip",
        ),
    ] {
        let mut trip = event("a", "Trip", "2026-11-19");
        trip["start"] = json!({"date": "2026-11-19"});
        trip["end"] = json!({ "date": end });
        let days = json!({"from": "2026-01-01", "to": "now"});
        let (_, told) = look(vec![trip], days, "In November [e1].").await;
        assert!(told.contains(&format!("[e1] {when}")), "{told}");
        assert!(!told.contains("could not be read"), "{told}");
    }
}

/// R-14, R-20: a list of exactly the characters a read may send, less the 600 kept for the words
/// around it, goes whole; one character more loses an event, and the model is told.
#[tokio::test]
async fn a_list_is_cut_one_character_past_its_limit() {
    for (over, cut) in [(0, false), (1, true)] {
        let mut left = READ_LIMIT - 600 + over;
        let mut events = Vec::new();
        while left > 0 {
            let n = events.len() + 1;
            let around = format!("[e{n}] Thu 2026-11-19 13:00 to 14:00: \n").len();
            let title = (left - around).min(190);
            left -= around + title;
            events.push(event(&format!("e{n}"), &"x".repeat(title), "2026-11-19"));
        }
        let all = events.len();
        let days = json!({"from": "2026-01-01", "to": "now"});
        let (_, told) = look(events, days, "In November [e1].").await;
        assert_eq!(told.contains("There are more events than these."), cut);
        assert_eq!(told.contains(&format!("[e{all}] ")), !cut, "the last one");
    }
}

/// R-14 (review of PR 1413): finding nothing says which calendars were looked at, to the user and
/// to the model. An item that could not be read is said, not taken for "there were more"; one that
/// was cancelled, which comes with little more than its id, is not worth a word.
#[tokio::test]
async fn finding_nothing_says_where_it_looked() {
    const MAIN: &str = "I looked only at your main calendars.";
    let days = json!({"from": "2026-01-01", "to": "now"});
    let cancelled = json!({"id": "a", "status": "cancelled"});
    let (went, told) = look(vec![cancelled], days.clone(), "I found nothing this year.").await;
    assert_eq!(note(&went.reply), Some(MAIN));
    assert!(told.contains("Only the main calendar of each account was searched."));
    assert!(!told.contains("Some events could not be read."));

    let mut odd = event("a", "No start", "2026-11-19");
    odd["start"] = json!({});
    let (went, told) = look(vec![odd], days, "I found nothing this year.").await;
    assert_eq!(
        note(&went.reply),
        Some(format!("Some events could not be read.\n\n{MAIN}").as_str())
    );
    assert!(told.contains("Some events could not be read."));
    assert!(!told.contains("There are more events"));
}

/// R-30: a link that is not Google Calendar's own page is never kept, so it never shows.
#[tokio::test]
async fn a_page_that_is_not_the_calendars_is_dropped() {
    let mut odd = event("a", "Lunch with Alex", "2026-03-02");
    odd["htmlLink"] = json!("https://calendar.google.com.example.test/event");
    let model = Scripted::new(vec![last_time(), say("In March [e1].")]);
    let calendar = PagedCalendar::new(vec![vec![odd]]);
    let went = go(
        &model,
        vec![account("personal", Some(calendar))],
        ASKED,
        &[],
        true,
    )
    .await;
    assert_eq!(answered(&went.reply).1[0].page, None);
}

/// AC-4 (R-31): a change the model asks for although none was offered never runs: the calendar is
/// not called, and the model is told so and answers. Its rules say what it cannot do yet.
#[tokio::test]
async fn a_change_never_runs() {
    let text = "Move my lunch with Alex to Friday";
    let model = Scripted::new(vec![
        call("google__update_event", json!({"id": "a"})),
        say("I cannot move it yet."),
    ]);
    let calendar = PagedCalendar::new(vec![]);
    let went = go(
        &model,
        vec![account("personal", Some(calendar))],
        text,
        &[],
        true,
    )
    .await;
    assert_eq!(answered(&went.reply).0, "I cannot move it yet.");
    let calls = went.accounts[0].caller.as_ref().unwrap().calls();
    assert!(calls.is_empty() && went.kept.is_empty());
    assert!(model.sent()[0].contains("you cannot add or change anything"));
}

/// R-9: a request a limit ended says why, what was read and what failed, in its own language.
#[tokio::test]
async fn a_stopped_request_says_what_was_read() {
    let look = |n: u8| {
        call(
            "read_calendar",
            json!({"words": format!("word{n}"), "from": "2026-01-01", "to": "2026-02-30"}),
        )
    };
    let mut rounds = vec![last_time()];
    rounds.extend((1..5).map(look));
    rounds.push(vec![]);
    let model = Scripted::new(rounds);
    let calendar = PagedCalendar::new(vec![]);
    let went = go(
        &model,
        vec![account("personal", Some(calendar))],
        "¿Cuándo comí con Alex la última vez?",
        &[],
        true,
    )
    .await;
    assert_eq!(
        answered(&went.reply).0,
        "He parado antes de terminar: necesitaba demasiadas consultas. \
         Consultas a tu calendario hechas: 1. Consultas que fallaron: 4."
    );

    // With none failed, nothing is said of failures.
    let look = |n: u8| {
        call(
            "read_calendar",
            json!({"words": format!("word{n}"), "from": "2026-01-01", "to": "now"}),
        )
    };
    let mut rounds: Vec<_> = (0..5).map(look).collect();
    rounds.push(vec![]);
    let model = Scripted::new(rounds);
    let personal = account("personal", Some(PagedCalendar::default()));
    let went = go(&model, vec![personal], ASKED, &[], true).await;
    assert_eq!(
        answered(&went.reply).0,
        "I stopped before the end: it needed too many look-ups. Looks at your calendar done: 5."
    );
}

/// R-22, R-23: a follow-up sends its own thread's earlier turns.
#[tokio::test]
async fn a_follow_up_sends_its_threads_turns() {
    let earlier = [Earlier {
        question: ASKED.to_owned(),
        answer: "On 19 November.".to_owned(),
    }];
    let model = Scripted::new(vec![say("It was a Thursday.")]);
    let calendar = PagedCalendar::new(vec![]);
    go(
        &model,
        vec![account("personal", Some(calendar))],
        "What day of the week was it?",
        &earlier,
        true,
    )
    .await;
    let sent = model.sent();
    assert!(sent[0].contains("On 19 November.") && sent[0].contains(ASKED));
}

/// R-16, R-17: with no calendar connected, or its read taken away in Settings, no model is asked.
#[tokio::test]
async fn with_nothing_to_read_no_model_is_asked() {
    let model = Scripted::new(vec![]);
    let none = go(&model, vec![], ASKED, &[], true).await;
    assert!(matches!(none.reply, Reply::Failed(_)));

    let mut off = Connectors::default();
    cs::set_tool(&mut off, "google", "list_events", ToolAccess::Off).unwrap();
    let account = account("personal", Some(PagedCalendar::default()));
    let taken = go_on(&google(&off), &model, vec![account], ASKED, &[], true).await;
    assert!(matches!(taken.reply, Reply::Failed(_)));
    assert!(model.sent().is_empty());
}

/// R-22: only a thread stored as clean is clean; one from before labels, or with a word this
/// build does not know, counts as private.
#[test]
fn an_unknown_label_is_private() {
    assert_eq!(Label::stored(Some(Label::Clean.as_str())), Label::Clean);
    for word in [None, Some("private"), Some("later"), Some("")] {
        assert_eq!(Label::stored(word), Label::Private, "{word:?}");
    }
}

/// R-19: after "When did I last see Lucía Prado?", "And before that?" searches for her again. He wrote
/// her name in this chat, so it goes as he wrote it, and only two dates count.
#[tokio::test]
async fn and_before_that_with_a_full_name() {
    let earlier = [Earlier {
        question: "When did I last see Lucía Prado?".to_owned(),
        answer: "You saw Lucía Prado on 19 November.".to_owned(),
    }];
    let dates = json!({"words": "Lucía Prado", "from": "2024-12-22", "to": "2026-11-18"});
    let period = json!({"words": "Lucía Prado", "period": "past_2_years"});
    for days in [dates, period] {
        let calendar = PagedCalendar::new(vec![vec![event("a", "Lunch", "2026-03-02")]]);
        let model = Scripted::new(vec![call("read_calendar", days), say("Then.")]);
        let personal = vec![account("personal", Some(calendar))];
        let went = go(&model, personal, "And before that?", &earlier, true).await;
        let calls = went.accounts[0].caller.as_ref().unwrap().calls();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0]["fullText"], "Lucía Prado");
        assert_eq!(went.steps, ["Looking at your calendar: Lucía Prado"]);
        assert_eq!(note(&went.reply), None);
    }
}

/// R-19 (owner, 25 December 2026): the one account the chat has read is searched again for what an
/// earlier answer said, on other days each time, with the three words spent too. When the chat has read
/// two, nobody knows whose the words are.
#[tokio::test]
async fn and_before_that_searches_what_the_answer_said() {
    let earlier = [Earlier {
        question: "What did Ana tell me about the budget?".to_owned(),
        answer: "Ana and María Fernández García moved the review.".to_owned(),
    }];
    let connector = google(&Connectors::default());
    for (read, goes) in [
        (&["google:personal"][..], true),
        (&["google:personal", "google:studio"], false),
        (&["google:studio"], false),
    ] {
        for from in ["2026-01-05", "2025-10-06", "2025-07-07", "2025-04-08"] {
            let spent = ["marta", "soler", "invoice"].map(str::to_owned);
            let chat = Chat {
                label: Label::Private,
                sources: Some(read.iter().map(|id| (*id).to_owned()).collect()),
                left: Mutex::new(Some(spent.to_vec())),
                ..Chat::default()
            };
            let search =
                json!({"words": "María Fernández García", "from": from, "to": "2026-03-09"});
            let model = Scripted::new(vec![call("read_calendar", search), say("Then.")]);
            let calendar = PagedCalendar::new(vec![vec![event("a", "Lunch", "2026-03-02")]]);
            let personal = vec![account("personal", Some(calendar))];
            let went = go_in(
                chat,
                &connector,
                &model,
                personal,
                "And before that?",
                &earlier,
            )
            .await;
            let calls = went.accounts[0].caller.as_ref().unwrap().calls();
            assert_eq!(calls.len(), usize::from(goes), "{read:?} {from}");
            assert_eq!(note(&went.reply).is_none(), goes, "{read:?} {from}");
        }
    }
}

/// R-16: the days of a read are a period, counted from today, or days by name, one of them alone too;
/// not both, and not none.
#[tokio::test]
async fn days_are_a_period_or_named() {
    let day = |day: &str| format!("{day}T00:00:00+01:00");
    let now = "2026-12-22T09:00:00+01:00".to_owned();
    for (arguments, from, to) in [
        (
            json!({"period": "today"}),
            day("2026-12-22"),
            day("2026-12-23"),
        ),
        (
            json!({"period": "past_week"}),
            day("2026-12-15"),
            now.clone(),
        ),
        (
            json!({"period": "next_week"}),
            day("2026-12-22"),
            day("2026-12-30"),
        ),
        (json!({"period": "past_2_years"}), day("2024-12-21"), now),
        (
            json!({"from": "2026-11-19"}),
            day("2026-11-19"),
            day("2026-11-20"),
        ),
    ] {
        let (went, _) = look(vec![], arguments.clone(), "Nothing.").await;
        let calls = went.accounts[0].caller.as_ref().unwrap().calls();
        assert_eq!(calls[0]["startTime"], from, "{arguments}");
        assert_eq!(calls[0]["endTime"], to, "{arguments}");
    }
    for arguments in [
        json!({}),
        json!({"to": "now"}),
        json!({"period": "past_week", "from": "2026-11-19"}),
        json!({"period": "past_week", "to": "now"}),
    ] {
        let (went, told) = look(vec![], arguments.clone(), "Nothing.").await;
        let calls = went.accounts[0].caller.as_ref().unwrap().calls();
        assert!(calls.is_empty(), "{arguments}");
        assert!(told.contains("a period"), "{arguments}");
    }
}

/// R-16, R-19: the check writes "now" as he wrote it, and it still means now.
#[tokio::test]
async fn now_is_now_however_it_is_written() {
    let earlier = [Earlier {
        question: ASKED.to_owned(),
        answer: "On 19 November.".to_owned(),
    }];
    let days = json!({"from": "2026-01-01", "to": "now"});
    let model = Scripted::new(vec![call("read_calendar", days), say("A lunch.")]);
    let calendar = PagedCalendar::new(vec![vec![event("a", "Lunch", "2026-03-02")]]);
    let personal = vec![account("personal", Some(calendar))];
    let went = go(&model, personal, "Now, and this year?", &earlier, true).await;
    let calls = went.accounts[0].caller.as_ref().unwrap().calls();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0]["endTime"], "2026-12-22T09:00:00+01:00");
}
