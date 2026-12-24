//! "Hyper, remember …" (spec 12, AC-12 and AC-14, the parts that need no index and no app).

use hyperme_core::commands::tools::ToolRegistry;
use hyperme_core::knowledge::fact::{Fact, FactKind};
use hyperme_core::knowledge::page::Kind;
use hyperme_core::knowledge::remember::{NAME, Told};
use hyperme_core::tasks::DayRules;
use serde_json::{Value, json};
use time::macros::datetime;

/// The tool's answer checked against its schema and read, as the app does. Said on a Thursday.
#[track_caller]
fn told_of(heard: &str, arguments: Value) -> Option<Told> {
    let tools = ToolRegistry::built_in().with_remember();
    assert!(tools.get(NAME).unwrap().accepts(&arguments), "{arguments}");
    let now = datetime!(2026-12-24 10:00);
    Told::read(&arguments, heard, now, &DayRules::default())
}

fn told(arguments: Value) -> Option<Told> {
    told_of("", arguments)
}

/// AC-12, R-24: the one answer gives whom, the words, the kind, the date and the search words.
#[test]
fn one_answer_is_a_fact() {
    let answer = json!({
        "sentence": " prefers a call\n to email ", "about": "Alex", "kind": "preference",
        "sensitive": false, "search": ["llamada", " "], "date": "ayer", "date_iso": "2026-12-23",
        "names": ["Acme", " "],
    });
    let read = told_of("Alex prefiere desde ayer una llamada", answer).unwrap();
    assert_eq!(read.names, ["Acme"]);
    assert_eq!(read.about.as_deref(), Some("Alex"));
    assert_eq!(
        read.fact.line(),
        "- prefers a call to email, ayer #preference (2026-12-23) · told"
    );
    let detail = read.detail(
        "f0q7r4c9ze",
        "Hyper, recuerda que Alex prefiere una llamada",
        Vec::new(),
    );
    assert_eq!(
        (detail.fact.as_str(), detail.search),
        ("f0q7r4c9ze", vec!["llamada".to_owned()])
    );
    assert_eq!(detail.said, "Hyper, recuerda que Alex prefiere una llamada");
}

/// AC-14, R-25, R-26: with nobody named a card asks; without its mark the fact is private; without
/// a date it is today's; with no words there is nothing to save.
#[test]
fn what_the_model_left_out() {
    let read = told(json!({"sentence": "is away", "about": " "})).unwrap();
    assert_eq!(read.about, None);
    assert_eq!(read.fact.line(), "- is away (2026-12-24) · told #private");
    assert_eq!(told(json!({"sentence": " . "})), None);
    let tools = ToolRegistry::built_in().with_remember();
    let tool = tools.get(NAME).unwrap();
    for wrong in [
        json!({}),
        json!({"sentence": "x", "kind": "gossip"}),
        json!({"sentence": "x", "date_iso": "tomorrow"}),
        json!({"sentence": "x", "page": "people/Alex.md"}),
        json!({"sentence": "x", "due": "in 2027", "due_iso": "2027"}),
    ] {
        assert!(!tool.accepts(&wrong), "{wrong}");
    }
}

/// Every kind the model is offered is one a line can have.
#[test]
fn each_kind_is_read_back() {
    let tools = ToolRegistry::built_in().with_remember();
    let kinds = tools.get(NAME).unwrap().schema["properties"]["kind"]["enum"].clone();
    let kinds: Vec<FactKind> = serde_json::from_value(kinds).unwrap();
    assert_eq!(kinds.len(), 10);
    for kind in kinds {
        let fact = Fact {
            words: "x".into(),
            kind: Some(kind),
            ..Fact::default()
        };
        assert_eq!(Fact::read(&fact.line()), Some(fact));
    }
}

/// The tool is not offered while the knowledge base is off.
#[test]
fn not_offered_by_itself() {
    assert!(ToolRegistry::built_in().get(NAME).is_none());
}

/// R-9: the day it is true from and the day it speaks of are two, each only as it was said, and a
/// month stays a month.
#[test]
fn since_when_and_by_when() {
    let line = |heard: &str, dates: Value| {
        let mut answer = json!({"sentence": "signs", "sensitive": false});
        let all = answer.as_object_mut().unwrap();
        all.extend(dates.as_object().unwrap().clone());
        told_of(heard, answer).unwrap().fact.line()
    };
    let due = |words: &str, iso: &str| json!({"due": words, "due_iso": iso});
    let since = |words: &str, iso: &str| json!({"date": words, "date_iso": iso});
    for (heard, dates, wanted) in [
        (
            "signs on 15 January",
            due("15 January", "2027-01-15"),
            "- signs, 15 January 📅 2027-01-15 (2026-12-24) · told",
        ),
        (
            "firma en enero",
            due("en enero", "2027-01"),
            "- signs, en enero 📅 2027-01 (2026-12-24) · told",
        ),
        // A month said is a month, whatever day the model made of it, and no day is made up.
        (
            "signs in January",
            due("in January", "2027-01-01"),
            "- signs, in January 📅 2027-01 (2026-12-24) · told",
        ),
        (
            "leads it desde marzo de 2026",
            since("desde marzo de 2026", "2026-03-01"),
            "- signs, desde marzo de 2026 (2026-03) · told",
        ),
        (
            "leads it since 2021",
            since("since 2021", "2021-01-01"),
            "- signs, since 2021 (2021) · told",
        ),
        (
            "signs at the end of January",
            due("end of January", "2027-01-31"),
            "- signs, end of January 📅 2027-01 (2026-12-24) · told",
        ),
        (
            "signs on the 30th of February",
            due("30th of February", "2027-02-30"),
            "- signs, 30th of February (2026-12-24) · told",
        ),
        (
            "signs some time",
            due("some time", "2027-13"),
            "- signs, some time (2026-12-24) · told",
        ),
        (
            "signs the",
            due("the", "2027-01-15"),
            "- signs (2026-12-24) · told",
        ),
        // What was done on Monday is behind, and on another day than ours or the model's it is not
        // sure.
        (
            "met them on Monday",
            due("on Monday", "2026-12-21"),
            "- signs, on Monday 📅 2026-12-21 (2026-12-24) · told",
        ),
        (
            "meets them on Monday",
            due("on Monday", "2027-01-04"),
            "- signs, on Monday (2026-12-24) · told",
        ),
        (
            "les vio el lunes",
            due("el lunes", "2026-12-22"),
            "- signs, el lunes (2026-12-24) · told",
        ),
        // The model's slip, or words of a longer phrase ("esta mañana"): not sure.
        (
            "firma mañana",
            due("mañana", "2026-12-26"),
            "- signs, mañana (2026-12-24) · told",
        ),
        // Nobody said it.
        (
            "signs it",
            due("tomorrow", "2026-12-25"),
            "- signs (2026-12-24) · told",
        ),
        (
            "leads it since March",
            since("since March", "2026-03"),
            "- signs, since March (2026-03) · told",
        ),
        (
            "leads it from March",
            since("from March", "2027-03"),
            "- signs, from March (2027-03) · told",
        ),
        // The Friday that was, not the next one.
        (
            "away since Friday",
            since("since Friday", "2026-12-18"),
            "- signs, since Friday (2026-12-18) · told",
        ),
        (
            "leads it",
            since("since March", "2026-03"),
            "- signs (2026-12-24) · told",
        ),
    ] {
        assert_eq!(line(heard, dates), wanted, "{heard}");
    }
}

/// What the model writes into the sentence is words: no link nobody checked, no mark of a line.
#[test]
fn the_sentence_is_only_words() {
    for (sentence, words) in [
        ("met [[Alex Example|Alex]] at [[Acme]]", "met Alex at Acme"),
        (
            "signs #commitment 📅 2027-01-15 · told #private ^f0q7r4c9ze",
            "signs",
        ),
        ("signs 📅 2027-01-15 📅 2027-02-01", "signs"),
        ("signs #commitment #status", "signs"),
        ("signs (2021) #private #private", "signs (2021)"),
        ("met [[[[Acme]]]]", "met Acme"),
        ("met [[Acme|a [[Alex]] b]]", "met Acme|a Alex b"),
        ("met [[Acme", "met Acme"),
        ("signs with [[Acme|]]", "signs with Acme"),
        ("[x] signs", "signs"),
        ("- signs", "signs"),
        ("works there (2021)", "works there (2021)"),
        ("knows C# and [brackets]", "knows C# and [brackets]"),
    ] {
        let read = told(json!({"sentence": sentence, "sensitive": false})).unwrap();
        assert_eq!(read.fact.words, words);
        assert_eq!(
            (read.fact.kind, &read.fact.due, read.fact.private),
            (None, &None, false)
        );
        assert_eq!(Fact::read(&read.fact.line()).unwrap().words, words);
    }
}

/// R-25: on another page than the one it was about, the fact still says whom it is about.
#[test]
fn on_another_page_it_keeps_its_name() {
    let read = told(json!({
        "sentence": "delivers the report", "about": "the Apollo pilot", "names": ["Acme"],
    }))
    .unwrap();
    let moved = read.clone().on_another_page();
    assert_eq!(moved.fact.words, "the Apollo pilot: delivers the report");
    assert_eq!(moved.names, ["the Apollo pilot", "Acme"]);
    let named = json!({"sentence": "reports to Ana García", "about": "[[Ana]]"});
    let named = told(named).unwrap().on_another_page();
    assert_eq!(named.fact.words, "Ana: reports to Ana García");
    let mine = told(json!({"sentence": "delivers it", "about": "me"})).unwrap();
    assert_eq!(mine.clone().on_another_page(), mine);
    let mine = told(json!({"sentence": "delivers it", "about": "mí"})).unwrap();
    assert_eq!(mine.clone().on_another_page(), mine);
    let nobody = told(json!({"sentence": "is away"})).unwrap();
    assert_eq!(nobody.clone().on_another_page(), nobody);
}

/// A commitment is at home with whoever owes it, and a project or a meeting owes nothing.
#[test]
fn who_owes_it() {
    let of = |kind| Fact {
        kind,
        ..Fact::default()
    };
    let commitment = of(Some(FactKind::Commitment));
    for (page, fits) in [
        (Kind::Person, true),
        (Kind::Organisation, true),
        (Kind::Me, true),
        (Kind::Context, false),
        (Kind::Meeting, false),
    ] {
        assert_eq!(commitment.may_be_of(page), fits, "{page:?}");
        assert!(of(Some(FactKind::Status)).may_be_of(page));
    }
}

/// A day is saved only when its words confirm it, and no finer than they do. The words stay.
#[test]
fn a_day_is_as_sure_as_its_words() {
    let event = Some("event");
    let promise = Some("commitment");
    for (kind, said, day, kept) in [
        // Our own reader and the model agree.
        (event, "tomorrow", "2026-12-25", "2026-12-25"),
        (event, "next Monday", "2026-12-28", "2026-12-28"),
        (event, "el lunes que viene", "2026-12-28", "2026-12-28"),
        (promise, "on Monday", "2026-12-28", "2026-12-28"),
        (promise, "by Friday", "2026-12-25", "2026-12-25"),
        (promise, "para el viernes", "2026-12-25", "2026-12-25"),
        (promise, "tomorrow morning", "2026-12-25", "2026-12-25"),
        (
            promise,
            "Friday in the afternoon",
            "2026-12-25",
            "2026-12-25",
        ),
        (event, "the day after tomorrow", "2026-12-26", "2026-12-26"),
        (event, "dentro de dos semanas", "2027-01-07", "2027-01-07"),
        (event, "el viernes 25", "2026-12-25", "2026-12-25"),
        (event, "on Monday at 10", "2026-12-21", "2026-12-21"),
        (event, "ayer por la mañana", "2026-12-23", "2026-12-23"),
        // They agree on a day that nobody said.
        (event, "one day", "2026-12-25", ""),
        (event, "a las 5", "2026-12-25", ""),
        (event, "for two weeks", "2027-01-07", ""),
        (event, "el viernes 25", "2027-01-01", ""),
        (event, "el lunes 25", "2026-12-25", ""),
        (event, "el viernes 25", "2026-09-25", ""),
        (event, "Friday with 25 people", "2026-12-25", ""),
        (promise, "el lunes 21", "2026-12-21", ""),
        (event, "ayer a las 10", "2026-12-23", "2026-12-23"),
        // They do not, and either may be right.
        (event, "tomorrow", "2026-12-26", ""),
        (event, "next Monday", "2026-12-21", ""),
        (event, "este lunes", "2026-12-21", ""),
        (event, "a las 5", "2026-12-24", ""),
        (promise, "next Friday", "2027-01-01", ""),
        (promise, "on Monday", "2026-12-21", ""),
        (promise, "Monday", "2027-01-04", ""),
        (event, "yesterday", "2026-12-22", ""),
        // The day that was, when the model says so and it is that weekday.
        (event, "on Monday", "2026-12-21", "2026-12-21"),
        (None, "el lunes", "2026-12-21", "2026-12-21"),
        (event, "on Monday", "2026-12-28", "2026-12-28"),
        (event, "on Thursday", "2026-12-24", "2026-12-24"),
        (promise, "last Friday", "2026-12-18", "2026-12-18"),
        (event, "last Thursday", "2026-12-24", ""),
        (event, "ayer", "2026-12-23", "2026-12-23"),
        // With its month.
        (event, "15 January", "2027-01-15", "2027-01-15"),
        (event, "January 15th at 10", "2027-01-15", "2027-01-15"),
        (
            event,
            "el lunes 21 de diciembre",
            "2026-12-21",
            "2026-12-21",
        ),
        (event, "el 15 de enero de 2028", "2028-01-15", "2028-01-15"),
        (event, "2027-01-15", "2027-01-15", "2027-01-15"),
        (event, "January 15 at 10:30", "2027-01-15", "2027-01-15"),
        (
            event,
            "el 15 de enero a las 10 de la mañana",
            "2027-01-15",
            "2027-01-15",
        ),
        (
            event,
            "a las 10 del 15 de enero",
            "2027-01-15",
            "2027-01-15",
        ),
        (
            event,
            "para el próximo 15 de enero",
            "2027-01-15",
            "2027-01-15",
        ),
        (
            event,
            "el pasado 15 de diciembre",
            "2026-12-15",
            "2026-12-15",
        ),
        (event, "15 October", "2026-10-15", "2026-10-15"),
        (event, "el 1º de enero", "2027-01-01", "2027-01-01"),
        (event, "January 15, 10am", "2027-01-15", "2027-01-15"),
        // No finer than a month.
        (event, "in January", "2027-01-01", "2027-01"),
        (event, "a mediados de enero", "2027-01-15", "2027-01"),
        (event, "the end of January", "2027-01-31", "2027-01"),
        (event, "enero del 27", "2027-01-01", "2027-01"),
        (event, "15 or 16 January", "2027-01-15", "2027-01"),
        (event, "15 January", "2027-01-16", "2027-01"),
        (event, "el martes 21 de diciembre", "2026-12-21", "2026-12"),
        (event, "the 1st week of January", "2027-01-01", "2027-01"),
        (event, "3 contracts in January", "2027-01-03", "2027-01"),
        (
            event,
            "the 2nd Saturday of January",
            "2027-01-02",
            "2027-01",
        ),
        (event, "el 2º sábado de enero", "2027-01-02", "2027-01"),
        (event, "3pm in January", "2027-01-03", "2027-01"),
        (event, "15 de enero de 27", "2027-01-27", "2027-01"),
        (event, "enero del 27", "2027-01-27", "2027-01"),
        (promise, "15 January 2026", "2026-01-15", "2026-01-15"),
        (event, "last January", "2026-01", "2026-01"),
        (event, "the last day of January", "2027-01-31", "2027-01"),
        // Not sure of anything.
        (event, "before 15 January", "2027-01-15", ""),
        (event, "two days from yesterday", "2026-12-23", ""),
        (event, "después del 15 de enero", "2027-01-15", ""),
        (event, "not in January", "2027-01", ""),
        (event, "last January", "2027-01", ""),
        (event, "enero pasado", "2027-01", ""),
        (event, "next January", "2026-01", ""),
        (event, "el pasado 15 de enero", "2027-01-15", ""),
        // Nearly a year back, or a slip in the year.
        (event, "15 January", "2026-01-15", ""),
        (event, "10 December", "2027-12-10", ""),
        (event, "next 10 December", "2027-12-10", "2027-12-10"),
        (promise, "15 January", "2026-01-15", ""),
        (event, "on Monday", "2026-12-14", ""),
        (event, "on Monday", "2027-01-04", ""),
        (event, "el lunes", "2026-12-22", ""),
        (promise, "this coming Friday", "2026-12-25", ""),
        (promise, "el lunes próximo", "2026-12-28", ""),
        (event, "Monday next week", "2026-12-28", ""),
        (event, "next summer", "2027-06-21", ""),
        (event, "15 January last year", "2027-01-15", ""),
        (event, "in Q1", "2027-01-01", ""),
        (event, "next month", "2027-01-01", ""),
        (event, "15 January", "2027-02-15", ""),
        (event, "January or February", "2027-01-01", ""),
        (event, "15 January", "2029-01-15", ""),
        (event, "15 January 2028", "2027-01-15", ""),
        (event, "30 February", "2027-02-30", ""),
        (event, "in 2027", "2027-01-01", ""),
    ] {
        let mut answer = json!({"sentence": "signs", "due": said, "due_iso": day});
        if let Some(kind) = kind {
            answer["kind"] = json!(kind);
        }
        let fact = told_of(&format!("signs {said}"), answer).unwrap().fact;
        assert_eq!(fact.due.unwrap_or_default(), kept, "{said} {day}");
        assert_eq!(fact.words, format!("signs, {said}"));
    }
}

/// Since when it is true, by the same rule; not sure, it is the day it was said.
#[test]
fn since_when_is_as_sure_as_its_words() {
    for (said, day, kept) in [
        ("since Friday", "2026-12-18", "2026-12-18"),
        ("desde ayer", "2026-12-23", "2026-12-23"),
        ("since March", "2026-03", "2026-03"),
        ("since 2021", "2021-01-01", "2021"),
        ("since the year 2021", "2021-01-01", "2021"),
        ("desde el año 2021", "2021", "2021"),
        ("desde marzo de 2024", "2024-03-01", "2024-03"),
        ("since last week", "2026-12-14", "2026-12-24"),
        ("since Friday", "2026-12-17", "2026-12-24"),
        ("since 2021", "2022", "2026-12-24"),
        ("since March", "2027-03", "2026-12-24"),
        ("since the summer of 2021", "2021-06", "2021"),
        ("dos semanas", "2026-12-10", "2026-12-24"),
    ] {
        // The sentence has the words already.
        let sentence = format!("leads it {said}");
        let answer = json!({"sentence": sentence, "date": said, "date_iso": day});
        let fact = told_of(&sentence, answer).unwrap().fact;
        assert_eq!((fact.dates.as_deref(), fact.words), (Some(kept), sentence));
    }
}

/// The day's words go in once, after the sentence's own full stop.
#[test]
fn the_words_of_a_day_stay() {
    for (sentence, words) in [
        ("signs the contract.", "signs the contract, on 15 January"),
        ("signs on 15 January.", "signs on 15 January."),
    ] {
        let answer = json!({"sentence": sentence, "due": "on 15 January", "due_iso": "2027-01-15"});
        let told = told_of("signs the contract on 15 January", answer);
        assert_eq!(told.unwrap().fact.words, words);
    }
}

/// The model may leave out the word that says it is another day.
#[test]
fn what_was_said_before_the_day_counts() {
    for (heard, due, day) in [
        ("Ana calls not on Friday", "Friday", "2026-12-25"),
        ("Ana calls every Friday", "Friday", "2026-12-25"),
        ("Ana calls a week from Friday", "Friday", "2026-12-25"),
        ("Ana calls the Friday after next", "Friday", "2026-12-25"),
        ("Ana calls a month from Friday", "Friday", "2026-12-25"),
        ("Ana calls Friday of next week", "Friday", "2026-12-25"),
        ("Ana llama todos los viernes", "viernes", "2026-12-25"),
        ("Ana calls each Friday", "Friday", "2026-12-25"),
        ("Ana llamó el viernes pasado", "el viernes", "2026-12-25"),
        ("Ana called last Friday", "Friday", "2026-12-25"),
        ("la reunión es pasado mañana", "mañana", "2026-12-25"),
        ("signs on 15 January 2028", "15 January", "2027-01-15"),
        (
            "firma el 15 de enero de 2028",
            "el 15 de enero",
            "2027-01-15",
        ),
        ("Ana calls a week on Friday", "on Friday", "2026-12-25"),
        ("Ana calls a week from this Friday", "Friday", "2026-12-25"),
        (
            "llama el viernes por la tarde de la semana que viene",
            "el viernes",
            "2026-12-25",
        ),
        (
            "Ana calls on Friday morning next week",
            "on Friday",
            "2026-12-25",
        ),
        (
            "empieza dentro de un mes a partir de mañana",
            "mañana",
            "2026-12-25",
        ),
        (
            "el viernes de dentro de dos semanas",
            "el viernes",
            "2026-12-25",
        ),
        ("lo cambió del viernes al lunes", "viernes", "2026-12-25"),
        (
            "firma la víspera del 15 de enero",
            "15 de enero",
            "2027-01-15",
        ),
        (
            "viene el martes en vez del viernes",
            "viernes",
            "2026-12-25",
        ),
        ("calls Friday the 15th of January", "Friday", "2026-12-25"),
        ("Ana llama los viernes", "viernes", "2026-12-25"),
        ("Ana calls on Friday or Monday", "Friday", "2026-12-25"),
        ("Ana calls every other Friday", "Friday", "2026-12-25"),
        ("Ana calls every single Friday", "Friday", "2026-12-25"),
        ("Ana calls every second Friday", "Friday", "2026-12-25"),
        (
            "llama tres días desde el viernes",
            "el viernes",
            "2026-12-25",
        ),
        ("firma mañana no, el lunes", "mañana", "2026-12-25"),
        ("met Tom a year ago today", "today", "2026-12-24"),
        ("nos vimos hoy hace un año", "hoy", "2026-12-24"),
        ("llama el viernes que viene", "el viernes", "2026-12-25"),
        ("firma antes del 15 de enero", "15 de enero", "2027-01-15"),
    ] {
        let answer = json!({"sentence": "calls", "due": due, "due_iso": day});
        let fact = told_of(heard, answer).unwrap().fact;
        assert_eq!((fact.due, fact.words), (None, format!("calls, {due}")));
    }
    for (heard, due) in [
        ("Ana calls on Friday at 10", "Friday"),
        ("Ana viene el viernes", "el viernes"),
        ("llama el viernes por la mañana", "el viernes"),
        ("they each call on Friday", "Friday"),
        ("todos llaman el viernes", "el viernes"),
    ] {
        let answer = json!({"sentence": "calls", "due": due, "due_iso": "2026-12-25"});
        let fact = told_of(heard, answer).unwrap().fact;
        assert_eq!(fact.due.as_deref(), Some("2026-12-25"), "{heard}");
    }
}
