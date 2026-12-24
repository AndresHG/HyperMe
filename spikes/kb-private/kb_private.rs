//! AC-6, R-26: how much the list of private words catches with no model asked, on 200 invented
//! notes by a writer who had not seen it. The mark was set before the first run.

use hyperme_core::knowledge::private::is_private;
use serde_json::Value;

#[test]
fn sixty_caught_and_five_false_at_most() {
    let notes: Vec<Value> = serde_json::from_str(include_str!("fixtures/kb-private.json")).unwrap();
    let (mut caught, mut wrong) = (0, 0);
    for note in &notes {
        let marked = is_private(note["text"].as_str().unwrap());
        let private = note["private"].as_bool().unwrap();
        caught += usize::from(marked && private);
        wrong += usize::from(marked && !private);
        if marked != private {
            println!("{} {} {}", note["kind"], note["language"], note["text"]);
        }
    }
    println!("caught {caught} of 100; wrongly marked {wrong} of 100");
    assert!(caught >= 60 && wrong <= 5, "caught {caught}, wrong {wrong}");
}
