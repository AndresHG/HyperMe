//! The router of voice commands (specs/27-voice-commands, slice 2): R-1 to R-6, AC-1 and AC-2.
//! The transcripts go through the default dictionary first, as the live path will (R-2).

use std::time::{Duration, Instant};

use hyperme_core::commands::route::{Route, route};
use hyperme_core::dictionary::{Dictionary, NAME, Term, key, live, name_term};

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

/// Spec 12, R-24: a polite word first is dropped with the command key as it is after the name, so
/// "please remember that …" starts with "remember".
#[test]
fn a_polite_word_first_is_dropped_with_the_command_key() {
    let ana = "recuerda que Ana prefiere llamadas";
    let alex = "remember that Alex prefers calls";
    for (said, text) in [
        (format!("Por favor, {ana}"), ana),
        (format!("Please {alex}"), alex),
        (alex.to_owned(), alex),
    ] {
        assert_eq!(route(&said, true, false), command(text), "{said}");
        assert_eq!(route(&said, false, false), Route::Dictation, "{said}");
    }
    assert_eq!(route("Please.", true, false), Route::Dictation);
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
    // "Háiper" also covers "Haiper", and "Jaiper" covers "Jáiper": the matcher ignores accents.
    for form in term
        .heard
        .iter()
        .map(String::as_str)
        .chain(["Haiper", "Jáiper"])
    {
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

/// Issue 607, AC-1 and AC-3: removing a heard form the user added on the Dictionary page stops
/// it routing; the built-in forms still route.
#[test]
fn removing_a_heard_form_stops_it_routing() {
    // "Zorp" is outside the name's sound pattern (issue 1021, AC-3), so only the user's heard
    // form routes it.
    let added = live(&mine(NAME, &["Zorp"]));
    assert_eq!(
        route(&heard(&added, "Zorp, add milk"), false, false),
        command("add milk")
    );
    for removed in [live(&mine(NAME, &[])), live(&Dictionary::default())] {
        assert_eq!(
            route(&heard(&removed, "Zorp, add milk"), false, false),
            Route::Dictation
        );
        assert_eq!(
            route(&heard(&removed, "Háiper, add milk"), false, false),
            command("add milk")
        );
    }
}

/// AC-2 (R-4): the default entry is an ordinary entry: it parses back from the dictionary file
/// and the Dictionary page can edit it.
#[test]
fn the_name_entry_round_trips_through_the_file() {
    let d = with_name();
    assert_eq!(Dictionary::parse(&d.to_text()).terms(), &[name_term()]);
    assert_eq!(Dictionary::check(&[name_term()]), Ok(()));
}

fn mine(written: &str, heard: &[&str]) -> Dictionary {
    Dictionary::new(vec![Term {
        written: written.to_owned(),
        heard: heard.iter().map(|h| (*h).to_owned()).collect(),
    }])
}

/// Issue 607, AC-1: a user's own entry for the name adds to the built-in mishearings; both its
/// heard forms and the built-in ones route.
#[test]
fn a_users_own_name_entry_adds_to_the_built_in_forms() {
    let d = live(&mine(NAME, &["Jaiper"]));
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
}

/// Issue 607, AC-1: a user's entry for the name in another case ("hyper") is the same entry:
/// it gains the built-in forms and is not doubled.
#[test]
fn a_users_name_entry_in_another_case_merges() {
    let d = live(&mine("hyper", &["Jyper"]));
    let names: Vec<_> = d
        .terms()
        .iter()
        .filter(|t| key(&t.written) == key(NAME))
        .collect();
    assert_eq!(names.len(), 1, "{names:?}");
    for said in ["Háiper, add milk", "Jyper, add milk"] {
        assert_eq!(
            route(&heard(&d, said), false, false),
            command("add milk"),
            "{said}"
        );
    }
}

/// Issue 607, AC-3: the live entry for the name is the user's as they wrote it, their heard
/// forms first, with the built-in forms after them.
#[test]
fn the_stored_name_entry_stays_as_written() {
    let merged = live(&mine(NAME, &["Jyper"]));
    let name = merged.terms().iter().find(|t| t.written == NAME).unwrap();
    assert_eq!(name.heard[0], "Jyper");
    assert_eq!(name.heard[1..], name_term().heard[..]);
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

/// Issue 722, AC-2 (the owner, 8 December 2026: "Yes, both names"): "HyperMe, …" starts a
/// command as "Hyper, …" does, spoken (through the dictionary) or typed, with a greeting or not,
/// in any case; with a selection it is an edit. Words that only start like it stay dictation.
#[test]
fn issue722_the_full_name_starts_a_command_too() {
    let d = with_name();
    for (said, rest) in [
        ("HyperMe, add milk", "add milk"),
        ("hyperme add milk", "add milk"),
        ("Hey HyperMe, what's on today?", "what's on today?"),
        ("Oye HyperMe, apunta leche", "apunta leche"),
        (
            "HYPERME: create a ticket for this",
            "create a ticket for this",
        ),
    ] {
        assert_eq!(
            route(&heard(&d, said), false, false),
            command(rest),
            "{said}"
        );
        assert_eq!(route(said, false, false), command(rest), "typed {said}");
    }
    assert_eq!(
        route("HyperMe, make this shorter", false, true),
        Route::Edit {
            instruction: "make this shorter".to_owned()
        }
    );
    for said in [
        "HyperMe's settings are open",
        "I told them HyperMe is our app",
        "HyperMeter readings are in",
        "HyperMe",
    ] {
        assert_eq!(
            route(&heard(&d, said), false, false),
            Route::Dictation,
            "{said}"
        );
    }
}

/// Issue 1021, AC-3: a first word the speech wrote with the name's sound (a near form no list
/// holds, such as "Kyper") starts a command when a pause mark follows it or a greeting comes
/// before it, through the dictionary or typed, and with a selection it is an edit.
#[test]
fn issue1021_a_near_form_of_the_name_starts_a_command() {
    let d = live(&Dictionary::default());
    for (said, rest) in [
        ("Kyper, apunta comprar pan", "apunta comprar pan"),
        ("Gaiper, ¿qué tengo hoy?", "¿qué tengo hoy?"),
        ("Haipper, add milk", "add milk"),
        ("Hyber: what's on today?", "what's on today?"),
        ("Oye Jáibar, apunta leche", "apunta leche"),
        ("Hey Cyper, add milk", "add milk"),
        ("Iper, recuérdame llamar a mamá", "recuérdame llamar a mamá"),
        ("Hypers, add milk", "add milk"),
    ] {
        assert_eq!(
            route(&heard(&d, said), false, false),
            command(rest),
            "{said}"
        );
    }
    assert_eq!(
        route("Kyper, make this shorter", false, true),
        Route::Edit {
            instruction: "make this shorter".to_owned()
        }
    );
}

/// Issue 1021, AC-3: ordinary first words never route. Real words with the name's shape are
/// excluded, a near form with no pause after it and no greeting before it is not the name, close
/// words outside the pattern stay out, the near form later in the sentence or alone is
/// dictation, and a word that only starts like it is not the name; with a selection too.
#[test]
fn issue1021_ordinary_first_words_stay_dictation() {
    let d = live(&Dictionary::default());
    for said in [
        "Kipper for breakfast again",
        "Gipper was his nickname",
        "Jibber jabber all day",
        "Hipper than ever",
        "Piper called this morning",
        "Viper is the name of the car",
        "Wiper blades need changing",
        "Hiker trails are closed",
        "Hamper of food arrived",
        "Paper, scissors, rock",
        "Pepper and salt",
        "Upper case only",
        "Diaper bag is in the car",
        "Hype is real",
        "Hip hop all night",
        "Kyperfield is a town",
        "le dije a Kyper que no",
        "Kyper",
        "Oye Kyper.",
        "Typer is a word too",
        "Cyber security is our priority",
        "Cyber, then cloud, then AI",
        "Cyber Monday deals end tonight",
        "Kyber, the new standard, ships",
        "Ciber, el de la esquina, cerró",
        "Hipar, eso es lo que hace",
        "Jaipur, India, in March",
        "Kyper apunta comprar pan",
        "Hyber what's on today?",
    ] {
        for selection in [false, true] {
            assert_eq!(
                route(&heard(&d, said), false, selection),
                Route::Dictation,
                "{said:?} selection={selection}"
            );
        }
    }
}

/// Issue 969 (issue 1021, AC-4): the full name as the speech writes it, joined, hyphenated or
/// as two words before a pause, starts a command with no "me" left over; a Spanish "me" after a
/// comma stays with the command.
#[test]
fn issue969_the_full_name_as_speech_writes_it() {
    let d = live(&Dictionary::default());
    for (said, rest) in [
        (
            "HyperMe, add buy oat milk to my list",
            "add buy oat milk to my list",
        ),
        (
            "Hyper-me, add buy oat milk to my list",
            "add buy oat milk to my list",
        ),
        (
            "Hyper me, add buy oat milk to my list",
            "add buy oat milk to my list",
        ),
        ("Hey Hyper me: what's on today?", "what's on today?"),
        ("Hyper, me apuntas leche", "me apuntas leche"),
        ("Hyper me apuntas leche", "me apuntas leche"),
    ] {
        assert_eq!(
            route(&heard(&d, said), false, false),
            command(rest),
            "{said}"
        );
    }
    for said in ["Hyper-me", "Hyper me.", "Hyper-meter readings are in"] {
        assert_eq!(
            route(&heard(&d, said), false, false),
            Route::Dictation,
            "{said}"
        );
    }
}
