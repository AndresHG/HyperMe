//! Voice edits, slice 1: the pure rules of an edit (specs/151-voice-edits/spec.md): the length
//! limit, the deadline, the not-an-edit marker, and how the model's answer is fitted back where
//! the selection was. Tests cite the acceptance criteria.

use std::path::Path;
use std::time::Duration;

use hyperme_core::commands::route::{Route, route};
use hyperme_core::config::{Config, DEFAULT_CONFIG};
use hyperme_core::dictionary::{Dictionary, name_term};
use hyperme_core::edit::{Answer, Length, MARKER, deadline, fit, length, words};

fn config() -> Config {
    Config::default()
}

/// AC-7 (R-10): a selection over the limit is refused with its word count, at the limit it is
/// not.
#[test]
fn ac7_a_selection_over_the_limit_is_too_long() {
    let edit = config().edit;
    assert_eq!(edit.max_words, 2000);
    let at_limit = "word ".repeat(2000);
    let over = "word ".repeat(2001);
    assert_eq!(length(&at_limit, &edit), Length::Fits(2000));
    assert_eq!(length(&over, &edit), Length::TooLong(2001));
    assert_eq!(words("  Hola,\nmundo  y\tmás. "), 4);
    assert_eq!(words(""), 0);
}

/// R-24: 3 s plus 1 s per 100 words, at most 20 s.
#[test]
fn the_deadline_grows_with_the_selection_up_to_a_cap() {
    let edit = config().edit;
    assert_eq!(deadline(0, &edit), Duration::from_millis(3000));
    assert_eq!(deadline(50, &edit), Duration::from_millis(3500));
    assert_eq!(deadline(100, &edit), Duration::from_millis(4000));
    assert_eq!(deadline(1000, &edit), Duration::from_millis(13_000));
    assert_eq!(deadline(2000, &edit), Duration::from_millis(20_000));
    assert_eq!(deadline(100_000, &edit), Duration::from_millis(20_000));
}

/// AC-10 (R-16): the marker alone, with white space around it, means not an edit.
#[test]
fn ac10_the_marker_means_not_an_edit() {
    assert_eq!(fit(MARKER, "some text"), Answer::NotAnEdit);
    assert_eq!(
        fit(&format!("\n {MARKER} \n"), "some text"),
        Answer::NotAnEdit
    );
    // Text that only mentions the marker is an edit like any other.
    assert_eq!(
        fit(&format!("{MARKER} or not"), "x"),
        Answer::Text(format!("{MARKER} or not"))
    );
}

/// R-25: an empty answer is never pasted over the selection.
#[test]
fn an_empty_answer_is_not_pasted() {
    assert_eq!(fit("", "text"), Answer::Empty);
    assert_eq!(fit("  \n ", "text"), Answer::Empty);
}

/// R-11, R-14: wrapping quotes or a code fence the model added are dropped, and the selection's
/// outer white space is put back, so the replacement fits where the selection was.
#[test]
fn quotes_and_fences_the_model_added_are_stripped_and_outer_space_restored() {
    assert_eq!(
        fit("\"Short text.\"", "  A much longer text.\n"),
        Answer::Text("  Short text.\n".to_owned())
    );
    assert_eq!(
        fit("“Texto corto.”", "Un texto largo."),
        Answer::Text("Texto corto.".to_owned())
    );
    assert_eq!(
        fit("```\n- one\n- two\n```", "one, two"),
        Answer::Text("- one\n- two".to_owned())
    );
    assert_eq!(
        fit("```markdown\n- one\n```", "one"),
        Answer::Text("- one".to_owned())
    );
    // The answer's own outer space is replaced by the selection's.
    assert_eq!(
        fit("\n\nShorter.\n\n", "Longer one."),
        Answer::Text("Shorter.".to_owned())
    );
}

/// R-11: quotes or a fence the selection had are kept.
#[test]
fn quotes_and_fences_the_selection_had_are_kept() {
    assert_eq!(
        fit("\"Hi there.\"", "\"Hello there, friend.\""),
        Answer::Text("\"Hi there.\"".to_owned())
    );
    assert_eq!(
        fit("```\nlet a = 1;\n```", "```\nlet a=1;\n```"),
        Answer::Text("```\nlet a = 1;\n```".to_owned())
    );
    // Quotes inside the text, not wrapping it, stay.
    assert_eq!(
        fit("He said \"no\" and \"yes\"", "He said no and yes"),
        Answer::Text("He said \"no\" and \"yes\"".to_owned())
    );
}

/// AC-3 (R-5, amended 29 November 2026): the name's heard forms go through the default
/// dictionary and the spec 27 router, which routes them to an edit when text is selected;
/// words that only start like the name do not.
#[test]
fn ac3_heard_forms_of_the_name_route_to_an_edit_with_a_selection() {
    let dictionary = Dictionary::new(vec![name_term()]);
    let routed = |said: &str| route(&dictionary.apply(said).0, false, true);
    for (said, instruction) in [
        ("Hyper, make this shorter", "make this shorter"),
        ("Háiper, make this shorter", "make this shorter"),
        ("Hiper hazlo más corto", "hazlo más corto"),
        ("hyper: translate to English", "translate to English"),
    ] {
        assert_eq!(
            routed(said),
            Route::Edit {
                instruction: instruction.to_owned()
            },
            "{said}"
        );
    }
    for said in [
        "hyperlink this",
        "hypertension is common",
        "make this shorter",
    ] {
        assert_eq!(routed(said), Route::Dictation, "{said}");
    }
}

/// The `[edit]` section: optional in an older file, with the design's defaults, and its
/// values checked.
#[test]
fn the_edit_section_is_optional_and_checked() {
    let edit = config().edit;
    assert_eq!(edit.prompt, "edit-v1");
    assert_eq!(
        (
            edit.deadline_ms,
            edit.deadline_ms_per_100_words,
            edit.deadline_max_ms,
            edit.copy_wait_ms
        ),
        (3000, 1000, 20_000, 150)
    );
    let start = DEFAULT_CONFIG.find("[edit]").unwrap();
    let end = start + DEFAULT_CONFIG[start..].find("\n\n# Your own MCP").unwrap();
    let older = format!("{}{}", &DEFAULT_CONFIG[..start], &DEFAULT_CONFIG[end..]);
    let parsed = Config::parse(&older, Path::new("config.toml")).unwrap();
    assert_eq!(parsed.edit, edit);

    let bad = DEFAULT_CONFIG.replace("copy_wait_ms = 150", "copy_wait_ms = 5");
    let error = Config::parse(&bad, Path::new("config.toml"))
        .unwrap_err()
        .to_string();
    assert!(error.contains("edit.copy_wait_ms"), "{error}");
    let bad = DEFAULT_CONFIG.replace("deadline_max_ms = 20000", "deadline_max_ms = 1000");
    assert!(Config::parse(&bad, Path::new("config.toml")).is_err());
}

/// Review of PR 320: a selection of only white space is nothing to edit; it never doubles.
#[test]
fn a_white_space_selection_gives_no_text() {
    assert_eq!(fit("Something.", "  \n "), Answer::Empty);
    assert_eq!(fit("Something.", ""), Answer::Empty);
}
