//! The router of voice commands (specs/27-voice-commands, slice 2): R-1 to R-6, AC-1 and AC-2.
//! The transcripts go through the default dictionary first, as the live path will (R-2).

use std::time::{Duration, Instant};

use hyperme_core::commands::route::{Route, route};
use hyperme_core::dictionary::{Dictionary, NAME, Term, live, name_term};

/// The transcript after the dictionary, as the router sees it (R-2).
fn heard(dictionary: &Dictionary, transcript: &str) -> String {
    dictionary.apply(transcript).0
}

fn with_name() -> Dictionary {
    Dictionary::new(vec![name_term()])
}

fn command(text: &str) -> Route {
    Route::Command {
        text: text.to_owned(),
    }
}

/// AC-1 (R-2): the name first, with a greeting or not, in English and Spanish, routes the rest.
#[test]
fn the_name_in_the_first_words_routes_to_a_command() {
    let d = with_name();
    for (said, rest) in [
        (
            "Hyper, remind me to call the dentist tomorrow at 10",
            "remind me to call the dentist tomorrow at 10",
        ),
        (
            "Hey Hyper, remind me to call the dentist tomorrow at 10.",
            "remind me to call the dentist tomorrow at 10.",
        ),
        (
            "Oye Hyper, recuérdame llamar al dentista mañana a las 10",
            "recuérdame llamar al dentista mañana a las 10",
        ),
        ("¡Oye, Hyper! Apunta comprar pan.", "Apunta comprar pan."),
        ("hyper what's on today?", "what's on today?"),
        (
            "HYPER: create a ticket for this",
            "create a ticket for this",
        ),
        ("Hola, Hyper. ¿Qué tengo hoy?", "¿Qué tengo hoy?"),
        ("Hyper por favor, apunta leche", "apunta leche"),
        ("Hyper, please add milk", "add milk"),
        ("OK Hyper — add milk", "add milk"),
    ] {
        assert_eq!(
            route(&heard(&d, said), false, false),
            command(rest),
            "{said}"
        );
    }
}

/// AC-1 (R-3): no name, the name later in the sentence, or a word that only starts like it,
/// is pasted as dictation.
#[test]
fn anything_else_is_dictation() {
    let d = with_name();
    for said in [
        "remind me to call you on Monday",
        "I told them Hyper is our app name",
        "So the Hyper app is ours",
        "hyperlink this to the doc",
        "hypertension is a risk factor",
        "Hyper-local news is back",
        "Hyper's settings are open",
        "le dije a Hyper que no",
        "Hyper",
        "Hey Hyper.",
        "",
    ] {
        assert_eq!(
            route(&heard(&d, said), false, false),
            Route::Dictation,
            "{said:?}"
        );
    }
}

/// R-1, R-3: a command with nothing in it (the name alone, or the command key over silence or
/// only the name) is pasted as dictation, with or without a selection: nothing is lost and no
/// empty command or edit is sent on.
#[test]
fn an_empty_command_is_dictation() {
    let d = with_name();
    for said in [
        "Hyper",
        "Hey Hyper.",
        "Hyper, please",
        "Oye Hyper, por favor.",
        "",
        "  ",
    ] {
        for key in [false, true] {
            for selection in [false, true] {
                assert_eq!(
                    route(&heard(&d, said), key, selection),
                    Route::Dictation,
                    "{said:?} key={key} selection={selection}"
                );
            }
        }
    }
}

/// AC-1 (R-1): with the command key held, whatever was said is a command; a name said anyway is
/// still stripped.
#[test]
fn the_command_key_routes_whatever_was_said() {
    let d = with_name();
    for (said, rest) in [
        (
            "remind me to call the dentist tomorrow at 10",
            "remind me to call the dentist tomorrow at 10",
        ),
        (
            "recuérdame llamar al dentista",
            "recuérdame llamar al dentista",
        ),
        ("Hyper, add milk", "add milk"),
        (
            "I told them Hyper is our app name",
            "I told them Hyper is our app name",
        ),
    ] {
        assert_eq!(
            route(&heard(&d, said), true, false),
            command(rest),
            "{said}"
        );
    }
}

/// R-5 (spec 151, R-2): with a selection, a command is an edit of it; without the name or the
/// key, a selection changes nothing.
#[test]
fn a_selection_makes_a_command_an_edit() {
    let d = with_name();
    assert_eq!(
        route(&heard(&d, "Hyper, make this shorter"), false, true),
        Route::Edit {
            instruction: "make this shorter".into()
        }
    );
    assert_eq!(
        route(&heard(&d, "translate this to English"), true, true),
        Route::Edit {
            instruction: "translate this to English".into()
        }
    );
    assert_eq!(
        route(&heard(&d, "make this shorter"), false, true),
        Route::Dictation
    );
}

/// AC-2 (R-4): every default misheard form of the name routes, through the dictionary.
#[test]
fn each_default_misheard_form_routes() {
    let d = with_name();
    let term = name_term();
    assert_eq!(term.written, NAME);
    assert!(term.heard.len() >= 2);
    // "Háiper" also covers "Haiper": the matcher ignores accents.
    for form in term.heard.iter().map(String::as_str).chain(["Haiper"]) {
        for said in [
            format!("{form}, add milk"),
            format!("Hey {form} add milk"),
            format!("Oye {}, add milk", form.to_uppercase()),
        ] {
            assert_eq!(
                route(&heard(&d, &said), false, false),
                command("add milk"),
                "{said}"
            );
        }
    }
}

/// AC-2 (R-4): removing a heard form on the Dictionary page stops it routing; the others still
/// do.
#[test]
fn removing_a_heard_form_stops_it_routing() {
    let mut term = name_term();
    let removed = term.heard.remove(0);
    let kept = term.heard[0].clone();
    let d = Dictionary::new(vec![term]);
    assert_eq!(
        route(&heard(&d, &format!("{removed}, add milk")), false, false),
        Route::Dictation
    );
    assert_eq!(
        route(&heard(&d, &format!("{kept}, add milk")), false, false),
        command("add milk")
    );
    // Without the entry at all, only the name as written routes.
    let none = Dictionary::new(vec![Term {
        written: "LangChain".into(),
        heard: vec!["lang chain".into()],
    }]);
    assert_eq!(
        route(&heard(&none, &format!("{removed}, add milk")), false, false),
        Route::Dictation
    );
    assert_eq!(
        route(&heard(&none, "Hyper, add milk"), false, false),
        command("add milk")
    );
}

/// AC-2 (R-4): the default entry is an ordinary entry: it parses back from the dictionary file
/// and the Dictionary page can edit it.
#[test]
fn the_name_entry_round_trips_through_the_file() {
    let d = with_name();
    assert_eq!(Dictionary::parse(&d.to_text()).terms(), &[name_term()]);
    assert_eq!(Dictionary::check(&[name_term()]), Ok(()));
}

fn mine_jaiper() -> Dictionary {
    Dictionary::new(vec![Term {
        written: NAME.to_owned(),
        heard: vec!["Jaiper".to_owned()],
    }])
}

/// Issue 607, AC-1: a user's own entry for the name adds to the built-in mishearings; both its
/// heard forms and the built-in ones route. AC-4: the name in mid-sentence still never routes.
#[test]
fn a_users_own_name_entry_adds_to_the_built_in_forms() {
    let d = live(&mine_jaiper());
    for said in [
        "Háiper, recuérdame comprar pan",
        "Jaiper, recuérdame comprar pan",
    ] {
        assert_eq!(
            route(&heard(&d, said), false, false),
            command("recuérdame comprar pan"),
            "{said}"
        );
    }
    assert_eq!(
        route(&heard(&d, "le dije a Jaiper que no"), false, false),
        Route::Dictation
    );
}

/// Issue 607, AC-2: the forms Spanish speech writes for the name route with no entry of the
/// user's own.
#[test]
fn the_spanish_forms_of_the_name_route() {
    let d = live(&Dictionary::default());
    for form in ["Jaiper", "Jáiper", "Aiper", "Hayper"] {
        let said = format!("{form}, add milk");
        assert_eq!(
            route(&heard(&d, &said), false, false),
            command("add milk"),
            "{said}"
        );
    }
}

/// Issue 607, AC-3: the built-in forms are joined only in the live dictionary, never written
/// into the user's stored entry (which the Dictionary page lists), and without their entry the
/// built-in forms still route.
#[test]
fn the_stored_name_entry_stays_as_written() {
    let stored = mine_jaiper();
    let merged = live(&stored);
    assert_eq!(stored.terms()[0].heard, ["Jaiper"]);
    let name = merged.terms().iter().find(|t| t.written == NAME).unwrap();
    assert!(name.heard.iter().any(|h| h == "Háiper"), "{name:?}");
    assert_eq!(
        route(
            &heard(&live(&Dictionary::default()), "Háiper, add milk"),
            false,
            false
        ),
        command("add milk")
    );
}

/// R-6: the router reads at most the first few words, so its cost does not grow with the
/// dictation. The structure is what this test holds; the time bound is loose so a loaded
/// machine or a debug build cannot make it flaky.
#[test]
fn the_router_reads_only_the_first_words() {
    let long = "and then we went over the plan for the week again ".repeat(40);
    let short = "Hey Hyper, recuérdame llamar al dentista mañana a las 10";
    // A long dictation is still routed by its first words.
    assert_eq!(route(&long, false, false), Route::Dictation);
    assert_eq!(
        route(&format!("Hyper, {long}"), false, false),
        command(long.trim_end())
    );
    let runs = 200;
    for transcript in [long.as_str(), short] {
        let start = Instant::now();
        for i in 0..runs {
            std::hint::black_box(route(
                std::hint::black_box(transcript),
                i % 2 == 0,
                i % 3 == 0,
            ));
        }
        // The budget is 1 ms; allow ten times that so only a real regression fails.
        let each = start.elapsed() / runs;
        assert!(each < Duration::from_millis(10), "{each:?} per call");
    }
}
