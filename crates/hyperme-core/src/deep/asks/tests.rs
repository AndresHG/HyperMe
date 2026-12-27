use serde_json::json;

use super::*;

/// AC-19, R-23: only questions the card can show, and tell apart.
#[test]
fn a_question_of_another_shape_is_none() {
    let options = |count: usize| {
        let all: Vec<_> = (0..count)
            .map(|n| json!({"label": format!("{n}")}))
            .collect();
        json!(all)
    };
    let one = |question: Value| json!({"questions": [question]});
    let plain = |text: &str| json!({"question": text});
    for (input, count) in [
        (one(plain("Which?")), 1),
        (one(json!({"question": "Which?", "options": options(2)})), 1),
        (
            one(json!({"question": "Which?", "options": options(4), "multiSelect": true})),
            1,
        ),
        (
            json!({"questions": Value::from(["a", "b", "c", "d"].map(plain).to_vec())}),
            4,
        ),
    ] {
        assert_eq!(questions(&input).map(|q| q.len()), Some(count), "{input}");
    }
    for input in [
        json!({}),
        json!({"questions": []}),
        json!({"questions": ["Which?"]}),
        json!({"questions": Value::from(["a", "b", "c", "d", "e"].map(plain).to_vec())}),
        json!({"questions": Value::from(["a", "a"].map(plain).to_vec())}),
        one(plain(" ")),
        one(json!({"question": "Which?", "options": options(1)})),
        one(json!({"question": "Which?", "options": options(5)})),
        one(json!({"question": "Which?", "options": ["a", "b"]})),
        one(json!({"question": "Which?", "options": "a"})),
        one(json!({"question": "Which?", "multiSelect": "yes"})),
    ] {
        assert_eq!(questions(&input), None, "{input}");
    }
}

/// AC-22: several choices go back as one text, when the question allows several.
#[test]
fn several_choices_need_a_question_that_allows_them() {
    let question = |several: bool| Question {
        text: "Which?".to_owned(),
        options: ["a", "b", "c"]
            .map(|label| Choice {
                label: label.to_owned(),
                description: String::new(),
            })
            .into(),
        several,
    };
    let both = Answer::Picked(vec![0, 2]);
    assert_eq!(question(true).answered(&both).as_deref(), Some("a, c"));
    assert_eq!(question(false).answered(&both), None);
}
