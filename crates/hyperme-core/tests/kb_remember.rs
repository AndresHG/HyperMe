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
        "- prefers a call to email #preference (2026-12-23) · told"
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
            "- signs 📅 2027-01-15 (2026-12-24) · told",
        ),
        (
            "firma en enero",
            due("en enero", "2027-01"),
            "- signs 📅 2027-01 (2026-12-24) · told",
        ),
        // A month said is a month, whatever day the model made of it, and no day is made up.
        (
            "signs in January",
            due("in January", "2027-01-01"),
            "- signs 📅 2027-01 (2026-12-24) · told",
        ),
        (
            "leads it desde marzo de 2026",
            since("desde marzo de 2026", "2026-03-01"),
            "- signs (2026-03) · told",
        ),
        (
            "leads it since 2021",
            since("since 2021", "2021-01-01"),
            "- signs (2021) · told",
        ),
        (
            "signs at the end of January",
            due("end of January", "2027-01-31"),
            "- signs 📅 2027-01-31 (2026-12-24) · told",
        ),
        (
            "signs on the 30th of February",
            due("30th of February", "2027-02-30"),
            "- signs (2026-12-24) · told",
        ),
        (
            "signs some time",
            due("some time", "2027-13"),
            "- signs (2026-12-24) · told",
        ),
        (
            "signs the",
            due("the", "2027-01-15"),
            "- signs (2026-12-24) · told",
        ),
        // What was done on Monday is behind, and what will be is ahead, whatever the model made of
        // the day.
        (
            "met them on Monday",
            due("on Monday", "2026-12-21"),
            "- signs 📅 2026-12-21 (2026-12-24) · told",
        ),
        (
            "meets them on Monday",
            due("on Monday", "2027-01-04"),
            "- signs 📅 2026-12-28 (2026-12-24) · told",
        ),
        (
            "les vio el lunes",
            due("el lunes", "2026-12-22"),
            "- signs 📅 2026-12-28 (2026-12-24) · told",
        ),
        // Our own reading wins over the model's slip.
        (
            "firma mañana",
            due("mañana", "2026-12-26"),
            "- signs 📅 2026-12-25 (2026-12-24) · told",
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
            "- signs (2026-03) · told",
        ),
        (
            "leads it from March",
            since("from March", "2027-03"),
            "- signs (2027-03) · told",
        ),
        // The Friday that was, not the next one.
        (
            "away since Friday",
            since("since Friday", "2026-12-18"),
            "- signs (2026-12-18) · told",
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
    // Of a promise, Monday is the next one.
    let promise = json!({"sentence": "signs", "kind": "commitment", "due": "on Monday", "due_iso": "2026-12-21"});
    let promise = told_of("signs on Monday", promise).unwrap();
    assert_eq!(promise.fact.due.as_deref(), Some("2026-12-28"));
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

/// A month or a year said in any way is no day, and a day said in any way stays one.
#[test]
fn as_exact_as_it_was_said() {
    let kept = |said: &str, day: &str| {
        let answer = json!({"sentence": "signs", "date": said, "date_iso": day});
        let rules = DayRules::default();
        let heard = format!("signs {said}");
        let told = Told::read(&answer, &heard, datetime!(2026-12-24 10:00), &rules);
        told.unwrap().fact.dates.unwrap()
    };
    for said in [
        "next month",
        "el mes que viene",
        "sometime in January",
        "durante enero",
        "hacia enero",
        "a principios de enero",
        "a mediados de enero",
        "in January or February",
        "in Jan",
        "last month",
        "algún día de enero",
        "one day next month",
        "enero del 27",
        "first week of January",
        "la primera semana de enero",
        "January 2027",
    ] {
        assert_eq!(kept(said, "2027-01-01"), "2027-01", "{said}");
    }
    for said in ["next year", "el año que viene", "in 2027"] {
        assert_eq!(kept(said, "2027-01-01"), "2027", "{said}");
    }
    for said in [
        "January 15th",
        "el 15 de enero",
        "el quince de enero",
        "the fifteenth of January",
        "el veintidós de enero",
        "the first Friday in January",
        "a Friday in January",
        "a finales de enero",
        "el último de enero",
        "cierre de mes",
        "the last of the month",
        "January fifteen",
        "the last day of January",
        "el primer día de enero",
        "el 15 de enero del 27",
        "at Easter 2027",
        "last week",
    ] {
        assert_eq!(kept(said, "2027-01-15"), "2027-01-15", "{said}");
    }
}

/// Which Monday: the one behind only for what is no promise, of this last week, and when the words
/// do not say that it is ahead. The model's slip is put right by our own reader.
#[test]
fn a_weekday_behind_or_ahead() {
    for (said, day, kept) in [
        ("on Monday", "2026-12-21", "2026-12-21"),
        ("on Thursday", "2026-12-24", "2026-12-24"),
        ("on Monday", "2026-12-14", "2026-12-28"),
        ("next Monday", "2026-12-21", "2026-12-28"),
        ("this Friday", "2026-12-18", "2026-12-25"),
        ("el próximo lunes", "2026-12-21", "2026-12-28"),
        ("este viernes", "2026-12-18", "2026-12-25"),
        ("el lunes que viene", "2026-12-21", "2026-12-28"),
        ("last Friday", "2026-12-18", "2026-12-18"),
    ] {
        let answer = json!({"sentence": "a call", "kind": "event", "due": said, "due_iso": day});
        let told = told_of(&format!("a call {said}"), answer).unwrap();
        assert_eq!(told.fact.due.as_deref(), Some(kept), "{said} {day}");
    }
}
