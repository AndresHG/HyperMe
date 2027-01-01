//! Spec 922, AC-24 (R-33). Its own program, with one test: the count is one for the whole of it.

use hyperme_platform::card_keys::{Ours, TYPING_GRACE, key_downs, keyboard_in_ours, note_key_down};

/// Until a key is heard in another app nobody knows how many went down, and that is not none. Then
/// those before it count too.
#[test]
fn no_key_heard_is_no_count() {
    assert_eq!(key_downs(), None);
    // Who has the keyboard is not known yet, so this one may be HyperMe's.
    note_key_down(0);
    assert_eq!(key_downs(), None);
    for how in [Ours::Window, Ours::App, Ours::Menu] {
        keyboard_in_ours(how, false);
    }
    std::thread::sleep(TYPING_GRACE);
    assert_eq!(key_downs(), None);
    note_key_down(0);
    assert_eq!(key_downs(), Some(2));
}
