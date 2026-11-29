//! Spec 235 slice 1: the numbers a dictation adds to the daily totals, computed in the core.

use hyperme_core::usage::{CommandOutcome, speaking_ms, words_changed};

/// AC-1 (R-1): cleanup's changes are counted in words; case and punctuation alone are not a
/// change, a filler removed or a word replaced is.
#[test]
fn words_changed_counts_word_edits_not_punctuation() {
    assert_eq!(words_changed("hello world", "Hello, world."), 0);
    assert_eq!(words_changed("um so I think we go", "So I think we go."), 1);
    assert_eq!(words_changed("send it tomorow", "Send it tomorrow."), 1);
    assert_eq!(words_changed("", "Hi."), 1);
    assert_eq!(words_changed("a b c", ""), 3);
    assert_eq!(words_changed("uno dos tres", "uno, dos y tres"), 1);
}

/// A dictation far longer than any real one is still counted, without a quadratic table.
#[test]
fn words_changed_stays_cheap_on_huge_texts() {
    let long: String = "word ".repeat(20_000);
    let longer = format!("{long} extra more");
    let started = std::time::Instant::now();
    assert_eq!(words_changed(&long, &longer), 2);
    assert!(started.elapsed().as_millis() < 200);
}

/// R-1: speaking time is the audio's length, at the microphone's rate.
#[test]
fn speaking_ms_is_the_audio_length() {
    assert_eq!(speaking_ms(24_000, 24_000), 1_000);
    assert_eq!(speaking_ms(36_000, 24_000), 1_500);
    assert_eq!(speaking_ms(10, 0), 0);
}

/// Spec 27 R-28: the six outcomes, in the Commands page's order and words.
#[test]
fn six_command_outcomes_in_order() {
    let labels: Vec<&str> = CommandOutcome::ALL.iter().map(|o| o.label()).collect();
    assert_eq!(
        labels,
        [
            "Done",
            "Confirmed",
            "Dropped",
            "Undone",
            "Failed",
            "Took too long"
        ]
    );
}
