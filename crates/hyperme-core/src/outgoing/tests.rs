//! The parts of the comparison whose edges the callers' tests do not reach: a slip in one lets text out.

use super::*;

fn copied(read: &str, sent: &str) -> bool {
    let read = read.to_owned();
    let sent = Outgoing::new(&Value::from(sent)).expect("readable");
    sent.copied(std::iter::once(((), &read)), &[]).is_some()
}

/// R-19 (spec 922), R-14a (spec 507): twenty characters are a copy, wherever they stand in the text.
#[test]
fn a_copy_is_found_at_the_edges_of_a_text() {
    // The whole text, and one character less.
    assert!(copied("zinc copper ore mine", "zinc copper ore mine"));
    assert!(!copied("zinc copper ore min", "zinc copper ore min"));
    // Ten figures among marks, with more after them.
    let table = "1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 0 | x | y";
    assert!(copied(table, "1234567890"));
    // Letters that fold to two, at the end of the text and over the edge of what is compared at once.
    let letters = "ßﬁßﬂßﬀßﬁﬂßﬁßﬂﬁßﬀﬂßﬁß";
    assert_eq!(letters.chars().count(), 20);
    let long = "x".repeat((1 << 16) - 16) + letters;
    assert!(copied(&long, letters));
}

/// R-14a: the forms of what Read and Grep answer, and no others.
#[test]
fn a_read_text_has_these_forms() {
    for (text, others) in [
        ("   7\tfn a\n 120\tfn b", &["fn a\nfn b"][..]),
        ("x::y.rs:7:one\nx::y.rs:120:two", &["one\ntwo"]),
        (
            "src/a-1-b.rs-12-let t: x-3-y",
            &["b.rs-12-let t: x-3-y", "y", "let t: x-3-y"],
        ),
        (r"a \ud83d\ude00 b", &["a 😀 b"]),
        ("- one\n- two", &[]),
        ("one\ntwo\n", &[]),
    ] {
        assert_eq!(readings(text)[1..], *others, "{text}");
    }
}

/// R-19, R-14b: which figures are a phone number, up to its longest, and which are a date.
#[test]
fn figures_are_a_phone_or_a_date() {
    for (text, found) in [
        ("123456789012345", &["89012345"][..]),
        ("1234567890123456", &[]),
        ("34 6001122", &["346001122", "6001122"]),
        ("201 11 22", &["2011122"]),
        ("6001 11 22", &["60011122"]),
        ("2055 44 33", &["20554433"]),
        ("2026 12 24", &[]),
        ("24 12 2026", &[]),
    ] {
        assert_eq!(phones(text), *found, "{text}");
    }
}

/// R-14c: 20 MB are kept, and not one byte more.
#[test]
fn twenty_megabytes_are_kept() {
    let mut kept = Kept::default();
    let nothing = |_: &str| Vec::new();
    kept.add(&(), String::new(), &"a".repeat(20 * 1024 * 1024), nothing);
    assert!(!kept.full());
    kept.add(&(), String::new(), "a", nothing);
    assert!(kept.full());
}
