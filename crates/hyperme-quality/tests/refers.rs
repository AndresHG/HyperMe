//! Issue 1567: how often the word rule that decides whether the selected text goes to the model is
//! wrong, both ways, on phrases written without seeing it (sets/refers/SYNTHETIC).

use hyperme_core::commands::refers::{Refers, refers};

fn phrases() -> Vec<(i64, bool, String)> {
    let phrases: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../sets/refers/phrases.json")).unwrap();
    phrases
        .iter()
        .map(|p| {
            (
                p["set"].as_i64().unwrap(),
                p["refers"].as_bool().unwrap(),
                p["text"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

/// AC-1 (spec 27 R-30), the costly failure: no phrase that has nothing to do with the selected
/// text sends it.
#[test]
fn the_rule_never_sends_what_was_not_meant() {
    let others: Vec<_> = phrases().into_iter().filter(|p| !p.1).collect();
    assert_eq!(others.len(), 269);
    let sent: Vec<_> = others
        .iter()
        .filter(|p| refers(&p.2) == Refers::Yes)
        .collect();
    assert!(sent.is_empty(), "sent though not meant: {sent:#?}");
}

/// AC-1, the second costly failure: of the phrases that need the selected text, how many send it,
/// and how many leave it out with nothing said, set by set. The counts of 25 December 2026; a
/// change to the rule may only better them.
#[test]
fn the_rule_misses_no_more_than_it_did() {
    let phrases = phrases();
    for (set, of, sent_before, silent_before) in [
        (1, 80, 46, 11),
        (2, 80, 63, 1),
        (3, 80, 48, 0),
        (4, 30, 20, 0),
    ] {
        let need: Vec<_> = phrases
            .iter()
            .filter(|p| p.0 == set && p.1)
            .map(|p| refers(&p.2))
            .collect();
        let count = |want: Refers| need.iter().filter(|got| **got == want).count();
        assert_eq!(need.len(), of, "set {set}");
        let (sent, silent) = (count(Refers::Yes), count(Refers::No));
        assert!(sent >= sent_before, "set {set}: {sent} of {of} sent");
        assert!(
            silent <= silent_before,
            "set {set}: {silent} of {of} silent"
        );
    }
}
