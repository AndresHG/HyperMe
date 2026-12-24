//! Spec 922 slice 1c (`specs/922-hyper-agent/spec.md`): a request to the agent from its words to
//! its answer, over a fake calendar and a scripted model. Invented events, no network, no key.

#[path = "common/pages.rs"]
mod pages;

use std::sync::Mutex;

use hyperme_core::agent::calendar::{Account, Calendar, Seen};
use hyperme_core::agent::label::{Label, Used};
use hyperme_core::agent::request::{Reply, Request, work_it_out};
use hyperme_core::chat::{AnswerEvent, AnswerModel, Earlier, Message};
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

/// What a request came to: the reply, the accounts stored before a read, and the steps.
struct Went {
    reply: Reply,
    kept: Vec<String>,
    steps: Vec<String>,
    accounts: Vec<Account<PagedCalendar>>,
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
    let (kept, steps) = (Mutex::new(Vec::new()), Mutex::new(Vec::new()));
    let keep = |account: &str| {
        kept.lock().unwrap().push(account.to_owned());
        storing.then_some(()).ok_or_else(|| "disk full".to_owned())
    };
    let step = |said: &str| steps.lock().unwrap().push(said.to_owned());
    let calendar = Calendar {
        pull: connector.pulls.iter().find(|p| p.into == "events").unwrap(),
        accounts,
        now: datetime!(2026-12-22 08:00 UTC).to_utc(),
        zone: &Madrid,
        keep: &keep,
        step: &step,
        seen: Seen::default(),
    };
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
    let reply = work_it_out(model, prices, connector, &calendar, &request).await;
    let accounts = calendar.accounts;
    Went {
        reply,
        kept: kept.into_inner().unwrap(),
        steps: steps.into_inner().unwrap(),
        accounts,
    }
}

fn answered(reply: &Reply) -> (&str, &[Used]) {
    match reply {
        Reply::Answered { text, used, .. } => (text, used),
        other => panic!("{other:?}"),
    }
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
    let day = |id: &str, title: &str, when: &str| Used {
        source: "google:personal".to_owned(),
        id: id.to_owned(),
        title: title.to_owned(),
        when: when.to_owned(),
        page: Some(format!(
            "https://calendar.google.com/calendar/event?eid={id}"
        )),
    };
    assert_eq!(
        used,
        [
            day("b", "Lunch: Alex and Sam", "Thu 2026-11-19 13:00 to 14:00"),
            day("a", "Lunch with Alex", "Mon 2026-03-02 13:00 to 14:00"),
        ]
    );
    let calls = went.accounts[0].caller.as_ref().unwrap().calls();
    assert_eq!(calls.len(), 2, "both pages");
    assert_eq!(calls[0]["fullText"], "Alex");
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

/// R-14: an account that cannot be read is named in the answer by HyperMe, whatever the model
/// says, and its name never goes to the model; a list seen in part says so too.
#[tokio::test]
async fn a_failed_account_and_a_partial_list_are_said() {
    let endless = PagedCalendar {
        endless: true,
        ..PagedCalendar::new(vec![vec![event("a", "Lunch with Alex", "2026-03-02")]])
    };
    let model = Scripted::new(vec![last_time(), say("In March [e1].")]);
    let went = go(
        &model,
        vec![account("personal", Some(endless)), account("studio", None)],
        ASKED,
        &[],
        true,
    )
    .await;
    let (text, used) = answered(&went.reply);
    assert_eq!(
        text,
        "In March.\n\nI could not read this calendar: studio.\n\n\
         I saw only part of your calendar: there were more events."
    );
    assert_eq!(used.len(), 1);
    let sent = model.sent();
    assert!(sent[1].contains("There are more events than these."));
    assert!(sent[1].contains("Another calendar of the user's could not be read."));
    assert!(!sent[1].contains("studio"));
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
