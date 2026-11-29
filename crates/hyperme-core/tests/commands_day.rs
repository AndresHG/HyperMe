//! Spec 271 slice 2 (#311): the day rows of the keyword table (spec 27, R-8b). A day question
//! is answered on the Mac from the morning card (spec 271, R-6, AC-4); a day word only lets the
//! answers model ask for the day (R-15, AC-7).

use std::path::Path;

use hyperme_core::commands::day::DayRows;
use hyperme_core::config::{Config, DEFAULT_CONFIG};

fn rows() -> DayRows {
    let config = Config::parse(DEFAULT_CONFIG, Path::new("config.toml")).unwrap();
    DayRows::new(&config.commands.day)
}

/// AC-4 (R-6): every day question row, in English and Spanish, as written, capitalised, and
/// with "?" or "¿…?", is a day question.
#[test]
fn every_day_question_row_is_a_day_question_in_any_dress() {
    let config = Config::parse(DEFAULT_CONFIG, Path::new("config.toml")).unwrap();
    let day = &config.commands.day;
    assert!(day.questions.iter().any(|q| q == "what's on today"));
    assert!(day.questions.iter().any(|q| q == "qué tengo hoy"));
    let rows = DayRows::new(day);
    for q in &day.questions {
        let mut capital = q.clone();
        capital[..1].make_ascii_uppercase();
        for said in [
            q.clone(),
            format!("{capital}?"),
            format!("¿{q}?"),
            format!("{q}."),
        ] {
            assert!(rows.is_day_question(&said), "{said:?}");
        }
    }
    // Accents never matter: "que tengo hoy" is "qué tengo hoy".
    assert!(rows.is_day_question("Que tengo hoy"));
    assert!(rows.is_day_question("What's on today?"));
}

/// AC-4 (R-6): a question that only mentions the day is not a day question; it goes to the
/// answers model with a day word.
#[test]
fn a_question_about_another_day_is_not_the_day_card() {
    let rows = rows();
    for said in [
        "what's on tomorrow?",
        "what's on today after lunch?",
        "¿qué tengo mañana?",
    ] {
        assert!(!rows.is_day_question(said), "{said:?}");
        assert!(rows.has_day_word(said), "{said:?}");
    }
}

/// AC-7 (R-15): day words are whole words anywhere, in either language; a question with none
/// offers no day context.
#[test]
fn day_words_are_whole_words_in_either_language() {
    let rows = rows();
    for said in [
        "what do I have after lunch?",
        "¿tengo reuniones mañana?",
        "Am I free this afternoon?",
        "¿Qué hay en el calendario esta semana?",
    ] {
        assert!(rows.has_day_word(said), "{said:?}");
    }
    for said in [
        "what is the capital of Peru?",
        "how do I say freedom in French?",
        "¿cuánto es 12 por 7?",
    ] {
        assert!(!rows.has_day_word(said), "{said:?}");
    }
}

/// R-8b: the rows live in config; a file without `[commands.day]` gets the defaults.
#[test]
fn a_config_without_day_rows_gets_the_defaults() {
    let before: String = DEFAULT_CONFIG
        .split("[commands.day]")
        .next()
        .unwrap()
        .to_owned()
        + DEFAULT_CONFIG
            .split("[commands.day]")
            .nth(1)
            .unwrap()
            .split_once("\n[")
            .map_or(String::new(), |(_, rest)| format!("\n[{rest}"))
            .as_str();
    assert!(!before.contains("[commands.day]"));
    let config = Config::parse(&before, Path::new("config.toml")).unwrap();
    assert!(DayRows::new(&config.commands.day).is_day_question("what's on today?"));
}

/// R-8b (review of PR 325): an empty list, a blank row or the same row twice is refused, and
/// the message names `commands.day`.
#[test]
fn bad_day_rows_are_refused() {
    let questions = "questions = [\n  \"what's on today\"";
    let words = "words = [\n  \"today\"";
    assert!(DEFAULT_CONFIG.contains(questions) && DEFAULT_CONFIG.contains(words));
    let start = DEFAULT_CONFIG.find(questions).unwrap();
    let end = start + DEFAULT_CONFIG[start..].find("]\n").unwrap() + 2;
    for text in [
        DEFAULT_CONFIG.replacen(words, "words = [\n  \"\", \"today\"", 1),
        DEFAULT_CONFIG.replacen(
            questions,
            "questions = [\n  \"What's on today?\", \"what's on today\"",
            1,
        ),
        format!(
            "{}questions = []\n{}",
            &DEFAULT_CONFIG[..start],
            &DEFAULT_CONFIG[end..]
        ),
    ] {
        let message = Config::parse(&text, Path::new("config.toml"))
            .unwrap_err()
            .to_string();
        assert!(message.contains("commands.day"), "{message}");
    }
}

/// R-6: the common ways of asking for the day are day questions.
#[test]
fn common_phrasings_of_the_day_question() {
    let rows = rows();
    for said in [
        "What is on today?",
        "What's on for today?",
        "What do I have on today?",
        "¿Qué tengo para hoy?",
    ] {
        assert!(rows.is_day_question(said), "{said:?}");
    }
}
