//! Issue 1567: how often the word rule that decides whether the selected text goes to the model is
//! wrong, both ways, on phrases written without seeing it (sets/refers/SYNTHETIC).

use hyperme_core::commands::refers::{Refers, refers};

/// AC-1 (spec 27 R-30), the costly failure: no phrase that has nothing to do with the selected
/// text sends it. AC-3: on the set the rule was not adjusted to, at least 65 of the 80 phrases
/// that need it send it, and at most 2 of the others leave it out without a word on the card.
#[test]
fn the_rule_never_sends_what_was_not_meant_and_seldom_misses() {
    let phrases: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../sets/refers/phrases.json")).unwrap();
    assert_eq!(phrases.len(), 320);
    let text = |p: &serde_json::Value| p["text"].as_str().unwrap().to_owned();
    let of = |refer: bool| phrases.iter().filter(move |p| p["refers"] == refer);

    let leaked: Vec<String> = of(false)
        .map(text)
        .filter(|t| refers(t) == Refers::Yes)
        .collect();
    assert!(leaked.is_empty(), "sent though not meant: {leaked:#?}");

    let unseen: Vec<String> = of(true).filter(|p| p["set"] == 2).map(text).collect();
    let count = |want: Refers| unseen.iter().filter(|t| refers(t) == want).count();
    let (sent, silent) = (count(Refers::Yes), count(Refers::No));
    assert_eq!(unseen.len(), 80);
    assert!(sent >= 65, "{sent} of 80 sent");
    assert!(silent <= 2, "{silent} of 80 left out with nothing said");
}
