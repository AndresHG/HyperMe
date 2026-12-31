//! AC-6, R-26: how much the list of private words catches with no model asked, on 200 invented
//! notes by a writer who had not seen it. The mark was set before the first run.
//!
//! No crate builds this file here. To run it: on commit `8c7b35c`, whose list it judged, copy it and
//! `notes.json` into `crates/hyperme-core/tests/`, then `cargo test -p hyperme-core --test kb_private`.
//! It fails, as it did: 9 caught and 15 wrongly marked.

use hyperme_core::knowledge::private::is_private;
use serde_json::Value;

#[test]
fn sixty_caught_and_five_false_at_most() {
    let notes: Vec<Value> = serde_json::from_str(include_str!("notes.json")).unwrap();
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
