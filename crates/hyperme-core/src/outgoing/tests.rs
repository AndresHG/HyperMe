//! The parts of the comparison whose edges the callers' tests do not reach: a slip in one lets text out.

use std::cell::Cell;

use proptest::prelude::*;
use proptest::sample::{Index, select};
use proptest::test_runner::{RngSeed, TestRunner};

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

/// R-19, R-14a: the search passes over most places of a text without comparing them, and finds all the
/// same what comparing every one does. `6` and `ж` have the same low bits, by which it passes over.
#[test]
fn the_fast_search_finds_what_a_plain_one_does() {
    let letter = || select(&['a', 'b', '6', 'ж', '中', '文'][..]);
    let rounds = (
        prop::collection::vec(letter(), COPIED..4 * COPIED),
        prop::collection::vec(letter(), 5),
        any::<Index>(),
        COPIED - 1..COPIED + 2,
    );
    let mut runner = TestRunner::new(ProptestConfig {
        cases: 2000,
        rng_seed: RngSeed::Fixed(922),
        failure_persistence: None,
        ..ProptestConfig::default()
    });
    let (found, missed) = (Cell::new(0), Cell::new(0));
    let same = runner.run(&rounds, |(text, mut sent, from, length)| {
        let length = length.min(text.len());
        let from = from.index(text.len() - length + 1);
        sent.extend(&text[from..from + length]);
        let wanted: HashSet<&[char]> = runs(&sent).collect();
        let plainly = text.windows(COPIED).any(|run| wanted.contains(run));
        let count = if plainly { &found } else { &missed };
        count.set(count.get() + 1);
        let text: String = text.iter().collect();
        prop_assert_eq!(shares_run(&wanted, &text, char::is_alphanumeric), plainly);
        Ok(())
    });
    same.unwrap();
    assert!(found.get() > 100 && missed.get() > 100);
}

/// R-19, R-14a: the same with what people write, at the start of a text, at its end, and over the edge
/// of what is compared at once.
#[test]
fn a_copy_of_any_writing_is_found_wherever_it_stands() {
    let edge = "x".repeat((1 << 16) - 10);
    for (read, sent, found) in [
        (
            "la reunión con Lucía es hoy",
            "LA REUNION CON LUCIA ES",
            true,
        ),
        (
            "la reunio\u{301}n con Luci\u{301}a es",
            "la reunión con lucía",
            true,
        ),
        (
            "the release moves to Thursday",
            "release moves to Thurs",
            true,
        ),
        ("the release moves to Thursday", "release moves", false),
        ("встреча с Ольгой в четверг", "ВСТРЕЧА С ОЛЬГОЙ В ЧЕТ", true),
        (
            "来週の会議は東京の事務所で木曜日の午後三時から",
            "会議は東京の事務所で木曜日の午後三時から",
            true,
        ),
        ("lucia.prado@example.org", "lucia.prado@example.org", true),
        ("lucia.prado@example.org", "lucia.prado", false),
        ("call +34 600 11 22 33 now", "call +34 600 11 22 33", true),
        ("call +34 600 11 22 33 now", "600 11 22 33", false),
    ] {
        for text in [
            format!("{read} {edge}"),
            format!("{edge}{read}"),
            format!("{edge}{read} {edge}"),
        ] {
            assert_eq!(copied(&text, sent), found, "{sent}");
        }
    }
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

/// AC-50b (R-14a): a long string is a key by how often its letters and digits change, also after
/// a long path; a long name in capitals and small letters is none.
#[test]
fn a_key_is_told_by_its_look() {
    let few_changes = "abcd1234".repeat(4);
    let in_a_path = "docs/guides/signing/".repeat(6) + "1f8a2c4e-77b0-4d1e-9c3a-5b6d7e8f9a0b";
    for (text, key) in [
        (few_changes.as_str(), true),
        (in_a_path.as_str(), true),
        ("aBcDeFgHiJkLmNabcdefghijklmnopqr", true),
        ("HeaderNameParserConfigurationFor", false),
    ] {
        let sent = Outgoing::new(&Value::from(text)).expect("readable");
        assert_eq!(!sent.random().is_empty(), key, "{text}");
    }
}

/// AC-50b (R-14a): words joined to a key by dashes or lines do not hide it.
#[test]
fn a_key_joined_to_words_is_a_key() {
    let key = "abcd1234".repeat(4);
    for mark in ["-", "_", "=", "+"] {
        let words = [
            "docs", "guides", "signing", "release", "notes", "of", "march",
        ];
        let sent = format!("https://example.com/{}{mark}{key}", words.join(mark));
        let sent = Outgoing::new(&Value::from(sent)).expect("readable");
        assert_eq!(sent.random(), [&key], "{mark}");
    }
}

/// AC-50b (R-14a): a word straight before a marked key does not hide it.
#[test]
fn a_marked_key_after_a_word_is_a_key() {
    let mixed = "a1B2c3D4".repeat(3);
    let capitals = "QR7S".repeat(4);
    for start in KEY_STARTS {
        for (word, body) in [("note", &mixed), ("9", &mixed), ("note", &capitals)] {
            let key = [*start, body].concat();
            let sent = Outgoing::new(&Value::from([word, &key].concat())).expect("readable");
            assert!(sent.marked_keys().contains(&key.as_str()), "{word} {start}");
        }
    }
    // Letters alone change less, and are a key all the same after a mark no word ends in.
    let key = ["hf", "_", &"AbcdefGhijkl".repeat(2)].concat();
    let sent = Outgoing::new(&Value::from(["note", &key].concat())).expect("readable");
    assert!(sent.marked_keys().contains(&key.as_str()));
    // A mark that no word ends in needs no more than it does by itself.
    let sent = ["note", "glpat-", "a1B2-c3D4"].concat();
    let sent = Outgoing::new(&Value::from(sent)).expect("readable");
    assert_eq!(sent.marked_keys().len(), 1);
}

/// AC-50b (R-14a): the plain forms are looked at besides the text as written, not instead of it: a sign
/// whose plain form is letters does not join words to a key.
#[test]
fn a_plain_form_does_not_hide_a_key() {
    let key = "abcd1234".repeat(4);
    let sent = Outgoing::new(&Value::from(["\u{ff41}".repeat(100), key.clone()].concat()));
    assert!(sent.expect("readable").random().contains(&key.as_str()));
    let key = ["sk", "-", "a1B2c3D4"].concat();
    let sent = Outgoing::new(&Value::from(["\u{2122}", &key].concat())).expect("readable");
    assert!(sent.marked_keys().contains(&key.as_str()));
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
