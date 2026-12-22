//! AC-1 (scoring as flowbench) and AC-2 (internal names), issue 99.

use hyperme_quality::score::{
    AgainstGold, Counts, Layout, NameScore, against_gold, edit_distance, fillers, layout, names,
    normalise, occurrences, parse_names, unchanged,
};

/// AC-1: the same filler list and whole-word rule as flowbench.
#[test]
fn fillers_are_counted_as_whole_words_in_both_languages() {
    assert_eq!(fillers("Um, I think, uh, yes"), 2);
    assert_eq!(fillers("Eh, mañana, o sea, el lunes"), 2);
    assert_eq!(fillers("you know what, I know you"), 1);
    assert_eq!(fillers("The umbrella is here, Emma."), 0);
    assert_eq!(fillers("Hola equipo."), 0);
}

/// AC-1.
#[test]
fn spacing_is_normalised_but_line_breaks_stay() {
    assert_eq!(
        normalise("  Hola   equipo.\n\n- uno \n"),
        "Hola equipo.\n- uno"
    );
    assert!(unchanged("hola  equipo", " hola equipo "));
    assert!(!unchanged("hola equipo", "Hola, equipo."));
}

/// AC-1.
#[test]
fn edit_distance_counts_characters() {
    assert_eq!(edit_distance("", ""), 0);
    assert_eq!(edit_distance("kitten", "sitting"), 3);
    assert_eq!(edit_distance("mañana", "manana"), 1);
    assert_eq!(edit_distance("abc", ""), 3);
}

/// AC-1: zero-edit and edits per 100 characters of the gold text.
#[test]
fn gold_comparison_gives_zero_edit_and_a_rate() {
    assert_eq!(
        against_gold("Hola  equipo.", "Hola equipo."),
        AgainstGold {
            zero_edit: true,
            edits_per_100: 0.0
        }
    );
    let off = against_gold("Hola equipo", "Hola equipo.");
    assert!(!off.zero_edit);
    assert!((off.edits_per_100 - 100.0 / 12.0).abs() < 1e-9);
}

/// Spec 267, AC-6 (R-15, owner 30 November 2026): a gold text of nothing (a dictation of
/// background voices only) scores any output as all wrong, 100 edits per 100 characters, with no
/// division by zero; an empty output is zero-edit.
#[test]
fn an_empty_gold_text_counts_every_output_character_as_an_edit() {
    let typed = against_gold("They said the meeting moved.", "");
    assert!(!typed.zero_edit);
    assert!((typed.edits_per_100 - 100.0).abs() < 1e-9);
    assert_eq!(
        against_gold("  ", ""),
        AgainstGold {
            zero_edit: true,
            edits_per_100: 0.0
        }
    );
}

/// AC-2: names come from flowbench's dictionary format, the written form before any `:`.
#[test]
fn names_come_from_the_dictionary_format() {
    let list = parse_names("# internal names\nZentrix: zen trix, sun trix\n\nQuorbit\n : none\n");
    assert_eq!(list, ["Zentrix", "Quorbit"]);
}

/// AC-2: whole words, case-sensitive.
#[test]
fn occurrences_are_whole_words_and_case_sensitive() {
    assert_eq!(occurrences("Zentrix, and Zentrix.", "Zentrix"), 2);
    assert_eq!(occurrences("zentrix", "Zentrix"), 0);
    assert_eq!(occurrences("Zentrixes", "Zentrix"), 0);
    assert_eq!(occurrences("the Lang Chain way", "Lang Chain"), 1);
    assert_eq!(occurrences("añoZentrix", "Zentrix"), 0);
}

/// AC-2: expected from the gold, right up to that count, the rest wrong substitutions.
#[test]
fn names_score_right_and_wrong_substitutions() {
    let list = vec!["Zentrix".to_owned(), "Quorbit".to_owned()];
    assert_eq!(
        names(
            "Open Zentrix and sun trix.",
            "Open Zentrix and Zentrix.",
            &list
        ),
        NameScore {
            expected: 2,
            right: 1,
            wrong: 0
        }
    );
    assert_eq!(
        names("Quorbit is a Quorbit.", "Corbit is a Quorbit.", &list),
        NameScore {
            expected: 1,
            right: 1,
            wrong: 1
        }
    );
    let mut total = NameScore::default();
    total += names("Zentrix", "Zentrix", &list);
    total += names("Quorbit", "nothing", &list);
    assert_eq!(
        total,
        NameScore {
            expected: 1,
            right: 1,
            wrong: 1
        }
    );
}

/// Issue 1179, AC-4: a break in the same place as the reference's is right, and the ratio of
/// breaks found to expected is what the counts say.
#[test]
fn a_break_where_the_reference_has_one_is_right() {
    let reference = "We met on Monday. The plan is fine.\n\nNow the budget. It is too low.";
    let same = layout(reference, reference).breaks;
    assert_eq!(
        same,
        Counts {
            right: 1,
            found: 1,
            expected: 1
        }
    );
    assert_eq!(same.f1(), 1.0);

    let none = layout(
        "We met on Monday. The plan is fine. Now the budget. It is too low.",
        reference,
    );
    assert_eq!(
        none.breaks,
        Counts {
            right: 0,
            found: 0,
            expected: 1
        }
    );
    assert_eq!(none.breaks.f1(), 0.0);
}

/// Issue 1179, AC-4: a break one sentence away counts, two sentences away does not, and a
/// break is a break with or without the blank line.
#[test]
fn a_break_one_sentence_off_is_right_and_two_off_is_not() {
    let reference = "One. Two. Three.\n\nFour. Five. Six.";
    let one_off = layout("One. Two.\nThree. Four. Five. Six.", reference);
    assert_eq!(one_off.breaks.right, 1);
    let two_off = layout("One.\n\nTwo. Three. Four. Five. Six.", reference);
    assert_eq!(
        two_off.breaks,
        Counts {
            right: 0,
            found: 1,
            expected: 1
        }
    );
}

/// Issue 1179, AC-4: list items are not paragraphs, and words only one text has (a filler, a
/// fixed mishearing) neither score nor move a break.
#[test]
fn list_items_and_unshared_words_do_not_count_as_breaks() {
    let reference = "Eh, we need three things:\n- Milk.\n- Bread.\n- Eggs.";
    let cleaned = "We need three things:\n1. Milk.\n2. Bread.\n3. Eggs.";
    let score = layout(cleaned, reference);
    assert_eq!(
        score.breaks,
        Counts {
            right: 0,
            found: 0,
            expected: 0
        }
    );
    assert_eq!(score.breaks.f1(), 1.0);
    assert_eq!(
        score.stops,
        Counts {
            right: 3,
            found: 3,
            expected: 3
        }
    );

    let reference = "Hello team. Eh, the launch moved.\n\nAlso the demo is on Friday.";
    let cleaned = "Hello team. The launch moved.\n\nAlso, the demo is on Friday.";
    assert_eq!(layout(cleaned, reference).breaks.right, 1);
}

/// Issue 1179, AC-1: commas, full stops, question marks and capitals are scored on the words
/// both texts share.
#[test]
fn punctuation_and_capitals_are_scored_per_shared_word() {
    let reference = "¿Vienes mañana? Sí, a las tres.";
    let score = layout("vienes mañana. Sí a las tres.", reference);
    assert_eq!(
        score.questions,
        Counts {
            right: 0,
            found: 0,
            expected: 1
        }
    );
    assert_eq!(
        score.stops,
        Counts {
            right: 1,
            found: 2,
            expected: 1
        }
    );
    assert_eq!(
        score.commas,
        Counts {
            right: 0,
            found: 0,
            expected: 1
        }
    );
    assert_eq!(
        score.capitals,
        Counts {
            right: 1,
            found: 1,
            expected: 2
        }
    );

    let mut total = Layout::default();
    total += layout(reference, reference);
    total += layout(reference, reference);
    assert_eq!(
        total.questions,
        Counts {
            right: 2,
            found: 2,
            expected: 2
        }
    );
}
