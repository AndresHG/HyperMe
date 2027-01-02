//! Spec 922, AC-24 (R-33). Its own program, with one test: the count is one for the whole of it.

use hyperme_platform::card_keys::{key_downs, note_key_down};

/// Until a key is heard nobody knows how many went down, and that is not none.
#[test]
fn no_key_heard_is_no_count() {
    assert_eq!(key_downs(), None);
    note_key_down();
    assert_eq!(key_downs(), Some(1));
}
