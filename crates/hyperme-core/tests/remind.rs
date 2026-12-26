//! When a to-do comes back (specs/1291-alerts, slices 3 and 5): the words the reader takes, the
//! choices of "Remind me later" and how a time is shown.

use hyperme_core::commands::remind::{self, NoReminder};
use hyperme_core::schedule::Zone;
use hyperme_core::tasks::DayRules;
use time::macros::{offset, time, utc_datetime};
use time::{SignedDuration, UtcDateTime, UtcOffset};

/// One hour ahead of UTC all year.
struct Plus1;

impl Zone for Plus1 {
    fn offset_at(&self, _at: UtcDateTime) -> UtcOffset {
        offset!(+1)
    }
}

/// Thursday 26 November 2026, 14:00 on the clock.
const TWO: UtcDateTime = utc_datetime!(2026-11-26 13:00);

/// What `words` give at `now`: "26 17:00", the day and the hour on the clock.
fn read_at(now: UtcDateTime, words: &str) -> Result<String, NoReminder> {
    read_by(&DayRules::default(), now, words)
}

fn read_by(rules: &DayRules, now: UtcDateTime, words: &str) -> Result<String, NoReminder> {
    remind::read(words, now, &Plus1, rules).map(|reminder| {
        let at = reminder.local_in(&Plus1);
        format!("{:02} {:02}:{:02}", at.day(), at.hour(), at.minute())
    })
}

fn at(now: UtcDateTime, table: &[(&str, &str)]) {
    for (words, wanted) in table {
        assert_eq!(read_at(now, words).as_deref(), Ok(*wanted), "{words}");
    }
}

/// AC-25 (R-22, R-43), in English, said on Thursday at 14:00.
#[test]
fn reads_reminders_in_english() {
    at(
        TWO,
        &[
            ("in 30 minutes", "26 14:30"),
            ("in ten minutes", "26 14:10"),
            ("in half an hour", "26 14:30"),
            ("in an hour", "26 15:00"),
            ("in an hour and a half", "26 15:30"),
            ("in 2 hours", "26 16:00"),
            ("at 5", "26 17:00"),
            ("at five", "26 17:00"),
            ("at 5:30", "26 17:30"),
            ("at 1", "27 13:00"),
            ("at 8", "26 20:00"),
            ("at 8 in the morning", "27 08:00"),
            ("at 12", "27 00:00"),
            ("this afternoon", "26 16:00"),
            ("this afternoon at 6", "26 18:00"),
            ("tonight", "26 20:00"),
            ("tonight at 9", "26 21:00"),
            ("tomorrow", "27 09:00"),
            ("tomorrow afternoon", "27 16:00"),
            ("tomorrow at 8", "27 08:00"),
            ("Friday night at 9", "27 21:00"),
            ("on Thursday", "03 09:00"),
            ("Friday at 5", "27 17:00"),
            ("Friday at 12", "27 12:00"),
            ("Friday at 8pm", "27 20:00"),
            ("in 2 days", "28 09:00"),
            ("next week", "30 09:00"),
            ("until Monday", "30 09:00"),
        ],
    );
}

/// AC-25 (R-22, R-43), in Spanish, said on Thursday at 14:00.
#[test]
fn reads_reminders_in_spanish() {
    at(
        TWO,
        &[
            ("en 30 minutos", "26 14:30"),
            ("dentro de veinte minutos", "26 14:20"),
            ("en media hora", "26 14:30"),
            ("en un cuarto de hora", "26 14:15"),
            ("en una hora", "26 15:00"),
            ("en hora y media", "26 15:30"),
            ("dentro de 2 horas", "26 16:00"),
            ("a las 5", "26 17:00"),
            ("a las cinco y media", "26 17:30"),
            ("a la una", "27 13:00"),
            ("a las diecisiete", "26 17:00"),
            ("a las veinte", "26 20:00"),
            ("a las 8", "26 20:00"),
            ("a las 8 de la mañana", "27 08:00"),
            ("esta tarde", "26 16:00"),
            ("esta noche", "26 20:00"),
            ("esta noche a las 10", "26 22:00"),
            ("mañana", "27 09:00"),
            ("mañana por la tarde", "27 16:00"),
            ("mañana por la mañana", "27 09:00"),
            ("pasado mañana", "28 09:00"),
            ("el viernes", "27 09:00"),
            ("viernes a las 5", "27 17:00"),
            ("jueves a las 8", "03 08:00"),
            ("jueves a las 8 de la tarde", "03 20:00"),
            ("viernes a las 8", "27 08:00"),
            ("viernes a las 8 de la tarde", "27 20:00"),
            ("dentro de 3 días", "29 09:00"),
            ("la semana que viene", "30 09:00"),
            ("la próxima semana", "30 09:00"),
            ("hasta el lunes", "30 09:00"),
        ],
    );
}

/// AC-25 (R-43): an hour from 7 to 12 with no day is the next one to come.
#[test]
fn an_hour_alone_is_the_next_to_come() {
    at(
        utc_datetime!(2026-11-26 09:00),
        &[
            ("at 11", "26 11:00"),
            ("a las 10", "26 22:00"),
            ("at 12", "26 12:00"),
        ],
    );
    at(
        utc_datetime!(2026-11-26 21:30),
        &[
            ("at 8", "27 08:00"),
            ("at 5", "27 17:00"),
            ("a las 11", "26 23:00"),
        ],
    );
}

/// AC-25, from the review of PR 1393: at twelve or in the small hours, "night" does not say which
/// day, and "12 de la mañana" is noon to some and midnight to others, so neither is guessed. An
/// evening hour still is one.
#[test]
fn a_night_or_morning_hour_that_could_be_two_is_not_guessed() {
    let ten = utc_datetime!(2026-11-26 09:00);
    for words in [
        "tonight at 12",
        "esta noche a las 12",
        "a las 12 de la noche",
        "a las 12 y media de la noche",
        "Friday night at 12",
        "esta noche a la una",
        "tonight at 1",
        "tonight at 1am",
        "a la 1 de la noche",
        "Friday night at 1",
        "mañana a las 12 de la mañana",
        "tomorrow at 12 in the morning",
    ] {
        assert_eq!(read_at(ten, words), Err(NoReminder::NotRead), "{words}");
    }
    at(
        ten,
        &[
            ("tonight at 11", "26 23:00"),
            ("a las 9 y media de la noche", "26 21:30"),
            ("this evening at 6", "26 18:00"),
            // The first hour a night has.
            ("this evening at 5", "26 17:00"),
            ("tonight at 20:30", "26 20:30"),
            ("a la 1 de la tarde", "26 13:00"),
            ("a las 12 de la tarde", "26 12:00"),
            ("a la 1 de la mañana", "27 01:00"),
        ],
    );
}

/// AC-25, from the same review: an hour written with a leading zero, as the choices show theirs,
/// is that hour of the day, not the afternoon's.
#[test]
fn an_hour_with_a_leading_zero_is_read_as_written() {
    at(
        utc_datetime!(2026-11-26 09:00),
        &[
            ("05:30", "27 05:30"),
            ("at 06:00", "27 06:00"),
            ("09:00", "27 09:00"),
            ("tomorrow at 05:30", "27 05:30"),
            ("00:30", "27 00:30"),
            ("5:30", "26 17:30"),
        ],
    );
}

/// After midnight and before the day turns, "tomorrow" is the day that is about to begin, and
/// "tonight" the night to come.
#[test]
fn reads_after_midnight() {
    at(
        utc_datetime!(2026-11-26 23:30),
        &[
            ("tomorrow", "27 09:00"),
            ("tonight", "27 20:00"),
            ("this afternoon", "27 16:00"),
            ("en 1 hora", "27 01:30"),
        ],
    );
}

/// AC-25 (R-44): no time in the words, or a part of the day already past, asks with the choices.
#[test]
fn no_time_opens_the_choices() {
    for words in ["later", "Later.", "luego", "más tarde", "después"] {
        assert_eq!(read_at(TWO, words), Err(NoReminder::Open), "{words}");
    }
    let five = utc_datetime!(2026-11-26 16:00);
    for words in ["this afternoon", "esta tarde"] {
        assert_eq!(read_at(five, words), Err(NoReminder::Open), "{words}");
    }
}

/// AC-30 (R-62): a day with no hour is at the hour of Settings, also one that said alone would be
/// the afternoon's; an hour said, or a part of the day, keeps its own.
#[test]
fn a_day_with_no_hour_is_at_the_hour_of_settings() {
    let by = |no_hour| DayRules {
        no_hour,
        ..DayRules::default()
    };
    for (words, wanted) in [
        ("tomorrow", "27 08:30"),
        ("on Thursday", "03 08:30"),
        ("el viernes", "27 08:30"),
        ("in 2 days", "28 08:30"),
        ("next week", "30 08:30"),
        ("la semana que viene", "30 08:30"),
        ("Friday at 5", "27 17:00"),
        ("tomorrow morning", "27 09:00"),
    ] {
        let read = read_by(&by(time!(8:30)), TWO, words);
        assert_eq!(read.as_deref(), Ok(wanted), "{words}");
    }
    for (no_hour, wanted) in [(time!(6:00), "27 06:00"), (time!(12:00), "27 12:00")] {
        let read = read_by(&by(no_hour), TWO, "tomorrow");
        assert_eq!(read.as_deref(), Ok(wanted));
    }
    let choices = remind::choices(TWO, &Plus1, &by(time!(8:30)));
    let shown = |at: usize| remind::shown(&choices[at].reminder, TWO, &Plus1);
    assert_eq!([shown(3), shown(4)], ["Fri 27, 08:30", "Mon 30, 08:30"]);
}

/// AC-13 (R-21): a time already past is not taken, and words that are not a time are not
/// guessed.
#[test]
fn a_past_time_and_other_words_are_refused() {
    // "today at 14:00" is this very moment, too late to come back at.
    for words in ["today", "hoy a las 9", "today at 1", "today at 14:00"] {
        assert_eq!(read_at(TWO, words), Err(NoReminder::Past), "{words}");
    }
    for words in [
        "",
        "call Ana",
        "Thursday or Friday",
        "next week on Friday",
        "at 25",
    ] {
        assert_eq!(read_at(TWO, words), Err(NoReminder::NotRead), "{words}");
    }
}

/// AC-19 (R-15): a length keeps its instant, a day and an hour keep the hour.
#[test]
fn a_length_is_an_instant_and_a_day_is_an_hour() {
    let rules = DayRules::default();
    let read = |words| remind::read(words, TWO, &Plus1, &rules).unwrap();
    assert_eq!(read("in 2 hours").local, None);
    assert_eq!(read("in 2 hours").instant(), TWO + SignedDuration::hours(2));
    assert!(read("on Friday").local.is_some());
}

fn listed(now: UtcDateTime) -> Vec<(u8, &'static str, String)> {
    remind::choices(now, &Plus1, &DayRules::default())
        .into_iter()
        .map(|c| (c.key, c.label, remind::shown(&c.reminder, now, &Plus1)))
        .collect()
}

/// AC-12 (R-20, R-22): the choices, in their order, each with the time it means.
#[test]
fn the_choices_show_their_time() {
    let wanted = |rows: [(u8, &'static str, &str); 5]| rows.map(|(k, l, t)| (k, l, t.to_owned()));
    assert_eq!(
        listed(TWO),
        wanted([
            (1, "In 30 minutes", "14:30"),
            (2, "In 1 hour", "15:00"),
            (3, "In 3 hours", "17:00"),
            (4, "Tomorrow", "Fri 27, 09:00"),
            (5, "Monday", "Mon 30, 09:00"),
        ])
    );
    // Monday 30 November, 23:00: past midnight the day is named, and the month when it is new.
    assert_eq!(
        listed(utc_datetime!(2026-11-30 22:00)),
        wanted([
            (1, "In 30 minutes", "23:30"),
            (2, "In 1 hour", "Tue 1 Dec, 00:00"),
            (3, "In 3 hours", "Tue 1 Dec, 02:00"),
            (4, "Tomorrow", "Tue 1 Dec, 09:00"),
            (5, "Monday", "Mon 7 Dec, 09:00"),
        ])
    );
}
