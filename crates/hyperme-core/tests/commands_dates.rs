//! The date check of a command (specs/27-voice-commands, R-11 as amended 29 November 2026): a
//! date is kept only when its words were said, and the reader's own value wins only when it
//! understood the whole phrase. Tests cite AC-6 on spec 27 and AC-6c on issue #281.

use hyperme_core::commands::dates::{self, DateCheck, check_dates};
use hyperme_core::tasks::DayRules;
use serde_json::json;
use time::PrimitiveDateTime;
use time::macros::datetime;

/// Thursday 26 November 2026, 09:00, the Mac's local time.
const NOW: PrimitiveDateTime = datetime!(2026-11-26 09:00);

fn read(words: &str, now: PrimitiveDateTime) -> Option<String> {
    dates::resolve(words, now).map(|s| s.to_string())
}

/// AC-6 (R-11): whole phrases in English and Spanish resolve on the Mac's calendar.
#[test]
fn whole_phrases_resolve() {
    let cases = [
        ("tomorrow at 10", "2026-11-27T10:00"),
        ("mañana a las 10", "2026-11-27T10:00"),
        ("mañana a las 5 de la tarde", "2026-11-27T17:00"),
        ("mañana por la mañana", "2026-11-27"),
        ("Friday at 3pm", "2026-11-27T15:00"),
        ("el lunes", "2026-11-30"),
        ("on Thursday", "2026-12-03"),
        ("pasado mañana", "2026-11-28"),
        ("the day after tomorrow at 9:30", "2026-11-28T09:30"),
        ("today", "2026-11-26"),
        ("hoy a las 10 y media", "2026-11-26T10:30"),
        ("in 3 days", "2026-11-29"),
        ("en dos días", "2026-11-28"),
        ("in a week", "2026-12-03"),
        ("at noon", "2026-11-26T12:00"),
    ];
    for (words, expected) in cases {
        assert_eq!(read(words, NOW).as_deref(), Some(expected), "{words}");
    }
}

/// AC-6c: "this <weekday>" is the coming one, today when today is that day; "next <weekday>",
/// "el próximo viernes" and "el viernes que viene" are the next one after today, like the bare
/// weekday.
#[test]
fn this_and_next_weekday() {
    let cases = [
        ("this Friday", "2026-11-27"),
        ("este viernes", "2026-11-27"),
        ("this Thursday", "2026-11-26"),
        ("este jueves", "2026-11-26"),
        ("next Friday", "2026-11-27"),
        ("el próximo viernes", "2026-11-27"),
        ("el viernes que viene", "2026-11-27"),
        ("next Thursday", "2026-12-03"),
        ("Thursday", "2026-12-03"),
    ];
    for (words, expected) in cases {
        assert_eq!(read(words, NOW).as_deref(), Some(expected), "{words}");
    }
}

/// AC-6c: 12am is midnight and 12:30am half past it; 12pm is noon.
#[test]
fn twelve_am_is_midnight() {
    assert_eq!(
        read("tomorrow at 12am", NOW).as_deref(),
        Some("2026-11-27T00:00")
    );
    assert_eq!(
        read("tomorrow at 12:30am", NOW).as_deref(),
        Some("2026-11-27T00:30")
    );
    assert_eq!(
        read("tomorrow at 12pm", NOW).as_deref(),
        Some("2026-11-27T12:00")
    );
}

/// AC-6c: a phrase the reader understood only in part, or with two days or two times, is not
/// read; the model's value is used instead.
#[test]
fn part_of_a_phrase_is_not_read() {
    for words in [
        "Friday the 4th",
        "in two weeks on Friday",
        "next week",
        "the week after next",
        "when the report is ready",
        "por la mañana",
        "tomorrow or Friday",
        "at 10 or at 11",
        "soon",
        "",
    ] {
        assert_eq!(read(words, NOW), None, "{words}");
    }
}

/// AC-6c: everything is on the Mac's local calendar and wall clock, through `now`: around
/// midnight, across a daylight-saving change, and in another time zone the words give the same
/// local answer.
#[test]
fn midnight_daylight_saving_and_zone() {
    // A minute before midnight: tomorrow is the next date; a time already past is tomorrow.
    let late = datetime!(2026-11-26 23:59);
    assert_eq!(read("tomorrow", late).as_deref(), Some("2026-11-27"));
    assert_eq!(read("at 10", late).as_deref(), Some("2026-11-27T10:00"));
    // Just after midnight: today is the new date, and 10:00 is still to come.
    let early = datetime!(2026-11-27 00:01);
    assert_eq!(
        read("today at 10", early).as_deref(),
        Some("2026-11-27T10:00")
    );
    assert_eq!(read("at 10", early).as_deref(), Some("2026-11-27T10:00"));
    // Europe/Madrid springs forward on Sunday 29 March 2026 at 02:00; the local time said is
    // kept as said, and the date does not slip.
    let saturday = datetime!(2026-03-28 22:00);
    assert_eq!(
        read("tomorrow at 2:30", saturday).as_deref(),
        Some("2026-03-29T02:30")
    );
    assert_eq!(read("el domingo", saturday).as_deref(), Some("2026-03-29"));
    // In Tokyo it is already Friday morning when Madrid is Thursday evening: "tomorrow" follows
    // the Mac's own local date.
    let tokyo = datetime!(2026-11-27 07:00);
    assert_eq!(read("tomorrow", tokyo).as_deref(), Some("2026-11-28"));
}

/// AC-6 (R-11, spec 92 Day start): the day words count from the day the task list is on, which
/// before the day start (04:00 by default) is the date before the clock's. At 00:25 on Saturday
/// 5 December "tomorrow" is Saturday 5 and "today" Friday 4; at 04:01 they are Sunday 6 and
/// Saturday 5. A time alone is still the next time the clock shows it.
#[test]
fn day_words_count_from_the_day_start() {
    let rules = DayRules::default();
    let read_on = |words: &str, now: PrimitiveDateTime| {
        dates::resolve_on(words, now, &rules, dates::Reading::Task).map(|s| s.to_string())
    };
    let night = datetime!(2026-12-05 00:25);
    assert_eq!(read_on("tomorrow", night).as_deref(), Some("2026-12-05"));
    assert_eq!(read_on("mañana", night).as_deref(), Some("2026-12-05"));
    assert_eq!(read_on("today", night).as_deref(), Some("2026-12-04"));
    assert_eq!(
        read_on("pasado mañana", night).as_deref(),
        Some("2026-12-06")
    );
    assert_eq!(read_on("el sábado", night).as_deref(), Some("2026-12-05"));
    assert_eq!(read_on("this Friday", night).as_deref(), Some("2026-12-04"));
    assert_eq!(read_on("in 3 days", night).as_deref(), Some("2026-12-07"));
    assert_eq!(
        read_on("tomorrow at 10", night).as_deref(),
        Some("2026-12-05T10:00")
    );
    assert_eq!(read_on("at 10", night).as_deref(), Some("2026-12-05T10:00"));
    let morning = datetime!(2026-12-05 04:01);
    assert_eq!(read_on("tomorrow", morning).as_deref(), Some("2026-12-06"));
    assert_eq!(read_on("today", morning).as_deref(), Some("2026-12-05"));
    // check_dates reads the same way.
    let arguments = json!({"tasks": [{"title": "This", "day": "tomorrow"}]});
    let checked = check_dates(&arguments, "remind me about this tomorrow", night, &rules);
    assert_eq!(
        checked[0].check,
        DateCheck::WordsOnly("2026-12-05".to_owned())
    );
}

/// AC-6 (R-11 as amended 5 December 2026, spec 92 Day start): a time before the day start is the
/// night at the end of the day named. At 01:00 on Saturday 5 December the list is still on Friday:
/// "today at 2" and "hoy a las 2" are the coming 02:00 on Saturday, not 23 hours ago, and
/// "tomorrow at 1am" is the night after Saturday, not this minute; "today at 10" is the coming
/// 10:00, not a time already past.
#[test]
fn a_time_before_the_day_start_is_the_night_after_the_day() {
    let rules = DayRules::default();
    let read_on = |words: &str| {
        dates::resolve_on(
            words,
            datetime!(2026-12-05 01:00),
            &rules,
            dates::Reading::Task,
        )
        .map(|s| s.to_string())
    };
    assert_eq!(read_on("today at 2").as_deref(), Some("2026-12-05T02:00"));
    assert_eq!(read_on("hoy a las 2").as_deref(), Some("2026-12-05T02:00"));
    assert_eq!(
        read_on("tomorrow at 1am").as_deref(),
        Some("2026-12-06T01:00")
    );
    assert_eq!(read_on("today at 10").as_deref(), Some("2026-12-05T10:00"));
    assert_eq!(read_on("at 2").as_deref(), Some("2026-12-05T02:00"));
}

/// AC-6 (R-11 as amended 5 December 2026): the least surprising reading around the day start,
/// as a table of phrase, moment said and value. Outside the after-midnight window (midnight to
/// 04:00) a day word with a time keeps its calendar meaning.
#[test]
fn day_start_table() {
    let rules = DayRules::default();
    let cases = [
        (
            "tomorrow at 1am",
            datetime!(2026-12-03 15:00),
            "2026-12-04T01:00",
        ),
        (
            "tomorrow at 3am",
            datetime!(2026-12-04 21:00),
            "2026-12-05T03:00",
        ),
        (
            "tomorrow at 1am",
            datetime!(2026-12-05 01:00),
            "2026-12-06T01:00",
        ),
        (
            "today at 2",
            datetime!(2026-12-05 01:00),
            "2026-12-05T02:00",
        ),
        (
            "today at 10",
            datetime!(2026-12-05 01:00),
            "2026-12-05T10:00",
        ),
        ("tomorrow", datetime!(2026-12-05 00:25), "2026-12-05"),
        (
            "tomorrow at 9am",
            datetime!(2026-12-05 00:25),
            "2026-12-05T09:00",
        ),
        ("today", datetime!(2026-12-05 00:25), "2026-12-04"),
        (
            "tomorrow at 9am",
            datetime!(2026-12-05 04:01),
            "2026-12-06T09:00",
        ),
        (
            "today at 2",
            datetime!(2026-12-04 15:00),
            "2026-12-04T02:00",
        ),
    ];
    for (words, now, expected) in cases {
        let read =
            dates::resolve_on(words, now, &rules, dates::Reading::Task).map(|s| s.to_string());
        assert_eq!(read.as_deref(), Some(expected), "{words} at {now}");
    }
}

/// AC-6c (R-11, R-30): a date is kept only when its words were said. No words with a model date,
/// or words that are not in the transcript, keep no date at all.
#[test]
fn an_unsaid_date_is_dropped() {
    let arguments = json!({"tasks": [
        {"title": "Call the dentist", "day_iso": "2026-11-27"},
        {"title": "Send the form", "day": "on Friday", "day_iso": "2026-11-27"},
        {"title": "Buy milk", "due": "tomorrow at 10", "due_iso": "2026-11-27T10:00"},
    ]});
    let checked = check_dates(
        &arguments,
        "add call the dentist, send the form and buy milk tomorrow at 10",
        NOW,
        &DayRules::default(),
    );
    let fields: Vec<(&str, &DateCheck)> = checked
        .iter()
        .map(|d| (d.field.as_str(), &d.check))
        .collect();
    assert_eq!(
        fields,
        [(
            "/tasks/2/due",
            &DateCheck::Agree("2026-11-27T10:00".to_owned())
        )]
    );
}

/// AC-6c: words said but read only in part keep the model's value; case and accents do not stop
/// the transcript match.
#[test]
fn a_partly_read_phrase_keeps_the_model_value() {
    let arguments = json!({"day": "viernes 4", "day_iso": "2026-12-04"});
    let checked = check_dates(
        &arguments,
        "Mueve el informe al Viernes 4",
        NOW,
        &DayRules::default(),
    );
    assert_eq!(checked.len(), 1);
    assert_eq!(
        checked[0].check,
        DateCheck::ModelOnly("2026-12-04".to_owned())
    );

    let arguments = json!({"day": "mañana", "day_iso": "2026-11-27"});
    let checked = check_dates(
        &arguments,
        "Recuérdame MAÑANA llamar",
        NOW,
        &DayRules::default(),
    );
    assert_eq!(checked[0].check, DateCheck::Agree("2026-11-27".to_owned()));
}

/// Spec 27 R-11: the model gave only a part of the words for the day. Its day stands when the rest of
/// them shows it, with the time we read, and only when no other task or time is in the call.
#[test]
fn a_day_said_beside_the_words_given() {
    let tuesday = datetime!(2026-12-29 10:00);
    let one =
        |words: &str, iso: &str| json!({"tasks": [{"title": "x", "due": words, "due_iso": iso}]});
    let check = |said: &str, now, arguments: &serde_json::Value| {
        let checked = check_dates(arguments, said, now, &DayRules::default());
        let value = match &checked[0].check {
            DateCheck::Agree(v) | DateCheck::ModelOnly(v) | DateCheck::WordsOnly(v) => v.clone(),
            DateCheck::Disagree { ours, .. } => ours.clone(),
        };
        (value, checked[0].worked_out)
    };
    for (said, words, model, day, worked_out) in [
        (
            "add call the garage on 3 January at 13:00",
            "at 13:00",
            "2027-01-03T13:00",
            "2027-01-03T13:00",
            true,
        ),
        (
            "apunta llamar al taller el 3 de enero a las 13:00",
            "a las 13:00",
            "2027-01-03T13:00",
            "2027-01-03T13:00",
            true,
        ),
        (
            "add call the garage on the 3rd of January at 13:00",
            "at 13:00",
            "2027-01-03",
            "2027-01-03T13:00",
            true,
        ),
        (
            "add the report that was due last Friday",
            "Friday",
            "2026-12-25",
            "2026-12-25",
            true,
        ),
        (
            "apunta el informe para el viernes 8",
            "el viernes",
            "2027-01-08",
            "2027-01-08",
            true,
        ),
        (
            "add call Nora the day after tomorrow at 13:00",
            "at 13:00",
            "2026-12-31T13:00",
            "2026-12-31T13:00",
            true,
        ),
        // No sign of the model's day beside them: ours stands.
        (
            "add send the notes next Friday after the standup",
            "next Friday",
            "2027-01-08",
            "2027-01-01",
            false,
        ),
        (
            "add call Nora at 13:00",
            "at 13:00",
            "2026-12-30T13:00",
            "2026-12-29T13:00",
            false,
        ),
        (
            "apunta llamar a Nora por la mañana, a las 11",
            "a las 11",
            "2026-12-30T11:00",
            "2026-12-29T11:00",
            false,
        ),
        (
            "add dinner on Friday 8 pm",
            "Friday",
            "2027-01-08",
            "2027-01-01",
            false,
        ),
        (
            "add the call on 3 January at 13:00",
            "on 3 January at 13:00",
            "2027-01-03T13:00",
            "2027-01-03T13:00",
            false,
        ),
        (
            "add call Nora tomorrow at 9 p.m.",
            "tomorrow at 9 p.m.",
            "2026-12-30T21:00",
            "2026-12-30T21:00",
            false,
        ),
        (
            "add call Nora the day after tomorrow at 9",
            "at 9",
            "2026-12-31T09:00",
            "2026-12-31T09:00",
            true,
        ),
        (
            "apunta llamar a Nora pasado mañana a las 9",
            "a las 9",
            "2026-12-31T09:00",
            "2026-12-31T09:00",
            true,
        ),
        (
            "add call Nora today about tomorrow's demo at 13:00",
            "at 13:00",
            "2026-12-30T13:00",
            "2026-12-29T13:00",
            false,
        ),
        (
            "add dinner on Friday 8 p.m.",
            "Friday",
            "2027-01-08",
            "2027-01-01",
            false,
        ),
        (
            "add the backup on 3 January at 12am",
            "at 12am",
            "2027-01-03T00:00",
            "2027-01-03T00:00",
            true,
        ),
    ] {
        let got = check(said, tuesday, &one(words, model));
        assert_eq!(got, (day.to_owned(), worked_out), "{said}");
    }
    let march = datetime!(2026-03-02 10:00);
    let marc = one("at 13:00", "2026-03-03T13:00");
    let got = check("add call Marc at 13:00", march, &marc);
    assert_eq!(got, ("2026-03-02T13:00".to_owned(), false));

    let said = "add milk for tomorrow and call Nora at 13:00";
    let mut two = one("at 13:00", "2026-12-30T13:00");
    let tasks = two["tasks"].as_array_mut().unwrap();
    tasks.push(json!({"title": "Milk"}));
    let got = check(said, tuesday, &two);
    assert_eq!(got, ("2026-12-29T13:00".to_owned(), false));
}

fn read_event(words: &str) -> Option<String> {
    dates::resolve_as(words, NOW, dates::Reading::Event).map(|s| s.to_string())
}

/// Spec 232 R-25, AC-13: an event's bare hour from 1 to 6 is in the afternoon, and an hour may
/// be a word after "at" or "a las"; "am", "pm" and a part of the day still decide.
#[test]
fn an_event_reads_lunch_at_one_as_13_00() {
    let cases = [
        ("on Thursday at one", "2026-12-03T13:00"),
        ("el jueves a la una", "2026-12-03T13:00"),
        ("tomorrow at 1", "2026-11-27T13:00"),
        ("tomorrow at 6:30", "2026-11-27T18:30"),
        ("tomorrow at seven", "2026-11-27T07:00"),
        ("tomorrow at 1 am", "2026-11-27T01:00"),
        ("mañana a las tres de la mañana", "2026-11-27T03:00"),
        ("mañana a las doce", "2026-11-27T12:00"),
        ("Friday at 10", "2026-11-27T10:00"),
    ];
    for (words, expected) in cases {
        assert_eq!(read_event(words).as_deref(), Some(expected), "{words}");
    }
    // A number word with no "at" before it is not an hour.
    assert_eq!(read_event("Thursday one"), None);
    // Spanish "once" is eleven after "a las", never in English "at once" (review of PR 468).
    assert_eq!(
        read_event("mañana a las once").as_deref(),
        Some("2026-11-27T11:00")
    );
    assert_eq!(read_event("tomorrow at once"), None);
}

/// Spec 232 R-36: tasks read hours as before the event reading existed.
#[test]
fn tasks_read_hours_as_before() {
    assert_eq!(
        read("tomorrow at 1", NOW).as_deref(),
        Some("2026-11-27T01:00")
    );
    assert_eq!(read("on Thursday at one", NOW), None);
}
