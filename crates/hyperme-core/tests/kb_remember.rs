//! "Hyper, remember …" (spec 12, AC-12 and AC-14, the parts that need no index and no app).

use hyperme_core::commands::tools::ToolRegistry;
use hyperme_core::knowledge::fact::{Fact, FactKind};
use hyperme_core::knowledge::remember::{NAME, Told};
use serde_json::{Value, json};

const TODAY: &str = "2026-12-24";

/// The tool's answer checked against its schema and read, as the app does.
#[track_caller]
fn told(arguments: Value) -> Option<Told> {
    let tools = ToolRegistry::built_in().with_remember();
    assert!(tools.get(NAME).unwrap().accepts(&arguments), "{arguments}");
    Told::read(&arguments, TODAY)
}

/// AC-12, R-24: the one answer gives whom, the words, the kind, the date and the search words.
#[test]
fn one_answer_is_a_fact() {
    let read = told(json!({
        "sentence": " prefers a call\n to email ", "about": "Alex", "kind": "preference",
        "sensitive": false, "search": ["llamada", " "], "date": "ayer", "date_iso": "2026-12-23",
    }))
    .unwrap();
    assert_eq!(read.about.as_deref(), Some("Alex"));
    assert_eq!(
        read.fact.line(),
        "- prefers a call to email #preference (2026-12-23) · told"
    );
    let detail = read.detail(
        "f0q7r4c9ze",
        "Hyper, recuerda que Alex prefiere una llamada",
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
