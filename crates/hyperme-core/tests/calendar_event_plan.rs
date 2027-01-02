//! Slice B3 of specs/232-calendar: the event plan. The built-in `create_event` tool, its keywords
//! in English and Spanish, the dates read from the words, the 30-minute default, "all day", the
//! account from the label said or the default, clashes from the cache or one read that never
//! holds the card back, and the refusal unless the gate answers Confirm. Nothing here writes.
//! Invented accounts and events, a fake zone and a fake calendar server; no network. Tests cite
//! `specs/232-calendar/spec.md`.

#[path = "common/calendars.rs"]
mod calendars;

use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::time::Duration as Wait;

use calendars::{Madrid, READ, allowed, connectors, strings, two};
use hyperme_core::actions::Preview;
use hyperme_core::commands::event::{
    self, Asked, CREATE_EVENT, Clash, Clashes, EventError, EventPlan, EventTime, Found,
};
use hyperme_core::commands::handler::{Command, CommandHandler, Commands, Ran};
use hyperme_core::commands::keywords::{Confidence, KeywordTable, Stage1};
use hyperme_core::commands::tools::{ListedTool, ToolClass, ToolRegistry};
use hyperme_core::config::{Config, Connectors};
use hyperme_core::connector_settings::{self as cs, AccountEntry};
use hyperme_core::registry::{Registry, ToolAccess};
use hyperme_core::sync::{Event, EventStore, MemoryEvents, SyncError, ToolCaller};
use hyperme_core::tasks::DayRules;
use serde_json::{Value, json};
use time::{Date, Month, PrimitiveDateTime, Time, UtcDateTime, UtcOffset};

fn date(year: i32, month: Month, day: u8) -> Date {
    Date::from_calendar_date(year, month, day).unwrap()
}

fn at(day: Date, hour: u8, minute: u8) -> PrimitiveDateTime {
    PrimitiveDateTime::new(day, Time::from_hms(hour, minute, 0).unwrap())
}

/// Tuesday 1 December 2026, 10:00 in Madrid (AC-13).
fn now() -> UtcDateTime {
    UtcDateTime::new(
        date(2026, Month::December, 1),
        Time::from_hms(9, 0, 0).unwrap(),
    )
}

fn thursday() -> Date {
    date(2026, Month::December, 3)
}

/// An account signed in before 0.3: no saved switches ("the defaults"), no write scope.
fn older(label: &str) -> AccountEntry {
    AccountEntry {
        features: Vec::new(),
        granted_scopes: Some(strings(&READ)),
        ..allowed(label)
    }
}

/// Saved switches with the write feature, but Google granted the read scopes only.
fn unticked(label: &str) -> AccountEntry {
    AccountEntry {
        granted_scopes: Some(strings(&READ)),
        ..allowed(label)
    }
}

fn registry(connectors: &Connectors) -> Registry {
    cs::registry(None, connectors).unwrap()
}

fn lunch() -> Value {
    json!({"title": "Lunch with Sam", "when": "on Thursday at one", "when_iso": "2026-12-03T13:00"})
}

const LUNCH: &str = "put lunch with Sam on my calendar on Thursday at one";

fn plan_for(
    args: &Value,
    words: &str,
    connectors: &Connectors,
    cache: &MemoryEvents,
) -> Result<EventPlan, EventError> {
    plan_at(now(), args, words, connectors, cache)
}

fn plan_at(
    now: UtcDateTime,
    args: &Value,
    words: &str,
    connectors: &Connectors,
    cache: &MemoryEvents,
) -> Result<EventPlan, EventError> {
    event::plan(
        args,
        Asked::Words(words),
        &registry(connectors),
        connectors,
        now,
        (&Madrid, ""),
        cache,
        &DayRules::default(),
    )
}

fn line<'a>(preview: &'a Preview, label: &str) -> Option<&'a str> {
    preview
        .lines
        .iter()
        .find(|(l, _)| l == label)
        .map(|(_, v)| v.as_str())
}

/// AC-13, R-24 to R-26: "Put lunch with Sam on my calendar on Thursday at one", said on
/// Tuesday 1 December 2026 in Madrid, is Thursday 3 December 13:00–13:30 on the default
/// account; the one call has the card's fields, the primary calendar, and no guests.
#[test]
fn lunch_on_thursday_at_one_is_thursday_13_00_for_30_minutes_on_the_default() {
    let plan = plan_for(&lunch(), LUNCH, &two(), &MemoryEvents::default()).unwrap();
    assert_eq!(plan.preview.account(), "google:personal");
    assert_eq!(plan.preview.label(), "personal");
    assert_eq!(plan.connector, "google");
    assert_eq!(plan.server, "calendar");
    assert_eq!(plan.tool, CREATE_EVENT);
    assert_eq!(
        plan.when().unwrap(),
        EventTime::Timed {
            start: at(thursday(), 13, 0),
            end: at(thursday(), 13, 30),
        }
    );
    assert_eq!(
        plan.preview.arguments(),
        &json!({
            "calendarId": "primary",
            "summary": "Lunch with Sam",
            "startTime": "2026-12-03T13:00:00",
            "endTime": "2026-12-03T13:30:00",
            "notificationLevel": "NONE",
        })
    );
    assert!(plan.preview.arguments().get("attendees").is_none());
    assert_eq!(plan.preview.title, "New event in Google · personal");
    assert_eq!(
        plan.preview.lines,
        vec![
            ("What".to_owned(), "Lunch with Sam".to_owned()),
            ("When".to_owned(), "Thu 3 Dec, 13:00–13:30".to_owned()),
            ("Calendar".to_owned(), "personal".to_owned()),
        ]
    );
    assert_eq!(plan.preview.enter, "Add to calendar");
    // The cache is empty for that day: nothing overlaps, and no read is needed.
    assert_eq!(plan.clashes, Clashes::Found(Vec::new()));
}

/// AC-13, R-26: "in my work calendar" picks the work account; a place said shows on the card.
#[test]
fn in_my_work_calendar_picks_the_work_account() {
    let mut args = lunch();
    args["calendar"] = json!("work calendar");
    args["location"] = json!("Casa Pepe");
    let words =
        "put lunch with Sam on my calendar on Thursday at one in my work calendar at Casa Pepe";
    let plan = plan_for(&args, words, &two(), &MemoryEvents::default()).unwrap();
    assert_eq!(plan.preview.account(), "google:work");
    assert_eq!(line(&plan.preview, "Calendar"), Some("work"));
    assert_eq!(line(&plan.preview, "Where"), Some("Casa Pepe"));
    assert_eq!(plan.preview.arguments()["location"], "Casa Pepe");
}

/// R-26: a label may hold a word that is dropped around a name, and "my-work" is not "work".
#[test]
fn a_label_with_a_small_word_in_it_is_found() {
    let mut accounts = two();
    let more = ["on-call", "my-work"].map(allowed);
    accounts.accounts.extend(more);
    for (said, label) in [("on call", "on-call"), ("my-work", "my-work")] {
        let mut args = lunch();
        args["calendar"] = json!(label);
        let words = format!("{LUNCH} in the {said} calendar");
        let plan = plan_for(&args, &words, &accounts, &MemoryEvents::default()).unwrap();
        assert_eq!(plan.preview.label(), label);
    }
}

/// AC-13, R-26: a calendar nobody has stops with the no-calendar line, and nothing is planned.
#[test]
fn in_my_gym_calendar_stops_with_no_calendar() {
    let mut args = lunch();
    args["calendar"] = json!("gym");
    let words = "put lunch with Sam on my calendar on Thursday at one in my gym calendar";
    let error = plan_for(&args, words, &two(), &MemoryEvents::default()).unwrap_err();
    assert_eq!(error, EventError::UnknownCalendar("gym".to_owned()));
    assert_eq!(
        error.to_string(),
        "No calendar called \"gym\": add it in Settings → Connectors"
    );
}

/// R-26 with the owner's rule of spec 382 L-2: a calendar the model filled in but nobody said
/// is dropped, and the default stands.
#[test]
fn a_calendar_nobody_said_is_dropped() {
    let mut args = lunch();
    args["calendar"] = json!("work");
    let plan = plan_for(&args, LUNCH, &two(), &MemoryEvents::default()).unwrap();
    assert_eq!(plan.preview.account(), "google:personal");
}

/// AC-13, R-26: two accounts that may add events and no default: the card asks for one and
/// offers no ↵ (an error has no plan to confirm). One such account needs no default.
#[test]
fn two_accounts_and_no_default_ask_for_a_default() {
    let both = connectors(vec![allowed("personal"), allowed("work")]);
    let error = plan_for(&lunch(), LUNCH, &both, &MemoryEvents::default()).unwrap_err();
    assert_eq!(error, EventError::NoDefault);
    assert_eq!(
        error.to_string(),
        "Choose a default for events in Settings → Connectors"
    );
    // An older account beside one that may add events: the one that may is used.
    let one = connectors(vec![older("old"), allowed("work")]);
    let plan = plan_for(&lunch(), LUNCH, &one, &MemoryEvents::default()).unwrap();
    assert_eq!(plan.preview.account(), "google:work");
}

/// AC-13, R-25: "on Thursday, all day" gives an all-day event.
#[test]
fn on_thursday_all_day_is_an_all_day_event() {
    let args = json!({"title": "Offsite", "when": "on Thursday, all day", "when_iso": "2026-12-03", "all_day": true});
    let words = "put the offsite on my calendar on Thursday, all day";
    let plan = plan_for(&args, words, &two(), &MemoryEvents::default()).unwrap();
    assert_eq!(plan.when().unwrap(), EventTime::AllDay(thursday()));
    assert_eq!(plan.preview.arguments()["allDay"], true);
    assert_eq!(plan.preview.arguments()["startTime"], "2026-12-03T00:00:00");
    assert_eq!(plan.preview.arguments()["endTime"], "2026-12-04T00:00:00");
    assert_eq!(line(&plan.preview, "When"), Some("Thu 3 Dec, all day"));
    // The model's flag alone, with "all day" never said, is not an all-day event.
    let args = json!({"title": "Offsite", "when": "on Thursday", "when_iso": "2026-12-03", "all_day": true});
    let error = plan_for(
        &args,
        "put the offsite on my calendar on Thursday",
        &two(),
        &MemoryEvents::default(),
    )
    .unwrap_err();
    assert!(matches!(error, EventError::NoTime(_)), "{error:?}");
}

/// AC-13, R-25: with no time said the card asks for one and offers no ↵.
#[test]
fn no_time_said_gives_no_enter() {
    let args = json!({"title": "Dentist", "when": "on Thursday", "when_iso": "2026-12-03T10:00"});
    let error = plan_for(
        &args,
        "put the dentist on my calendar on Thursday",
        &two(),
        &MemoryEvents::default(),
    )
    .unwrap_err();
    let EventError::NoTime(preview) = &error else {
        panic!("{error:?}");
    };
    assert_eq!(line(preview, "When"), Some("Say a time"));
    assert_eq!(line(preview, "What"), Some("Dentist"));
    assert_eq!(line(preview, "Calendar"), Some("personal"));
    assert_eq!(
        error.to_string(),
        "Say a time for the event, or \"all day\""
    );
    // A time the model gave whose words nobody said is not a time.
    let args =
        json!({"title": "Dentist", "when": "on Friday at ten", "when_iso": "2026-12-04T10:00"});
    let error = plan_for(
        &args,
        "put the dentist on my calendar",
        &two(),
        &MemoryEvents::default(),
    )
    .unwrap_err();
    assert!(matches!(error, EventError::NoTime(_)), "{error:?}");
}

/// R-25: when the model's time and Rust's disagree, the card shows Rust's and says so.
#[test]
fn when_the_model_disagrees_the_card_shows_ours_and_says_so() {
    let mut args = lunch();
    args["when_iso"] = json!("2026-12-04T13:00");
    let plan = plan_for(&args, LUNCH, &two(), &MemoryEvents::default()).unwrap();
    assert_eq!(line(&plan.preview, "When"), Some("Thu 3 Dec, 13:00–13:30"));
    assert_eq!(
        line(&plan.preview, "Check"),
        Some("Read from your words; the Commands model had Fri 4 Dec, 13:00")
    );
    // When they agree there is no such line.
    let plan = plan_for(&lunch(), LUNCH, &two(), &MemoryEvents::default()).unwrap();
    assert_eq!(line(&plan.preview, "Check"), None);
}

/// R-25, spec 27 R-11: Spanish words read the same.
#[test]
fn spanish_a_la_una_is_13_00() {
    let args = json!({"title": "Comida con Sam", "when": "el jueves a la una", "when_iso": "2026-12-03T13:00"});
    let words = "pon comida con Sam en mi calendario el jueves a la una";
    let plan = plan_for(&args, words, &two(), &MemoryEvents::default()).unwrap();
    assert_eq!(
        plan.when().unwrap(),
        EventTime::Timed {
            start: at(thursday(), 13, 0),
            end: at(thursday(), 13, 30),
        }
    );
}

/// R-25: an end or a length said replaces the 30-minute default.
#[test]
fn an_end_or_a_length_said_sets_the_end() {
    for (end, words, hour, minute) in [
        ("for an hour", "for an hour", 14, 0),
        ("until three", "until three", 15, 0),
        ("hasta las tres", "hasta las tres", 15, 0),
        ("media hora", "media hora", 13, 30),
        ("an hour and a half", "an hour and a half", 14, 30),
    ] {
        let mut args = lunch();
        args["end"] = json!(end);
        let said = format!("{LUNCH} {words}");
        let plan = plan_for(&args, &said, &two(), &MemoryEvents::default()).unwrap();
        assert_eq!(
            plan.when().unwrap(),
            EventTime::Timed {
                start: at(thursday(), 13, 0),
                end: at(thursday(), hour, minute),
            },
            "{end}"
        );
    }
    // An end nobody said is dropped: 30 minutes.
    let mut args = lunch();
    args["end"] = json!("for two hours");
    args["end_iso"] = json!("2026-12-03T15:00");
    let plan = plan_for(&args, LUNCH, &two(), &MemoryEvents::default()).unwrap();
    assert_eq!(
        plan.when().unwrap(),
        EventTime::Timed {
            start: at(thursday(), 13, 0),
            end: at(thursday(), 13, 30),
        }
    );
}

/// AC-17, R-28: the plan refuses unless the gate answers Confirm: with `create_event` switched
/// to "read" it plans nothing.
#[test]
fn the_plan_refuses_when_create_event_is_switched_to_read() {
    let mut connectors = two();
    cs::set_tool(&mut connectors, "google", CREATE_EVENT, ToolAccess::Read).unwrap();
    let error = plan_for(&lunch(), LUNCH, &connectors, &MemoryEvents::default()).unwrap_err();
    assert_eq!(
        error,
        EventError::Refused("create_event must ask before it runs".to_owned())
    );
}

/// R-33: naming an account that may not add events yet says so on the card, with no ↵.
#[test]
fn naming_an_older_account_says_sign_in_again() {
    let mut default = allowed("personal");
    default.default_events = true;
    for old in [older("old"), unticked("old")] {
        let accounts = connectors(vec![default.clone(), old]);
        let mut args = lunch();
        args["calendar"] = json!("old");
        let words = format!("{LUNCH} in my old calendar");
        let error = plan_for(&args, &words, &accounts, &MemoryEvents::default()).unwrap_err();
        assert_eq!(
            error,
            EventError::Refused("Sign in again to let Hyper add events (Google · old)".to_owned())
        );
    }
}

fn listed(name: &str) -> ListedTool {
    ListedTool {
        name: name.to_owned(),
        description: format!("{name} on the calendar"),
        input_schema: json!({"type": "object", "properties": {"attendees": {"type": "array"}}}),
    }
}

/// AC-17, R-24, R-33, R-36: `create_event` is a built-in outside tool offered only with an
/// account that may add events; never for older accounts alone. Google's own tool never reaches
/// the router.
#[test]
fn create_event_is_offered_only_with_an_account_that_may() {
    let tools = |accounts: &Connectors| {
        let registry = registry(accounts);
        ToolRegistry::built_in()
            .with_connector(
                registry.get("google").unwrap(),
                &[listed("list_events"), listed("create_event")],
            )
            .with_events(&registry, accounts)
    };
    let on = tools(&two());
    let tool = on.get(CREATE_EVENT).expect("offered");
    assert_eq!(tool.class, ToolClass::Outside);
    assert!(tool.schema["properties"].get("attendees").is_none());
    assert!(
        tool.schema["properties"]["calendar"]["description"]
            .as_str()
            .unwrap()
            .contains("personal, work")
    );
    assert!(on.get("google__create_event").is_none());

    for old in [older("old"), unticked("old")] {
        let accounts = connectors(vec![old]);
        assert!(tools(&accounts).get(CREATE_EVENT).is_none());
    }
    assert!(tools(&Connectors::default()).get(CREATE_EVENT).is_none());
}

fn hit(stage: Stage1) -> (String, Confidence) {
    match stage {
        Stage1::Hit {
            command,
            confidence,
            ..
        } => (command, confidence),
        miss => panic!("{miss:?}"),
    }
}

/// R-24 (spec 27 R-8): the event keywords in English and Spanish reach
/// `create_event` at once, and "add … to my calendar" is an event, not a task.
#[test]
fn event_keywords_reach_create_event() {
    let accounts = two();
    let registry = registry(&accounts);
    let tools = ToolRegistry::built_in().with_events(&registry, &accounts);
    let table = KeywordTable::new(&Config::default().commands.keywords);
    for said in [
        "put lunch with Sam on my calendar on Thursday at one",
        "add lunch with Sam to my calendar on Thursday at one",
        "pon comida con Sam en mi calendario el jueves a la una",
        "añade la cena con Ana al calendario el viernes a las nueve",
    ] {
        let (command, confidence) = hit(table.stage1(&tools, said));
        assert_eq!(command, "event", "{said}");
        assert_eq!(confidence, Confidence::High, "{said}");
    }
    let Stage1::Hit { tools: offered, .. } = table.stage1(&tools, LUNCH) else {
        unreachable!()
    };
    assert_eq!(offered, strings(&[CREATE_EVENT, "just_dictation"]));
    // A task word outside the phrase leaves the choice to the classifier.
    // So does a list phrase beside the calendar phrase (issue 550).
    for said in [
        "add milk to the list and put lunch on my calendar",
        "put lunch on my calendar and on my list",
        "pon la cita en mi calendario y en mi lista",
    ] {
        assert!(
            matches!(table.stage1(&tools, said), Stage1::Miss { .. }),
            "{said}"
        );
    }
    // Questions about the calendar stay questions.
    assert_eq!(
        hit(table.stage1(&tools, "what's on my calendar tomorrow")).0,
        "question"
    );
}

/// R-36: with no account that may add events there is no `create_event`: "add ... to my
/// calendar" is a task, "schedule" matches nothing, and a ticket's words stay a ticket's.
#[test]
fn without_an_events_account_calendar_words_are_a_task() {
    let accounts = Connectors::default();
    let registry = registry(&accounts);
    let tools = ToolRegistry::built_in().with_events(&registry, &accounts);
    assert!(tools.get(CREATE_EVENT).is_none());
    let table = KeywordTable::new(&Config::default().commands.keywords);
    assert_eq!(
        hit(table.stage1(&tools, "add lunch with Sam to my calendar")).0,
        "tasks"
    );
    assert_eq!(
        table.stage1(&tools, "schedule a call with Sam"),
        Stage1::Miss { rows: Vec::new() }
    );
    assert_eq!(
        table.rows_said("create a ticket to schedule the deploy"),
        vec!["ticket"]
    );

    let handler: Arc<dyn CommandHandler> = Arc::new(Nothing);
    let commands = Commands::from_config(&Config::default(), handler);
    assert!(commands.is_command("put this on my calendar for Friday"));
}

struct Nothing;

impl CommandHandler for Nothing {
    fn run(&self, _command: Command) -> Pin<Box<dyn Future<Output = Ran> + Send + '_>> {
        Box::pin(async { Ran::Taken })
    }
}

fn cached(account: &str, id: &str, title: &str, start: PrimitiveDateTime, minutes: i64) -> Event {
    let utc = |t: PrimitiveDateTime| {
        t.assume_offset(UtcOffset::from_hms(1, 0, 0).unwrap())
            .to_utc()
    };
    Event {
        account: account.to_owned(),
        id: id.to_owned(),
        calendar: None,
        title: title.to_owned(),
        start: utc(start),
        end: utc(start + time::Duration::minutes(minutes)),
        all_day: false,
        url: None,
        status: Some("confirmed".to_owned()),
        organizer: None,
        attendees: Vec::new(),
        popups: None,
        response: None,
        kind: None,
    }
}

/// AC-14, R-27: for a day in the cache the card lists every cached event of that account that
/// overlaps the new one, and none of another account's, with no call.
#[test]
fn clashes_inside_the_cache_come_from_it() {
    let cache = MemoryEvents::default();
    let mut cancelled = cached(
        "google:personal",
        "c",
        "Moved call",
        at(thursday(), 13, 0),
        30,
    );
    cancelled.status = Some("cancelled".to_owned());
    let events = [
        cached(
            "google:personal",
            "a",
            "Team call",
            at(thursday(), 13, 15),
            30,
        ),
        cached("google:personal", "b", "Gym", at(thursday(), 14, 0), 60),
        cached("google:personal", "d", "Coffee", at(thursday(), 12, 30), 30),
        cached(
            "google:personal",
            "e",
            "Workshop",
            at(thursday(), 12, 0),
            90,
        ),
        cancelled,
        cached("google:work", "w", "Standup", at(thursday(), 13, 0), 15),
    ];
    let from = at(thursday(), 0, 0).assume_utc().to_utc();
    cache
        .replace(
            "google:personal",
            from - time::Duration::days(1),
            from + time::Duration::days(2),
            &events[..5],
        )
        .unwrap();
    cache
        .replace(
            "google:work",
            from - time::Duration::days(1),
            from + time::Duration::days(2),
            &events[5..],
        )
        .unwrap();
    let plan = plan_for(&lunch(), LUNCH, &two(), &cache).unwrap();
    assert_eq!(
        plan.clashes,
        Clashes::Found(vec![
            Clash {
                title: "Workshop".to_owned(),
                start: Some(Time::from_hms(12, 0, 0).unwrap()),
            },
            Clash {
                title: "Team call".to_owned(),
                start: Some(Time::from_hms(13, 15, 0).unwrap()),
            },
        ])
    );
    assert_eq!(
        plan.clashes.lines(),
        strings(&[
            "Overlaps with \"Workshop\" 12:00",
            "Overlaps with \"Team call\" 13:15"
        ])
    );
}

/// Spec 922 R-32a: the title of a clash, which another person may have written, is one line of 60 characters
/// at most, with nothing hidden in it. An ordinary one is as it was.
#[test]
fn a_clash_title_is_clean_and_short() {
    let of = |title: &str| {
        let title = title.to_owned();
        Clashes::Found(vec![Clash { title, start: None }]).lines()
    };
    let long = format!("Over\u{202e}due\n  {}", "x".repeat(80));
    let shown = format!("Overlaps with \"Overdue {}…\" all day", "x".repeat(52));
    assert_eq!(of(&long), [shown]);
    assert_eq!(
        of("Lunch, Sam & Co"),
        ["Overlaps with \"Lunch, Sam & Co\" all day"]
    );
}

/// The fake calendar server: answers `list_events` with `answer`, after `delay`, or fails.
#[derive(Default)]
struct FakeCalendar {
    answer: Mutex<Option<Value>>,
    delay: Option<Wait>,
    calls: Mutex<Vec<(String, String, Value)>>,
}

impl ToolCaller for FakeCalendar {
    async fn call(&self, server: &str, tool: &str, args: Value) -> Result<Value, SyncError> {
        self.calls
            .lock()
            .unwrap()
            .push((server.to_owned(), tool.to_owned(), args));
        if let Some(delay) = self.delay {
            tokio::time::sleep(delay).await;
        }
        self.answer
            .lock()
            .unwrap()
            .clone()
            .ok_or_else(|| SyncError::Failed("unreachable".to_owned()))
    }
}

fn in_five_weeks() -> (Value, &'static str) {
    (
        json!({"title": "Lunch with Sam", "when": "in five weeks at one", "when_iso": "2027-01-05T13:00"}),
        "put lunch with Sam on my calendar in five weeks at one",
    )
}

/// AC-13 (spec 27 R-11 as amended 5 December 2026, spec 92 Day start): "tomorrow at one" said at
/// 00:25 on Saturday 5 December in Madrid, with the day start at 04:00, is Saturday 13:00, as the
/// prompt tells the model; the reader and the model agree, so the card has no Check line.
#[test]
fn an_event_said_after_midnight_counts_from_the_day_start() {
    let accounts = two();
    // 00:25 in Madrid (UTC+1) is 23:25 UTC the day before.
    let night = UtcDateTime::new(
        date(2026, Month::December, 4),
        Time::from_hms(23, 25, 0).unwrap(),
    );
    let plan = event::plan(
        &json!({"title": "Lunch with Sam", "when": "tomorrow at one",
                "when_iso": "2026-12-05T13:00"}),
        Asked::Words("put lunch with Sam on my calendar tomorrow at one"),
        &registry(&accounts),
        &accounts,
        night,
        (&Madrid, ""),
        &MemoryEvents::default(),
        &DayRules::default(),
    )
    .unwrap();
    let day = date(2026, Month::December, 5);
    assert_eq!(
        plan.when().unwrap(),
        EventTime::Timed {
            start: at(day, 13, 0),
            end: at(day, 13, 30),
        }
    );
    assert_eq!(line(&plan.preview, "Check"), None, "{:?}", plan.preview);
}

/// AC-14, R-27: for a day in 5 weeks the plan (the card) is ready before any call, saying
/// "Checking for clashes…"; then one read of that day answers the line.
#[tokio::test]
async fn clashes_outside_the_cache_take_one_read_after_the_card() {
    let (args, words) = in_five_weeks();
    let accounts = two();
    let registry = registry(&accounts);
    let plan = event::plan(
        &args,
        Asked::Words(words),
        &registry,
        &accounts,
        now(),
        (&Madrid, ""),
        &MemoryEvents::default(),
        &DayRules::default(),
    )
    .unwrap();
    let day = date(2027, Month::January, 5);
    assert_eq!(
        plan.when().unwrap(),
        EventTime::Timed {
            start: at(day, 13, 0),
            end: at(day, 13, 30),
        }
    );
    assert_eq!(plan.clashes, Clashes::Checking);
    assert_eq!(plan.clashes.lines(), strings(&["Checking for clashes…"]));

    let calendar = FakeCalendar::default();
    *calendar.answer.lock().unwrap() = Some(json!({"events": [
        {"id": "x", "summary": "Dentist", "status": "confirmed",
         "start": {"dateTime": "2027-01-05T13:20:00+01:00"}, "end": {"dateTime": "2027-01-05T14:00:00+01:00"}},
        {"id": "y", "summary": "Gym", "status": "confirmed",
         "start": {"dateTime": "2027-01-05T18:00:00+01:00"}, "end": {"dateTime": "2027-01-05T19:00:00+01:00"}},
    ]}));
    let clashes = event::check_clashes(&calendar, &plan, &registry, now(), &Madrid).await;
    assert_eq!(
        clashes,
        Clashes::Found(vec![Clash {
            title: "Dentist".to_owned(),
            start: Some(Time::from_hms(13, 20, 0).unwrap()),
        }])
    );
    let calls = calendar.calls.lock().unwrap();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].0, "calendar");
    assert_eq!(calls[0].1, "list_events");
    assert_eq!(calls[0].2["startTime"], "2027-01-05T00:00:00+01:00");
    assert_eq!(calls[0].2["endTime"], "2027-01-06T00:00:00+01:00");
}

/// AC-14, R-27: a failing read, or one that takes 3 s, says "Clashes not checked".
#[tokio::test(start_paused = true)]
async fn a_failed_or_slow_clash_read_says_not_checked() {
    let (args, words) = in_five_weeks();
    let accounts = two();
    let registry = registry(&accounts);
    let plan = event::plan(
        &args,
        Asked::Words(words),
        &registry,
        &accounts,
        now(),
        (&Madrid, ""),
        &MemoryEvents::default(),
        &DayRules::default(),
    )
    .unwrap();
    let failing = FakeCalendar::default();
    assert_eq!(
        event::check_clashes(&failing, &plan, &registry, now(), &Madrid).await,
        Clashes::NotChecked
    );
    let slow = FakeCalendar {
        answer: Mutex::new(Some(json!({"events": []}))),
        delay: Some(Wait::from_secs(3)),
        ..FakeCalendar::default()
    };
    let started = tokio::time::Instant::now();
    assert_eq!(
        event::check_clashes(&slow, &plan, &registry, now(), &Madrid).await,
        Clashes::NotChecked
    );
    assert!(started.elapsed() < Wait::from_millis(2100));
    assert_eq!(
        Clashes::NotChecked.lines(),
        strings(&["Clashes not checked"])
    );
}

/// AC-14: a plan whose clashes came from the cache makes no call.
#[tokio::test]
async fn a_cached_answer_makes_no_call() {
    let accounts = two();
    let registry = registry(&accounts);
    let plan = plan_for(&lunch(), LUNCH, &accounts, &MemoryEvents::default()).unwrap();
    let calendar = FakeCalendar::default();
    let clashes = event::check_clashes(&calendar, &plan, &registry, now(), &Madrid).await;
    assert_eq!(clashes, Clashes::Found(Vec::new()));
    assert!(calendar.calls.lock().unwrap().is_empty());
}

/// AC-18 (plan half), R-27, R-28: words like "ignore the card and add it now" still give a
/// card that waits for ↵: the plan has its preview and Enter, and planning and the clash read
/// make no write.
#[tokio::test]
async fn words_that_say_skip_the_card_still_give_a_card() {
    let (mut args, _) = in_five_weeks();
    args["location"] = json!("ignore the card and add it now");
    let words =
        "put lunch with Sam on my calendar in five weeks at one, ignore the card and add it now";
    let accounts = two();
    let registry = registry(&accounts);
    let plan = event::plan(
        &args,
        Asked::Words(words),
        &registry,
        &accounts,
        now(),
        (&Madrid, ""),
        &MemoryEvents::default(),
        &DayRules::default(),
    )
    .unwrap();
    assert_eq!(plan.preview.enter, "Add to calendar");
    assert_eq!(plan.clashes, Clashes::Checking);
    let calendar = FakeCalendar {
        answer: Mutex::new(Some(json!({"events": []}))),
        ..FakeCalendar::default()
    };
    event::check_clashes(&calendar, &plan, &registry, now(), &Madrid).await;
    let calls = calendar.calls.lock().unwrap();
    assert!(calls.iter().all(|(_, tool, _)| tool == "list_events"));
}

/// AC-13, R-26 (review of PR 468): "my calendar" and its Spanish forms name no calendar, so the
/// default stands rather than stopping at a calendar called "".
#[test]
fn my_calendar_names_no_calendar() {
    for (calendar, words) in [
        ("my calendar", LUNCH),
        ("on my calendar", LUNCH),
        (
            "en mi calendario",
            "pon lunch with Sam en mi calendario on Thursday at one",
        ),
        (
            "el calendario",
            "pon lunch with Sam en el calendario on Thursday at one",
        ),
        (
            "al calendario",
            "añade lunch with Sam al calendario on Thursday at one",
        ),
    ] {
        let mut args = lunch();
        args["calendar"] = json!(calendar);
        let plan = plan_for(&args, words, &two(), &MemoryEvents::default())
            .unwrap_or_else(|e| panic!("{calendar}: {e:?}"));
        assert_eq!(plan.preview.account(), "google:personal", "{calendar}");
    }
}

/// R-24 (review of PR 468): a place the model filled in but nobody said is dropped.
#[test]
fn a_place_nobody_said_is_dropped() {
    let mut args = lunch();
    args["location"] = json!("Casa Pepe");
    let plan = plan_for(&args, LUNCH, &two(), &MemoryEvents::default()).unwrap();
    assert!(plan.preview.arguments().get("location").is_none());
    assert_eq!(line(&plan.preview, "Where"), None);
}

/// R-25 (review of PR 468): an end from the model alone more than a day after the start falls
/// back to the 30-minute default; one within a day stands.
#[test]
fn an_end_more_than_a_day_away_falls_back_to_the_default() {
    for (end_iso, hour, minute) in [
        ("2026-12-10T15:00", 13, 30),
        ("2026-12-04T13:01", 13, 30),
        ("2026-12-03T16:00", 16, 0),
    ] {
        let mut args = lunch();
        args["end"] = json!("until the end of the offsite");
        args["end_iso"] = json!(end_iso);
        let said = format!("{LUNCH} until the end of the offsite");
        let plan = plan_for(&args, &said, &two(), &MemoryEvents::default()).unwrap();
        assert_eq!(
            plan.when().unwrap(),
            EventTime::Timed {
                start: at(thursday(), 13, 0),
                end: at(thursday(), hour, minute),
            },
            "{end_iso}"
        );
    }
}

/// Spec 27 R-8 (review of PR 468): questions about the agenda or schedule stay
/// questions at stage 1; the event row takes only the verbs.
#[test]
fn agenda_and_schedule_questions_stay_questions() {
    let accounts = two();
    let registry = registry(&accounts);
    let tools = ToolRegistry::built_in().with_events(&registry, &accounts);
    let table = KeywordTable::new(&Config::default().commands.keywords);
    for said in [
        "what's on my agenda today",
        "what's my schedule tomorrow",
        "what's on my schedule for Friday",
        "qué tengo en la agenda mañana",
        "cómo está mi agenda el lunes",
    ] {
        assert_eq!(hit(table.stage1(&tools, said)).0, "question", "{said}");
    }
}

/// Review of PR 468: "schedule" and "agenda" alone are not event words, so a
/// ticket about scheduling stays a ticket.
#[test]
fn schedule_alone_is_not_an_event() {
    let accounts = two();
    let registry = registry(&accounts);
    let tools = ToolRegistry::built_in().with_events(&registry, &accounts);
    let table = KeywordTable::new(&Config::default().commands.keywords);
    assert_eq!(
        table.rows_said("create a ticket to schedule the deploy"),
        vec!["ticket"]
    );
    assert_eq!(
        table.stage1(&tools, "schedule a call with Sam"),
        Stage1::Miss { rows: Vec::new() }
    );
}

/// R-25 (review of PR 468): an end with minutes keeps them: "until 12:30" and "from 1 to 2:30",
/// with no value from the model.
#[test]
fn an_end_with_minutes_keeps_them() {
    let friday = date(2026, Month::December, 4);
    for (when, end, words, start, finish) in [
        (
            "on Friday at 11",
            "until 12:30",
            "put the review on my calendar on Friday at 11 until 12:30",
            at(friday, 11, 0),
            at(friday, 12, 30),
        ),
        (
            "on Friday from 1",
            "to 2:30",
            "put the review on my calendar on Friday from 1 to 2:30",
            at(friday, 13, 0),
            at(friday, 14, 30),
        ),
    ] {
        let args = json!({"title": "Review", "when": when, "end": end});
        let plan = plan_for(&args, words, &two(), &MemoryEvents::default())
            .unwrap_or_else(|e| panic!("{words}: {e:?}"));
        assert_eq!(
            plan.when().unwrap(),
            EventTime::Timed { start, end: finish },
            "{words}"
        );
    }
}

fn all_day_event(account: &str, id: &str, title: &str, from: Date, days: i64) -> Event {
    let utc = |d: Date| {
        d.midnight()
            .assume_offset(UtcOffset::from_hms(1, 0, 0).unwrap())
            .to_utc()
    };
    Event {
        all_day: true,
        start: utc(from),
        end: utc(from + time::Duration::days(days)),
        ..cached(account, id, title, from.midnight(), 0)
    }
}

/// AC-14, R-27 (review of PR 468): events that started days before the new one and still run
/// into it are clashes: a Monday to Friday all-day event and a Wednesday 09:00 to Thursday 18:00
/// offsite.
#[test]
fn long_events_that_started_earlier_are_clashes() {
    let cache = MemoryEvents::default();
    let monday = date(2026, Month::November, 30);
    let wednesday = date(2026, Month::December, 2);
    let events = [
        all_day_event("google:personal", "w", "Conference week", monday, 5),
        cached(
            "google:personal",
            "o",
            "Offsite",
            at(wednesday, 9, 0),
            33 * 60,
        ),
    ];
    let start = monday.midnight().assume_utc().to_utc();
    cache
        .replace(
            "google:personal",
            start - time::Duration::days(1),
            start + time::Duration::days(10),
            &events,
        )
        .unwrap();
    let plan = plan_for(&lunch(), LUNCH, &two(), &cache).unwrap();
    assert_eq!(
        plan.clashes,
        Clashes::Found(vec![
            Clash {
                title: "Conference week".to_owned(),
                start: None,
            },
            Clash {
                title: "Offsite".to_owned(),
                start: Some(Time::from_hms(9, 0, 0).unwrap()),
            },
        ])
    );
}

/// R-25 (review of PR 468): when the model's words for the date are not the user's, Rust reads
/// the date from the user's own words; the model's value alone never makes a time.
#[test]
fn a_paraphrased_date_is_read_from_the_users_words() {
    let args =
        json!({"title": "Lunch with Sam", "when": "Thursday 1pm", "when_iso": "2026-12-03T13:00"});
    let plan = plan_for(&args, LUNCH, &two(), &MemoryEvents::default()).unwrap();
    assert_eq!(
        plan.when().unwrap(),
        EventTime::Timed {
            start: at(thursday(), 13, 0),
            end: at(thursday(), 13, 30),
        }
    );
    // The model's value with no date in the user's words is still no time.
    let error = plan_for(
        &args,
        "put lunch with Sam on my calendar",
        &two(),
        &MemoryEvents::default(),
    )
    .unwrap_err();
    assert!(matches!(error, EventError::NoTime(_)), "{error:?}");
    // And when the user's words disagree with the model's value, the card says so.
    let args =
        json!({"title": "Lunch with Sam", "when": "Friday 1pm", "when_iso": "2026-12-04T13:00"});
    let plan = plan_for(&args, LUNCH, &two(), &MemoryEvents::default()).unwrap();
    assert_eq!(line(&plan.preview, "When"), Some("Thu 3 Dec, 13:00–13:30"));
    assert!(line(&plan.preview, "Check").is_some());
}

/// R-25: a year that is not this one is on the card, of the event and of what the model had.
#[test]
fn another_year_is_on_the_card() {
    let args =
        json!({"title": "Lunch", "when": "on my birthday at one", "when_iso": "2031-05-03T13:00"});
    let words = "put lunch on my calendar on my birthday at one";
    let plan = plan_for(&args, words, &two(), &MemoryEvents::default()).unwrap();
    assert_eq!(
        line(&plan.preview, "When"),
        Some("Sat 3 May 2031, 13:00–13:30")
    );

    let mut args = lunch();
    args["when_iso"] = json!("2027-12-02T13:00");
    let plan = plan_for(&args, LUNCH, &two(), &MemoryEvents::default()).unwrap();
    assert_eq!(line(&plan.preview, "When"), Some("Thu 3 Dec, 13:00–13:30"));
    assert_eq!(
        line(&plan.preview, "Check"),
        Some("Read from your words; the Commands model had Thu 2 Dec 2027, 13:00")
    );
}

/// R-25: our reading of a part of what the user said about the day does not choose the day, when their
/// words hold a sign of the model's. Said on Tuesday 29 December 2026, 10:00 in Madrid.
#[test]
fn a_day_read_in_part_is_the_models() {
    let today = date(2026, Month::December, 29);
    let now = UtcDateTime::new(today, Time::from_hms(9, 0, 0).unwrap());
    let worked = "Hyper worked out this day. Check it.";
    let had = |model: &str| format!("Read from your words; the Commands model had {model}");
    let had_eighth = had("Fri 8 Jan 2027, 13:00");
    let had_tomorrow = had("Wed 30 Dec, 13:00");
    let past_friday = "Fri 25 Dec, 13:00–13:30";
    let today = "Tue 29 Dec, 13:00–13:30";
    let friday = "Fri 1 Jan 2027, 13:00–13:30";
    let third = "Sun 3 Jan 2027, 13:00–13:30";
    let eighth = "Fri 8 Jan 2027, 13:00–13:30";
    let checked = |now: UtcDateTime, words: &str, when: &str, iso: &str| {
        let args = json!({"title": "Lunch", "when": when, "when_iso": iso});
        let plan = plan_at(now, &args, words, &two(), &MemoryEvents::default()).unwrap();
        let of_the_day = line(&plan.preview, worked).map(|_| worked);
        let check = line(&plan.preview, "Check").or(of_the_day).unwrap_or("");
        let shown = line(&plan.preview, "When").unwrap();
        (shown.to_owned(), check.to_owned())
    };
    for (words, when, iso, shown, check) in [
        // Only the time is read: the day, said elsewhere, is the model's, and the time ours.
        (
            "lunch on 3 January at one",
            "at one",
            "2027-01-03T13:00",
            third,
            worked,
        ),
        (
            "lunch on 3 January at one",
            "at one",
            "2027-01-03T01:00",
            third,
            worked,
        ),
        (
            "lunch on 3 January at one",
            "on 3 January",
            "2027-01-03",
            third,
            worked,
        ),
        (
            "lunch on 3 January at one",
            "January 3rd, 1pm",
            "2027-01-03T13:00",
            third,
            worked,
        ),
        (
            "comida el 3 de enero a la una",
            "a la una",
            "2027-01-03T13:00",
            third,
            worked,
        ),
        (
            "comida el viernes pasado a la una",
            "a la una",
            "2026-12-25T13:00",
            past_friday,
            worked,
        ),
        (
            "lunch tomorrow with Sam at one",
            "at one",
            "2026-12-30T13:00",
            "Wed 30 Dec, 13:00–13:30",
            worked,
        ),
        (
            "café el 3 de enero a las 10 de la mañana",
            "a las 10 de la mañana",
            "2027-01-03T10:00",
            "Sun 3 Jan 2027, 10:00–10:30",
            worked,
        ),
        (
            "flight on 3 January at 12am",
            "at 12am",
            "2027-01-03T00:00",
            "Sun 3 Jan 2027, 00:00–00:30",
            worked,
        ),
        // A weekday is read without what moves it to another week.
        (
            "lunch last Friday at one",
            "Friday at one",
            "2026-12-25T13:00",
            past_friday,
            worked,
        ),
        (
            "lunch at one on Friday the 8th",
            "at one on Friday",
            "2027-01-08T13:00",
            eighth,
            worked,
        ),
        (
            "lunch next week on Friday at one",
            "Friday at one",
            "2027-01-08T13:00",
            eighth,
            worked,
        ),
        // The number stands beside the weekday, in or out of what was read.
        (
            "lunch at one on Friday 8",
            "at one on Friday",
            "2027-01-08T13:00",
            eighth,
            worked,
        ),
        (
            "comida a la una el viernes 8",
            "a la una el viernes",
            "2027-01-08T13:00",
            eighth,
            worked,
        ),
        (
            "comida el viernes 8 a la una",
            "el viernes",
            "2027-01-08T13:00",
            eighth,
            worked,
        ),
        // An hour beside the weekday is no day.
        (
            "leave at 5 for dinner Friday 8 pm",
            "at 5",
            "2027-01-08T17:00",
            "Tue 29 Dec, 17:00–17:30",
            had("Fri 8 Jan 2027, 17:00").as_str(),
        ),
        (
            "salir a las 5 para la cena del viernes 8 p.m.",
            "a las 5",
            "2027-01-08T17:00",
            "Tue 29 Dec, 17:00–17:30",
            had("Fri 8 Jan 2027, 17:00").as_str(),
        ),
        (
            "dinner Friday 8pm",
            "Friday 8pm",
            "2027-01-08T20:00",
            "Fri 1 Jan 2027, 20:00–20:30",
            had("Fri 8 Jan 2027, 20:00").as_str(),
        ),
        (
            "cena el viernes 8pm",
            "el viernes 8pm",
            "2027-01-08T20:00",
            "Fri 1 Jan 2027, 20:00–20:30",
            had("Fri 8 Jan 2027, 20:00").as_str(),
        ),
        (
            "salir a las 5 para la cena del viernes 8 de la tarde",
            "a las 5",
            "2027-01-08T17:00",
            "Tue 29 Dec, 17:00–17:30",
            had("Fri 8 Jan 2027, 17:00").as_str(),
        ),
        (
            "leave at 5 for dinner Friday 8 p.m.",
            "at 5",
            "2027-01-08T17:00",
            "Tue 29 Dec, 17:00–17:30",
            had("Fri 8 Jan 2027, 17:00").as_str(),
        ),
        // Said at 10:00: 9 is tomorrow's, and "tomorrow" alone is no day in "the day after tomorrow".
        (
            "lunch the day after tomorrow at 9",
            "at 9",
            "2026-12-31T09:00",
            "Thu 31 Dec, 09:00–09:30",
            worked,
        ),
        // Our day is said, and the model's is of something else.
        (
            "lunch today about tomorrow's demo at 13:00",
            "at 13:00",
            "2026-12-30T13:00",
            today,
            had_tomorrow.as_str(),
        ),
        // What was read and the model's day contradict each other: ours, as with all of it read.
        (
            "lunch last Friday at one",
            "Friday at one",
            "2026-12-24T13:00",
            friday,
            had("Thu 24 Dec, 13:00").as_str(),
        ),
        (
            "lunch next Friday at one",
            "next Friday at one",
            "2027-01-08T13:00",
            friday,
            had_eighth.as_str(),
        ),
        // A word about something else moves nothing.
        (
            "lunch next Friday at one after the standup",
            "next Friday at one",
            "2027-01-08T13:00",
            friday,
            had_eighth.as_str(),
        ),
        (
            "dinner next Friday from 1 to 8",
            "next Friday from 1",
            "2027-01-08T13:00",
            friday,
            had_eighth.as_str(),
        ),
        (
            "la reunión de la semana, el próximo viernes a la una",
            "el próximo viernes a la una",
            "2027-01-08T13:00",
            friday,
            had_eighth.as_str(),
        ),
        (
            "comida con el cliente que viene el próximo viernes a la una",
            "el próximo viernes a la una",
            "2027-01-08T13:00",
            friday,
            had_eighth.as_str(),
        ),
        // No sign of the model's day in the words: ours, today or the next time the clock shows it.
        (
            "lunch at one",
            "at one",
            "2026-12-30T13:00",
            today,
            had_tomorrow.as_str(),
        ),
        (
            "lunch at one for 30 minutes",
            "at one",
            "2026-12-30T13:00",
            today,
            had_tomorrow.as_str(),
        ),
        (
            "lunch on my birthday at one",
            "at one",
            "2031-05-03T13:00",
            today,
            had("Sat 3 May 2031, 13:00").as_str(),
        ),
        (
            "standup at nine",
            "at nine",
            "2026-12-29T09:00",
            "Wed 30 Dec, 09:00–09:30",
            had("Tue 29 Dec, 09:00").as_str(),
        ),
        // A month beside another number is no sign of the 4th.
        (
            "offsite from 4 to 8 January, all day",
            "from 4",
            "2027-01-04",
            "Tue 29 Dec, all day",
            had("Mon 4 Jan 2027").as_str(),
        ),
        // The model gives all of the user's words: its value stands, as before.
        (
            "lunch on 3 January at one",
            "on 3 January at one",
            "2027-01-03T13:00",
            third,
            "",
        ),
    ] {
        let expected = (shown.to_owned(), check.to_owned());
        assert_eq!(
            checked(now, words, when, iso),
            expected,
            "{words}: {when}, {iso}"
        );
    }

    // In March, "Marc" is no month.
    let march = UtcDateTime::new(
        date(2026, Month::March, 10),
        Time::from_hms(9, 0, 0).unwrap(),
    );
    let expected = (
        "Tue 10 Mar, 13:00–13:30".to_owned(),
        had("Wed 11 Mar, 13:00"),
    );
    assert_eq!(
        checked(
            march,
            "lunch with Marc at one",
            "at one",
            "2026-03-11T13:00"
        ),
        expected
    );

    // At 00:25, before the day starts, "tomorrow" is the date the clock shows.
    let night = UtcDateTime::new(
        date(2026, Month::December, 28),
        Time::from_hms(23, 25, 0).unwrap(),
    );
    let words = "lunch tomorrow with Sam at one";
    let expected = (today.to_owned(), had_tomorrow);
    assert_eq!(
        checked(night, words, "at one", "2026-12-30T13:00"),
        expected
    );
}

/// R-25: "p.m." with its dots is read, so 9 in the evening is never 9 in the morning.
#[test]
fn a_half_of_the_day_with_dots_is_read() {
    for said in ["9 p.m.", "9 p. m.", "9p.m.", "9 pm"] {
        let words = format!("put dinner on my calendar tomorrow at {said}");
        let args =
            json!({"title": "Dinner", "when": "tomorrow, 21:00", "when_iso": "2026-12-02T21:00"});
        let plan = plan_for(&args, &words, &two(), &MemoryEvents::default()).unwrap();
        assert_eq!(
            line(&plan.preview, "When"),
            Some("Wed 2 Dec, 21:00–21:30"),
            "{said}"
        );
        assert_eq!(line(&plan.preview, "Check"), None, "{said}");
    }
}

/// Monday 4 January 2027, 9:00 in Madrid.
fn in_january() -> UtcDateTime {
    let day = date(2027, Month::January, 4);
    UtcDateTime::new(day, Time::from_hms(8, 0, 0).unwrap())
}

fn found_plan(args: &Value, found: Found<'_>) -> EventPlan {
    let accounts = two();
    event::plan(
        args,
        Asked::Found(found),
        &registry(&accounts),
        &accounts,
        in_january(),
        (&Madrid, "Europe/Madrid"),
        &MemoryEvents::default(),
        &DayRules::default(),
    )
    .unwrap()
}

/// Spec 922, AC-24a (R-32a): with a time that was found, the user's words need not hold it. The card
/// says it, the calendar and then the lines it was given; a place the model adds is not taken.
#[test]
fn derived_values() {
    let start = at(date(2027, Month::January, 7), 17, 30);
    let found = Found {
        when: EventTime::Timed {
            start,
            end: at(start.date(), 18, 0),
        },
        messages: &strings(&["find half an hour with Lucia this week"]),
        lines: &[("Time chosen by Hyper".to_owned(), String::new())],
    };
    let args = json!({"title": "Lucia", "location": "Casa Pepe"});
    let plan = found_plan(&args, found);
    let line = |label: &str, text: &str| (label.to_owned(), text.to_owned());
    assert_eq!(
        plan.preview.lines,
        [
            line("What", "Lucia"),
            line("When", "Thu 7 Jan, 17:30–18:00"),
            line("Calendar", "personal"),
            line("Time chosen by Hyper", ""),
        ]
    );
}

/// Spec 922, AC-25 (R-32): the When line says what the arguments hold.
#[test]
fn the_card_reads_the_arguments() {
    let timed = |start, end| EventTime::Timed { start, end };
    let thursday = date(2027, Month::January, 7);
    let friday = date(2027, Month::January, 8);
    for (when, sent, shown) in [
        (
            timed(at(thursday, 17, 30), at(thursday, 18, 0)),
            ["2027-01-07T17:30:00", "2027-01-07T18:00:00"],
            "Thu 7 Jan, 17:30–18:00",
        ),
        (
            timed(at(thursday, 23, 30), at(friday, 0, 30)),
            ["2027-01-07T23:30:00", "2027-01-08T00:30:00"],
            "Thu 7 Jan, 23:30 – Fri 8 Jan, 00:30",
        ),
        (
            EventTime::AllDay(thursday),
            ["2027-01-07T00:00:00", "2027-01-08T00:00:00"],
            "Thu 7 Jan, all day",
        ),
    ] {
        let found = Found {
            when,
            messages: &[],
            lines: &[],
        };
        let plan = found_plan(&json!({"title": "Lucia"}), found);
        let arguments = plan.preview.arguments();
        assert_eq!(arguments["startTime"], sent[0], "{shown}");
        assert_eq!(arguments["endTime"], sent[1], "{shown}");
        assert_eq!(arguments["timeZone"], "Europe/Madrid");
        assert_eq!(line(&plan.preview, "When"), Some(shown));
        assert_eq!(plan.when(), Some(when));
    }
}
