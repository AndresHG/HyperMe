//! Spec 922 slice 7a (`specs/922-hyper-agent/spec.md`): the plan of the one change the agent may
//! prepare, from what the model asked for. Invented events and names, no network, no key; nothing here
//! writes but to a list in memory.

#[path = "common/calendars.rs"]
mod calendars;
#[path = "common/pages.rs"]
mod pages;
#[path = "common/scripted.rs"]
mod scripted;
#[path = "common/sources.rs"]
mod sources;
#[path = "common/tasks.rs"]
mod tasks_store;

use calendars::{Madrid, allowed, two};
use hyperme_core::agent::access::{Access, Source};
use hyperme_core::agent::calendar::{Account, Calendar, read_of};
use hyperme_core::agent::change::{
    self, ADD_EVENT, ADD_TODO, Around, Events, Fit, His, NoCard, Reply, Todo,
};
use hyperme_core::agent::seen::Seen;
use hyperme_core::agent::{self, Outcome, Params, run};
use hyperme_core::chat::{AnswerEvent, Message, ToolRunner};
use hyperme_core::commands::event::{self, EventError, EventPlan};
use hyperme_core::commands::task_actions::{self, Change};
use hyperme_core::config::{Connectors, ModelEntry};
use hyperme_core::connector_settings as cs;
use hyperme_core::cost::TokenPrices;
use hyperme_core::people::Mailbox;
use hyperme_core::sync::MemoryEvents;
use hyperme_core::tasks::{DayRules, TaskStore};
use pages::PagedCalendar;
use scripted::{Scripted, call};
use serde_json::{Value, json};
use sources::{Chat, access_over};
use tasks_store::MemoryTaskStore;
use time::macros::{date, datetime};
use time::{Date, PrimitiveDateTime, UtcDateTime};

/// Monday 4 January 2027, 9:00 in Madrid.
fn now() -> UtcDateTime {
    datetime!(2027-01-04 08:00 UTC).to_utc()
}

/// What the user wrote in a chat, the message being answered last.
fn wrote(messages: &[&str]) -> His {
    let questions = messages.iter().map(|m| (*m).to_owned()).collect();
    His::new(messages[messages.len() - 1], questions)
}

fn todo_at(now: UtcDateTime, his: &His, seen: &Seen, arguments: &Value) -> Result<Todo, NoCard> {
    let around = Around {
        his,
        seen,
        now,
        zone: &Madrid,
        rules: &DayRules::default(),
    };
    change::todo(arguments, &around)
}

fn event(his: &His, arguments: &Value) -> Result<EventPlan, NoCard> {
    event_in(&two(), his, arguments)
}

fn event_in(connectors: &Connectors, his: &His, arguments: &Value) -> Result<EventPlan, NoCard> {
    event_of(connectors, &Seen::default(), his, arguments)
}

fn event_of(
    connectors: &Connectors,
    seen: &Seen,
    his: &His,
    arguments: &Value,
) -> Result<EventPlan, NoCard> {
    let around = Around {
        his,
        seen,
        now: now(),
        zone: &Madrid,
        rules: &DayRules::default(),
    };
    change::event(
        arguments,
        &around,
        &Events {
            registry: &cs::registry(None, connectors).unwrap(),
            connectors,
            time_zone: "Europe/Madrid",
            cache: &MemoryEvents::default(),
        },
    )
}

/// What a read of the personal calendar found: "Car check-up", as `e1`.
async fn car_check_up() -> Seen {
    found(json!({
        "id": "car", "summary": "Car check-up", "status": "confirmed",
        "start": {"dateTime": "2027-01-12T10:00:00+01:00"},
        "end": {"dateTime": "2027-01-12T11:00:00+01:00"},
    }))
    .await
}

/// What a read of the personal calendar found: `event`, as `e1`.
async fn found(event: Value) -> Seen {
    let registry = cs::registry(None, &Connectors::default()).unwrap();
    let google = registry.get("google").unwrap();
    let (pull, tool) = read_of(google).unwrap();
    let seen = Seen::default();
    let calendar = Calendar {
        pull,
        tool,
        accounts: vec![Account {
            id: "google:personal".to_owned(),
            label: "personal".to_owned(),
            caller: Some(PagedCalendar::new(vec![vec![event]])),
        }],
        now: now(),
        today: date!(2027 - 01 - 04),
        zone: &Madrid,
        step: &|_| {},
        seen: &seen,
    };
    let sources: [&dyn Source; 1] = [&calendar];
    let chat = Chat::default();
    let access = access_over(google, &sources, &chat, "car", Vec::new());
    let days = json!({"from": "2027-01-04", "to": "2027-01-31"});
    let read = access.run("read_calendar", &days).await.unwrap();
    assert!(read.contains("[e1]"), "{read}");
    drop(access);
    drop(calendar);
    seen
}

/// The day the to-do is on once it is saved, and when it comes back. Undo takes both away.
async fn saved(todo: Todo) -> (Option<Date>, Option<PrimitiveDateTime>) {
    let store = MemoryTaskStore::default();
    let (today, rules) = (date!(2027 - 01 - 04), DayRules::default());
    let applied = task_actions::apply(todo.plan, &store, 0, today, &Madrid, &rules)
        .await
        .unwrap();
    let task = store.open().await.unwrap().remove(0);
    task_actions::undo(applied.undo, &store).await.unwrap();
    assert!(store.open().await.unwrap().is_empty());
    (task.day, task.remind.map(|at| at.local_in(&Madrid)))
}

fn line(label: &str, text: &str) -> (String, String) {
    (label.to_owned(), text.to_owned())
}

/// The labels of a card's lines.
fn labels(lines: &[(String, String)]) -> Vec<&str> {
    lines.iter().map(|(label, _)| label.as_str()).collect()
}

/// AC-24a (R-32a): a to-do for a day that was found says the day and what it came from. A time before
/// the day starts, at 04:00, is on the list of the day before, as any to-do's; and a request made in
/// those hours reads "tomorrow" as the to-dos do.
#[tokio::test]
async fn a_todo_from_a_found_day() {
    let seen = car_check_up().await;
    let his = wrote(&["See when the car's check-up is and add it to my list the day before"]);
    let source = line(
        "Hyper took the day from",
        "\"Car check-up\", Tue 12 Jan, 10:00 (personal)",
    );

    let asked = json!({"title": "car's check-up", "day": "2027-01-11", "from": "e1"});
    let todo = todo_at(now(), &his, &seen, &asked).unwrap();
    let Change::Add(tasks) = &todo.plan.change else {
        panic!("{todo:?}");
    };
    assert_eq!(tasks.len(), 1);
    assert_eq!(tasks[0].title, "Car's check-up");
    assert_eq!(todo.lines, [line("When", "Mon 11 Jan"), source.clone()]);
    assert_eq!(saved(todo).await, (Some(date!(2027 - 01 - 11)), None));

    let asked = json!({"title": "check-up", "day": "2027-01-12", "time": "02:00", "from": "e1"});
    let todo = todo_at(now(), &his, &seen, &asked).unwrap();
    let hyper = line("Time chosen by Hyper", "");
    assert_eq!(
        todo.lines,
        [line("When", "Tue 12 Jan, 02:00"), source, hyper]
    );
    assert_eq!(saved(todo).await, (Some(date!(2027 - 01 - 11)), None));

    // At 01:25 of Monday the 4th "tomorrow" is that same Monday, so nothing differs.
    let night = datetime!(2027-01-04 00:25 UTC).to_utc();
    let his = wrote(&["add the check-up tomorrow at five"]);
    let asked = json!({"title": "check-up", "day": "2027-01-04", "time": "17:00", "from": "e1"});
    let todo = todo_at(night, &his, &seen, &asked).unwrap();
    assert_eq!(labels(&todo.lines), ["When", "Hyper took the day from"]);
}

/// AC-24a (R-32a): a day whose mark names nothing that was read, or that has none, is not said to come
/// from anywhere.
#[tokio::test]
async fn a_made_up_mark_is_no_source() {
    let seen = car_check_up().await;
    let his = wrote(&["add the check-up"]);
    for from in [json!("e2"), json!("e0"), json!("the calendar"), Value::Null] {
        let mut asked = json!({"title": "check-up", "day": "2027-01-11"});
        if !from.is_null() {
            asked["from"] = from.clone();
        }
        let todo = todo_at(now(), &his, &seen, &asked).unwrap();
        let expected = [line("When", "Mon 11 Jan"), line("Time chosen by Hyper", "")];
        assert_eq!(todo.lines, expected, "{from}");
    }
}

/// AC-24a (R-32a): a day the user said is not Hyper's, with no time or with "from 5" for one, nor is a time
/// they said with no day, on the day it comes next; on another day it is. The day and
/// the time they said show when the to-do has none, and "from 2 clients" is no time they said.
#[test]
fn what_he_said_is_never_hypers() {
    let you_said = line("You said", "Tue 5 Jan, 17:00");
    for (his, asked, lines) in [
        (
            "remind me on Thursday to call Nora",
            json!({"title": "call Nora", "day": "2027-01-07"}),
            vec![line("When", "Thu 7 Jan")],
        ),
        (
            "remind me tomorrow from 5 to call Nora",
            json!({"title": "call Nora", "day": "2027-01-05", "time": "17:00"}),
            vec![line("When", "Tue 5 Jan, 17:00")],
        ),
        (
            "remind me tomorrow at five to call Nora",
            json!({"title": "call Nora"}),
            vec![you_said],
        ),
        (
            "remind me tomorrow at 9 p.m. to call Nora",
            json!({"title": "call Nora", "day": "2027-01-05", "time": "21:00"}),
            vec![line("When", "Tue 5 Jan, 21:00")],
        ),
        (
            "remind me tomorrow night at 9 to call Nora",
            json!({"title": "call Nora", "day": "2027-01-05", "time": "21:00"}),
            vec![line("When", "Tue 5 Jan, 21:00")],
        ),
        (
            "remind me tonight at 8 to call Nora",
            json!({"title": "call Nora", "day": "2027-01-04", "time": "20:00"}),
            vec![line("When", "Mon 4 Jan, 20:00")],
        ),
        (
            "remind me at five to call Nora",
            json!({"title": "call Nora", "day": "2027-01-04", "time": "17:00"}),
            vec![line("When", "Mon 4 Jan, 17:00")],
        ),
        (
            "remind me at five to call Nora",
            json!({"title": "call Nora", "day": "2027-01-05", "time": "17:00"}),
            vec![
                line("When", "Tue 5 Jan, 17:00"),
                line("Time chosen by Hyper", ""),
            ],
        ),
        (
            "remind me tomorrow of the mail from 2 clients",
            json!({"title": "the mail from 2 clients", "day": "2027-01-05"}),
            vec![line("When", "Tue 5 Jan")],
        ),
        (
            "remind me to call Nora",
            json!({"title": "call Nora"}),
            Vec::new(),
        ),
    ] {
        let todo = todo_at(now(), &wrote(&[his]), &Seen::default(), &asked).unwrap();
        let mut lines = lines;
        lines.push(line("No reminder set", ""));
        assert_eq!(todo.lines, lines, "{his}");
    }
}

/// AC-24a (R-32a): the card says the reminder that is saved, and to check it, whatever the user said: an hour
/// the model left out or changed is never lost in silence. Asked for and not given, in any message, the card
/// says that none is set.
#[tokio::test]
async fn a_reminder_is_what_the_card_says() {
    let seen = car_check_up().await;
    let took = || {
        let item = "\"Car check-up\", Tue 12 Jan, 10:00 (personal)";
        line("Hyper took the day from", item)
    };
    let set = |text: &str| line("Reminder", text);
    let check = || line("Hyper worked out when. Check it.", "");
    let none = || line("No reminder set", "");
    let when = || line("When", "Mon 11 Jan");
    for (his, asked, lines) in [
        (
            "see when the check-up is and remind me the day before at 9",
            json!({"remind": "2027-01-11T09:00", "from": "e1"}),
            vec![set("Mon 11, 09:00"), took(), check()],
        ),
        // The hour left out: the usual one.
        (
            "recuérdame el check-up la noche antes a las 9",
            json!({"remind": "2027-01-11", "from": "e1"}),
            vec![set("Mon 11, 09:00"), took(), check()],
        ),
        (
            "remind me tomorrow from 5 of the check-up",
            json!({"remind": "2027-01-05"}),
            vec![set("Tue 5, 09:00"), check()],
        ),
        // Its own day is when it is due, and the reminder does not move it.
        (
            "the check-up is on the 11th, remind me tomorrow at 5",
            json!({"day": "2027-01-11", "remind": "2027-01-05T17:00"}),
            vec![when(), set("Tue 5, 17:00"), check()],
        ),
        (
            "remind me of the check-up the day before",
            json!({"day": "2027-01-11", "from": "e1"}),
            vec![when(), took(), none()],
        ),
        (
            "mira cuándo es el check-up y me lo recuerdas el día antes",
            json!({"day": "2027-01-11", "from": "e1"}),
            vec![when(), took(), none()],
        ),
        (
            "¿puedes recordarme el check-up el día antes?",
            json!({"day": "2027-01-11", "from": "e1"}),
            vec![when(), took(), none()],
        ),
        (
            "don't let me forget the check-up the day before",
            json!({"day": "2027-01-11", "from": "e1"}),
            vec![when(), took(), none()],
        ),
        (
            "add the check-up the day before",
            json!({"day": "2027-01-11", "from": "e1"}),
            vec![when(), took()],
        ),
    ] {
        let mut asked = asked;
        asked["title"] = json!("check-up");
        let todo = todo_at(now(), &wrote(&[his]), &seen, &asked).unwrap();
        assert_eq!(todo.lines, lines, "{his}");
        if let (Some(_), Some(day)) = (asked.get("remind"), asked.get("day")) {
            let Change::Add(tasks) = &todo.plan.change else {
                panic!("{todo:?}");
            };
            assert_eq!(
                tasks[0].due.unwrap().date.to_string(),
                day.as_str().unwrap()
            );
        }
        let kept = saved(todo).await.1.map(|at| at.to_string());
        let day = asked["remind"].as_str().map(|at| &at[..10]);
        assert_eq!(kept.as_deref().map(|at| &at[..10]), day, "{his}");
    }

    let earlier = wrote(&["remind me of it", "call it check-up"]);
    let todo = todo_at(now(), &earlier, &seen, &json!({"title": "check-up"})).unwrap();
    assert_eq!(todo.lines, [none()]);

    for over in ["2027-01-04", "2027-01-04T08:00"] {
        let asked = json!({"title": "check-up", "remind": over});
        let todo = todo_at(now(), &earlier, &seen, &asked);
        assert_eq!(todo, Err(NoCard::Over), "{over}");
    }
}

/// AC-24a (R-32a): the card says what Hyper chose of an event: an end that is neither the usual one nor in
/// the user's words, and an hour that is in neither the item the day came from nor those words. No event
/// lasts more than a day, as with the user's own command.
#[tokio::test]
async fn what_hyper_chose_of_an_event_is_marked() {
    let seen = car_check_up().await;
    let (took, hour, end) = (
        "Hyper took the day from",
        "Time chosen by Hyper",
        "End chosen by Hyper",
    );
    let one = "lunch with Lucía tomorrow at one";
    for (his, start, until, from, marks) in [
        (one, "2027-01-05T13:00", "2027-01-05T16:45", "", &[end][..]),
        (one, "2027-01-05T13:00", "2027-01-05T13:30", "", &[]),
        (one, "2027-01-05T13:00", "2027-01-06T13:00", "", &[end]),
        (
            "lunch with Lucía tomorrow at one for two hours",
            "2027-01-05T13:00",
            "2027-01-05T15:00",
            "",
            &[],
        ),
        (
            "lunch with Lucía tomorrow at one until three",
            "2027-01-05T13:00",
            "2027-01-05T15:00",
            "",
            &[],
        ),
        (
            "lunch with Lucía at the car check-up",
            "2027-01-12T10:00",
            "2027-01-12T10:30",
            "e1",
            &[took],
        ),
        (
            "lunch with Lucía the day of the car check-up",
            "2027-01-12T17:30",
            "2027-01-12T18:00",
            "e1",
            &[took, hour],
        ),
        (
            "lunch with Lucía the day of the car check-up at five",
            "2027-01-12T17:00",
            "2027-01-12T17:30",
            "e1",
            &[took],
        ),
    ] {
        let mut asked = json!({"title": "Lucía", "start": start, "end": until});
        if !from.is_empty() {
            asked["from"] = json!(from);
        }
        let plan = event_of(&two(), &seen, &wrote(&[his]), &asked).unwrap();
        let mut expected = vec!["What", "When", "Calendar"];
        expected.extend(marks);
        expected.push("Guests");
        assert_eq!(labels(&plan.preview.lines), expected, "{his}, {until}");
    }
    let evening = "cena con Lucía mañana a las nueve de la noche hasta las once";
    let (first, later) = (
        "lunch with Lucía tomorrow at one for two hours",
        "make it at six",
    );
    for (messages, start, until, marked) in [
        (
            &["Lucía tomorrow 8pm until 10"][..],
            "20:00",
            "22:00",
            false,
        ),
        (&["Lucía tomorrow 8pm until 10"], "20:00", "23:00", true),
        (&[evening], "21:00", "23:00", false),
        (&["Lucía mañana de 9 a las 11"], "09:00", "11:00", false),
        (&["Lucía tomorrow 1pm 3pm"], "13:00", "15:00", false),
        (
            &["lunch with Lucía tomorrow at one for 4 people"],
            "13:00",
            "16:00",
            true,
        ),
        (
            &["comida con Lucía mañana a la una con las dos hermanas"],
            "13:00",
            "14:00",
            true,
        ),
        (
            &["lunch with Lucía tomorrow at one, one hour"],
            "13:00",
            "14:00",
            false,
        ),
        (
            &["comida con Lucía mañana a la una, una hora"],
            "13:00",
            "14:00",
            false,
        ),
        (&[first, later], "18:00", "20:00", false),
        (&[first, later], "18:00", "21:00", true),
    ] {
        let day = |hour: &str| format!("2027-01-05T{hour}");
        let asked = json!({"title": "Lucía", "start": day(start), "end": day(until)});
        let plan = event(&wrote(messages), &asked).unwrap();
        let found = labels(&plan.preview.lines).contains(&end);
        assert_eq!(found, marked, "{messages:?}, {until}");
    }
    let long = json!({"title": "Lucía", "start": "2027-01-05T13:00", "end": "2027-01-06T13:01"});
    let said = "That lasts more than a day. Give me another end.";
    let refused = event(&wrote(&[one]), &long);
    assert_eq!(refused, Err(NoCard::Ask(said.to_owned())));
}

/// AC-24a (R-32a): "make it at six" keeps the calendar named before. "You said" is for a message that
/// holds a day and a time of its own, when they are not the ones on the card; when they are, nobody
/// but the user chose them.
#[test]
fn a_follow_up_keeps_the_calendar_and_no_false_you_said() {
    let first = "put half an hour with Lucia in my work calendar tomorrow at five";
    let follow_up = [first, "make it at six"];
    let hyper = "Time chosen by Hyper";
    for (messages, start, source, said) in [
        (&follow_up[..1], "2027-01-05T17:00", &[][..], None),
        (
            &follow_up[..1],
            "2027-01-05T17:30",
            &[hyper, "You said"][..],
            Some("Tue 5 Jan, 17:00"),
        ),
        (&follow_up[..], "2027-01-05T18:00", &[hyper][..], None),
    ] {
        let asked = json!({"title": "Lucia", "start": start, "calendar": "work"});
        let plan = event(&wrote(messages), &asked).unwrap();
        assert_eq!(plan.preview.account(), "google:work", "{start}");
        let mut expected = vec!["What", "When", "Calendar"];
        expected.extend(source);
        expected.push("Guests");
        assert_eq!(labels(&plan.preview.lines), expected, "{start}");
        if let Some(said) = said {
            assert!(plan.preview.lines.contains(&line("You said", said)));
        }
    }
}

/// AC-24a (R-32a): with the hour the user said taken, the event is in the gap the model gives after it, said
/// to be Hyper's choice, and the hour they said is beside it. That the hour is taken is only what was read:
/// the card's lines do not depend on it.
#[tokio::test]
async fn a_gap_after_a_taken_hour_shows_the_hour_he_said() {
    let seen = found(json!({
        "id": "dentist", "summary": "Dentist", "status": "confirmed",
        "start": {"dateTime": "2027-01-05T17:00:00+01:00"},
        "end": {"dateTime": "2027-01-05T17:45:00+01:00"},
    }))
    .await;
    let his = wrote(&["with Lucía tomorrow at five, or the first gap after it"]);
    let asked = json!({"title": "Lucía", "start": "2027-01-05T17:45"});
    let plan = event_of(&two(), &seen, &his, &asked).unwrap();
    assert_eq!(
        plan.preview.lines,
        [
            line("What", "Lucía"),
            line("When", "Tue 5 Jan, 17:45–18:15"),
            line("Calendar", "personal"),
            line("Time chosen by Hyper", ""),
            line("You said", "Tue 5 Jan, 17:00"),
            line("Guests", "none, nobody is invited"),
        ]
    );
}

/// AC-24a, R-26 of spec 232: the calendar the model gives counts when the user named it in any message of
/// the chat, whatever else a later one holds. One they did not name is the model's own, and the default
/// stands. One nobody has is said as they wrote it.
#[test]
fn only_a_calendar_he_named_counts() {
    let asked = |calendar: &str| json!({"title": "Lunch", "start": "2027-01-07T13:00", "calendar": calendar});
    for (messages, model) in [
        (
            ["lunch in my personal calendar", "make it after work"],
            "personal",
        ),
        (["lunch with Sam", "make it at one"], "work"),
    ] {
        let plan = event(&wrote(&messages), &asked(model)).unwrap();
        assert_eq!(plan.preview.account(), "google:personal", "{messages:?}");
    }
    assert_eq!(
        event(
            &wrote(&["lunch in my Team calendar"]),
            &asked("t\u{e9}am \u{2813}")
        ),
        Err(NoCard::Event(EventError::UnknownCalendar(
            "Team".to_owned()
        )))
    );
    // A small word that is a part of the name stays in it.
    let mut connectors = two();
    let more = ["on-call", "my-work"].map(allowed);
    connectors.accounts.extend(more);
    for (message, label) in [
        ("lunch in my on-call calendar", "on-call"),
        ("lunch in the my-work calendar", "my-work"),
    ] {
        let plan = event_in(&connectors, &wrote(&[message]), &asked(label)).unwrap();
        assert_eq!(plan.preview.label(), label);
    }
}

/// AC-28 (R-35): an event may be proposed only where the user's own command could add one: an account is on
/// that may write, and its tool asks first.
#[test]
fn an_event_is_offered_only_where_one_could_be_added() {
    let may = |connectors: &Connectors| {
        event::may_add(&cs::registry(None, connectors).unwrap(), connectors)
    };
    assert!(may(&two()));
    assert!(!may(&Connectors::default()));
    let changed = |change: &dyn Fn(&mut Connectors)| {
        let mut connectors = calendars::connectors(vec![allowed("personal")]);
        change(&mut connectors);
        may(&connectors)
    };
    assert!(changed(&|_| {}));
    assert!(!changed(&|c| c.accounts[0].enabled = false));
    assert!(!changed(
        &|c| c.accounts[0].granted_scopes = Some(calendars::strings(&calendars::READ))
    ));
    for list in ["read", "off"] {
        assert!(!changed(&|c| {
            let lists = c.tools.entry("google".to_owned()).or_default();
            let list = if list == "read" {
                &mut lists.read
            } else {
                &mut lists.off
            };
            list.push("create_event".to_owned());
        }));
    }
}

/// AC-24 (R-32a): an event that is over is no change to confirm; one under way is.
#[test]
fn an_event_that_is_over_has_no_card() {
    let his = wrote(&["Lunch"]);
    for (start, over) in [("2027-01-04T08:30", true), ("2027-01-04T08:31", false)] {
        let plan = event(&his, &json!({"title": "Lunch", "start": start}));
        assert_eq!(plan == Err(NoCard::Over), over, "{start}");
    }
    let today = json!({"title": "Lunch", "start": "2027-01-04", "all_day": true});
    assert!(event(&his, &today).is_ok());
}

/// The reads of a request in a chat with `messages`, of which none is open.
fn access<'a>(
    google: &'a hyperme_core::registry::Connector,
    chat: &'a Chat,
    messages: &[&str],
) -> Access<'a> {
    let (his, before) = messages.split_last().unwrap();
    let before = before.iter().map(|m| (*m).to_owned());
    chat.questions.lock().unwrap().extend(before);
    access_over(google, &[], chat, his, Vec::new())
}

/// AC-29 (R-32a): the words of a title are the user's own, of any message of the chat, in their spelling.
/// Accents, case, a row of marks and what no one sees could carry what was read, so none of the model's is
/// kept, but a capital first, one mark after a word and an opening one before the next.
#[test]
fn a_title_holds_only_his_words() {
    let registry = cs::registry(None, &Connectors::default()).unwrap();
    let chat = Chat::default();
    let messages = [
        "half an hour with Lucía *soon*",
        "call Nora & Sam from 8 about Nora\u{2019}s car",
    ];
    let access = access(registry.get("google").unwrap(), &chat, &messages);
    for (title, written) in [
        ("Lucía", Some("Lucía")),
        (
            "call LUCIA (half an hour), soon?",
            Some("call Lucía (half an hour) soon?"),
        ),
        (
            "\u{c7}\u{e0}\u{13e}\u{142} \u{143}\u{f6}r\u{e5}",
            Some("Call Nora"),
        ),
        ("cALL nORA", Some("call Nora")),
        ("Nora & Sam *", Some("Nora & Sam")),
        ("Nora & & & Sam", Some("Nora & Sam")),
        ("Lucía\n.-.. ..- / -.-. soon", Some("Lucía soon")),
        ("Lucía.-..-soon", Some("Lucía soon")),
        ("Lucía...,,, ((soon", Some("Lucía. (soon")),
        ("Lucía, &: ):.Sam", Some("Lucía, Sam")),
        ("call from:>=8", Some("call from 8")),
        ("Nora's car", Some("Nora\u{2019}s car")),
        ("Lucía \u{2813}\u{2815} \u{1f1ea}\u{1f1f8} #", Some("Lucía")),
        ("so\u{202e}on", Some("soon")),
        ("so\u{301}on so\u{5b0}on", Some("soon soon")),
        ("Meeting with Lucía", None),
        ("Lucía 5", None),
        ("\u{2014}", None),
        ("-", None),
        ("", None),
    ] {
        let fit = written.map_or(Fit::Title, |_| Fit::Fits);
        let todo = json!({ "title": title });
        assert_eq!(access.fit(ADD_TODO, &todo), fit, "{title:?}");
        let asked = json!({"title": title, "start": "2027-01-07T17:30"});
        assert_eq!(access.fit(ADD_EVENT, &asked), fit, "{title:?}");
        let plan = event(access.his(), &asked).ok();
        let sent = plan
            .as_ref()
            .map(|plan| &plan.preview.arguments()["summary"]);
        assert_eq!(sent.and_then(Value::as_str), written, "{title:?}");
    }

    // What the card shows and what is written are one text: one line, 120 characters at most.
    let his = wrote(&["Lunch"]);
    let long = json!({"title": "Lunch\n".repeat(30), "start": "2027-01-07T13:00"});
    let plan = event(&his, &long).unwrap();
    let title = ["Lunch"; 20].join(" ");
    assert_eq!(plan.preview.arguments()["summary"], title);
    assert_eq!(plan.preview.lines[0], line("What", &title));
    // The space between two words is one of them.
    let first = "x".repeat(59);
    for (second, whole) in [(60, true), (61, false)] {
        let both = format!("{first} {}", "y".repeat(second));
        let asked = json!({"title": both, "start": "2027-01-07T13:00"});
        let plan = event(&wrote(&[&both]), &asked).unwrap();
        let title = if whole { &both } else { &first };
        assert_eq!(plan.preview.arguments()["summary"], **title, "{second}");
    }
}

/// AC-24a (R-32a): a day or a time that cannot be read, or an end that is not after its start, is no change
/// the user could confirm.
#[test]
fn a_time_that_makes_no_sense_is_no_change() {
    let his = wrote(&["Lunch"]);
    for arguments in [
        json!({"title": "Lunch", "start": "2027-01-07T13:00", "end": "2027-01-07T12:00"}),
        json!({"title": "Lunch", "start": "2027-01-07T13:00", "end": "2027-01-07T13:00"}),
        json!({"title": "Lunch", "start": "2027-01-07"}),
        json!({"title": "Lunch", "start": "2027-02-30T13:00"}),
        json!({"title": "Lunch", "start": "2027-01-07", "end": "2027-01-09", "all_day": true}),
    ] {
        assert_eq!(
            event(&his, &arguments),
            Err(NoCard::Unreadable),
            "{arguments}"
        );
    }
    for asked in [
        json!({"title": "Lunch", "time": "13:00"}),
        json!({"title": "Lunch", "remind": "2027-02-30T13:00"}),
    ] {
        let todo = todo_at(now(), &his, &Seen::default(), &asked);
        assert_eq!(todo, Err(NoCard::Unreadable), "{asked}");
    }
}

/// AC-24a (R-32a): the day of a to-do with no reminder is when to do it, and not a date it is due.
#[test]
fn a_day_with_no_reminder_is_no_due_date() {
    let asked = json!({"title": "Lunch", "day": "2027-01-07"});
    let todo = todo_at(now(), &wrote(&["Lunch"]), &Seen::default(), &asked).unwrap();
    let Change::Add(tasks) = &todo.plan.change else {
        panic!("{todo:?}");
    };
    assert_eq!(
        (tasks[0].day, tasks[0].due),
        (Some(date!(2027 - 01 - 07)), None)
    );
}

/// AC-16 (R-22): what a change is made from may reach a log, and then it holds nothing that the user wrote, nor who
/// they answer.
#[test]
fn a_log_holds_no_word_of_the_user() {
    let his = wrote(&["Tell Nora the harbour plan"]);
    let connectors = Connectors::default();
    let around = Around {
        his: &his,
        seen: &Seen::default(),
        now: now(),
        zone: &Madrid,
        rules: &DayRules::default(),
    };
    let events = Events {
        registry: &cs::registry(None, &connectors).unwrap(),
        connectors: &connectors,
        time_zone: "Europe/Madrid",
        cache: &MemoryEvents::default(),
    };
    let reply = Reply {
        account: "google:work".to_owned(),
        thread: "thread-1".to_owned(),
        messages: vec!["Tell Nora the harbour plan".to_owned()],
        sender: Mailbox {
            address: Some("nora@example.com".to_owned()),
            name: Some("Nora Vidal".to_owned()),
        },
    };
    assert_eq!(format!("{his:?}"), "His { messages: 1, .. }");
    assert_eq!(
        format!("{around:?}"),
        "Around { his: His { messages: 1, .. }, .. }"
    );
    assert_eq!(format!("{events:?}"), "Events { .. }");
    assert_eq!(
        format!("{reply:?}"),
        "Reply { account: \"google:work\", .. }"
    );
}

/// The agent's limits, for a model that costs 1 USD a million tokens in and 5 out.
fn params() -> Params {
    let prices = TokenPrices::of(&ModelEntry {
        price_input_per_million_usd: Some(1.0),
        price_output_per_million_usd: Some(5.0),
        ..ModelEntry::default()
    });
    Params::agent(prices.unwrap())
}

/// The changes that `model` asks for when it answers `text`.
async fn changes(model: &Scripted, text: &str, params: Params) -> Vec<agent::Change> {
    let registry = cs::registry(None, &Connectors::default()).unwrap();
    let tools = change::tools().unwrap();
    let offered: Vec<_> = tools.iter().collect();
    let chat = Chat::default();
    let access = access(registry.get("google").unwrap(), &chat, &[text]);
    let messages = vec![Message::User(text.to_owned())];
    let outcome = run(model, messages, &offered, params, &access, |_| {}).await;
    let Outcome::Changes { changes, .. } = outcome else {
        panic!("{outcome:?}");
    };
    changes
}

/// AC-29 (R-32a): a title with words the user did not write goes back to the model once. The second
/// time the change comes back as it is, and there is no card: Hyper asks for the name.
#[tokio::test]
async fn a_title_goes_back_once() {
    let text = "find half an hour with Lucia this week";
    let add = |title: &str| {
        let arguments = json!({"title": title, "start": "2027-01-07T17:30"});
        call(ADD_EVENT, arguments)
    };
    for second in ["Lucia", "Meeting about the salary"] {
        let model = Scripted::new(vec![add("Meeting with Lucia"), add(second)]);
        let changes = changes(&model, text, params()).await;
        let sent = model.sent();
        assert_eq!(sent.len(), 2);
        assert!(sent[1].contains("words the user did not write"), "{sent:?}");
        assert_eq!(changes[0].arguments["title"], second);

        let plan = event(&wrote(&[text]), &changes[0].arguments);
        if second == "Lucia" {
            assert_eq!(plan.unwrap().preview.arguments()["summary"], "Lucia");
        } else {
            let question = "What shall I call it? I have this: Thu 7 Jan, 17:30.";
            assert_eq!(plan, Err(NoCard::Ask(question.to_owned())));
        }
    }
}

/// AC-29 (R-32a): a title that comes when no round with tools is left, by their number or by the cost,
/// does not go back: Hyper asks for the name with the day and the time found.
#[tokio::test]
async fn a_title_with_no_round_left_is_asked_for() {
    let text = "find half an hour with Lucia this week";
    for (rounds, tokens_in) in [(2, 1_000), (params().rounds, 1_000_000)] {
        let arguments = json!({"title": "Meeting with Lucia", "start": "2027-01-07T17:30"});
        let mut reply = call(ADD_EVENT, arguments);
        reply.push(AnswerEvent::Usage {
            tokens_in,
            tokens_out: 10,
        });
        let model = Scripted::new(vec![reply]);
        let params = Params { rounds, ..params() };
        let changes = changes(&model, text, params).await;
        assert_eq!(model.sent().len(), 1);
        let question = "What shall I call it? I have this: Thu 7 Jan, 17:30.";
        assert_eq!(
            event(&wrote(&[text]), &changes[0].arguments),
            Err(NoCard::Ask(question.to_owned()))
        );
    }
}
