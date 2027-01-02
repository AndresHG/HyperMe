//! The date check of a command (specs/27-voice-commands, R-11; specs/92-daily-tasks, R-2): a
//! date said as words comes back from the model twice, as the words and as an ISO value. The
//! app reads the words itself in the Mac's time zone and, when the two disagree, keeps both for
//! the card instead of picking one.
//!
//! Two rules keep a model's date from being saved unsaid (R-11 as amended, 29 November 2026):
//! - A date is kept only when its words occur in what was said (the transcript), compared
//!   without case or accents. A model value with no words, or with words nobody said, is
//!   dropped, so the task gets no date.
//! - The reader's value wins over the model's (the owner's rule) only when it understood every
//!   word of the phrase. When it understood only part ("Friday the 4th", "next week", "in two
//!   weeks on Friday"), the model's value is used. Neither case asks a question. So it is when the
//!   model gives only a part of the words for the day (29 December 2026): the part we read is ours,
//!   and the day is the model's if the rest of the words show it.
//!
//! The reader covers the common forms in English and Spanish: today, tomorrow, the day after, a
//! weekday ("this Friday", "next Friday", "el viernes que viene"), "in N days or weeks", a part of
//! the day, and a time ("at 10", "a las 5 de la tarde", "3pm", "12:30am", "9:30", "noon"). All
//! of it works on the Mac's local calendar date and wall-clock time, so midnight, daylight saving
//! and the time zone only enter through `now`. No crate reads Spanish date words, so this is
//! local.
//!
//! A command reads its words by spec 92's Day start ([`crate::tasks::DayRules`]): day words count
//! from the day the task list is on, so at 00:25, before the 04:00 day start, "tomorrow" is the
//! date the clock already shows; and a time before the day start belongs to the end of the day
//! named, so "today at 2" said at 01:00 is the coming 02:00. A time alone is still the next time
//! the clock shows it.

use std::fmt;

use serde_json::Value;
use time::{Date, Duration, PrimitiveDateTime, Time, Weekday};

use crate::dictionary;
use crate::knowledge::remember::MONTHS;
use crate::tasks::DayRules;

/// A day, and a time when one was said.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Said {
    pub date: Date,
    pub time: Option<Time>,
}

impl fmt::Display for Said {
    /// ISO 8601: `2026-11-27`, or `2026-11-27T10:00` with a time.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let d = self.date;
        write!(
            f,
            "{:04}-{:02}-{:02}",
            d.year(),
            u8::from(d.month()),
            d.day()
        )?;
        if let Some(t) = self.time {
            write!(f, "T{:02}:{:02}", t.hour(), t.minute())?;
        }
        Ok(())
    }
}

/// How the words and the model's value compare.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DateCheck {
    /// Both say the same; the value is ours.
    Agree(String),
    /// The card shows both (R-11).
    Disagree { ours: String, model: String },
    /// The words could not be read; the model's value stands.
    ModelOnly(String),
    /// The model gave no value; ours stands.
    WordsOnly(String),
}

/// One date field of a tool call, checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckedDate {
    /// Where the words are in the arguments, as a JSON pointer: `/tasks/0/due`.
    pub field: String,
    pub words: String,
    pub check: DateCheck,
    /// The words are only a part of what was said of the day, and the day is the model's
    /// ([`unread_day`]): the card says so.
    pub worked_out: bool,
}

/// The word fields and the ISO field the model fills next to each (the task tools, R-11).
const PAIRS: [(&str, &str); 2] = [("day", "day_iso"), ("due", "due_iso")];

/// Checks every date in `arguments` against `said`, the transcript with the name stripped, read
/// at `now` (local time) by `rules`' day start (see [`resolve_on`]). A date whose words were not
/// said is left out.
pub fn check_dates(
    arguments: &Value,
    said: &str,
    now: PrimitiveDateTime,
    rules: &DayRules,
) -> Vec<CheckedDate> {
    let said = tokens(said);
    let mut found = Vec::new();
    let when = At { now, rules };
    walk(arguments, String::new(), &said, when, &mut found);
    // With another task or another time in the call, a day in the rest of the words may be theirs.
    let one = arguments["tasks"].as_array().is_none_or(|t| t.len() < 2)
        && arguments["remind"].is_null()
        && arguments["tasks"][0]["remind"].is_null();
    if let ([date], true) = (&mut found[..], one)
        && let Some(day) = unread_day(
            &tokens(&date.words),
            &date.check,
            &said,
            when,
            Reading::Task,
        )
    {
        date.check = DateCheck::ModelOnly(day.to_string());
        date.worked_out = true;
    }
    found
}

/// When a command was said: the clock, and the rules its day words are read by.
#[derive(Clone, Copy)]
pub(super) struct At<'r> {
    pub(super) now: PrimitiveDateTime,
    pub(super) rules: &'r DayRules,
}

fn walk(value: &Value, at: String, said: &[String], when: At, found: &mut Vec<CheckedDate>) {
    match value {
        Value::Object(map) => {
            for (words_key, iso_key) in PAIRS {
                let words = map
                    .get(words_key)
                    .and_then(Value::as_str)
                    .filter(|w| was_said(w, said));
                let Some(words) = words else {
                    // No words, or words nobody said: whatever the model put in the ISO field
                    // was not said, so no date is kept.
                    continue;
                };
                let model = map.get(iso_key).and_then(Value::as_str);
                let Some(check) = compare(
                    resolve_on(words, when.now, when.rules, Reading::Task),
                    model,
                ) else {
                    continue;
                };
                found.push(CheckedDate {
                    field: format!("{at}/{words_key}"),
                    words: words.to_owned(),
                    check,
                    worked_out: false,
                });
            }
            for (key, inner) in map {
                walk(inner, format!("{at}/{key}"), said, when, found);
            }
        }
        Value::Array(items) => {
            for (i, inner) in items.iter().enumerate() {
                walk(inner, format!("{at}/{i}"), said, when, found);
            }
        }
        _ => {}
    }
}

/// Our reading against the model's value; `None` when neither has one.
fn compare(ours: Option<Said>, model: Option<&str>) -> Option<DateCheck> {
    Some(match (ours, model) {
        (Some(ours), Some(model)) if agrees(ours, model) => DateCheck::Agree(ours.to_string()),
        (Some(ours), Some(model)) => DateCheck::Disagree {
            ours: ours.to_string(),
            model: model.to_owned(),
        },
        (None, Some(model)) => DateCheck::ModelOnly(model.to_owned()),
        (Some(ours), None) => DateCheck::WordsOnly(ours.to_string()),
        (None, None) => return None,
    })
}

/// The model's day with our time, when `phrase`, the words we read, is only a part of what was `said` of the
/// day and does not contradict it: a time alone with the model's day said elsewhere ("on 3 January at
/// 13:00" given as "at 13:00"), or a weekday without what moves it ("last Friday" given as "Friday").
/// With no sign of the model's day in the words ours stands. The one rule for a to-do and for an event,
/// each with its `reading` of an hour.
pub(super) fn unread_day(
    phrase: &[String],
    check: &DateCheck,
    said: &[String],
    when: At,
    reading: Reading,
) -> Option<Said> {
    let DateCheck::Disagree { ours, model } = check else {
        return None;
    };
    let ((ours, time), (theirs, _)) = (parse_iso(ours)?, parse_iso(model)?);
    let at = said.windows(phrase.len()).position(|w| w == phrase)?;
    let end = at + phrase.len();
    let read = |words: &[String]| resolve_on(&words.join(" "), when.now, when.rules, reading);
    // A phrase with a day of its own cannot take "today" too.
    let time_alone = [&["today".to_owned()], phrase].concat();
    let part = if read(&time_alone).is_some() {
        let elsewhere = |from: usize, to: usize| to <= at || from >= end;
        let runs = (0..said.len()).flat_map(|i| (i + 1..=said.len()).map(move |j| (i, j)));
        let days = runs.filter_map(|(i, j)| {
            // "La mañana" is the morning, never tomorrow.
            let morning = said[i] == "mañana" && i > 0 && said[i - 1] == "la";
            let day = read(&said[i..j]).filter(|day| day.time.is_none());
            day.filter(|_| elsewhere(i, j) && !morning)
                .map(|day| (i, j, day.date))
        });
        let mut days: Vec<(usize, usize, Date)> = days.collect();
        // "Tomorrow" in "the day after tomorrow" is no day of its own.
        let all = days.clone();
        days.retain(|&(i, j, _)| {
            !all.iter()
                .any(|&(a, b, _)| a <= i && j <= b && b - a > j - i)
        });
        let sign = says_number(&said[..at], theirs)
            || says_number(&said[end..], theirs)
            || days.iter().any(|&(i, j, day)| {
                day == theirs
                    || (day.weekday() == theirs.weekday() && another_week(said, i, j, theirs))
            });
        // "Call Nora today about tomorrow's demo at 13:00".
        let sign = sign && !days.iter().any(|(.., day)| *day == ours);
        // The model's today, for an hour that has passed, is ours of tomorrow.
        sign && ![when.now.date(), when.rules.day_of(when.now)].contains(&theirs)
    } else {
        theirs.weekday() == ours.weekday() && another_week(said, at, end, theirs)
    };
    (part && theirs != ours).then_some(Said { date: theirs, time })
}

/// The model's day for a reminder whose `words` name a weekday and were read as `ours`, when they leave
/// out what moves it to another week, as [`unread_day`] finds it: "viernes 8" given as "el viernes". The
/// words may be a day and an hour said apart: then the weekday is looked for by its name, said once.
/// What stands by another weekday is that one's: "el viernes lo del viernes 8".
pub(super) fn other_week(words: &str, ours: Date, model: &str, said: &str) -> Option<Date> {
    let ((theirs, _), words, said) = (parse_iso(model)?, tokens(words), tokens(said));
    let is_ours = |w: &String| weekday(w) == Some(ours.weekday());
    if theirs == ours || theirs.weekday() != ours.weekday() || !words.iter().any(is_ours) {
        return None;
    }
    let whole = said.windows(words.len()).position(|w| w == words);
    let (at, end) = match whole {
        Some(at) => (at, at + words.len()),
        None => {
            let mut found = (0..said.len()).filter(|&i| is_ours(&said[i]));
            let at = found.next()?;
            (at, found.next().is_none().then_some(at + 1)?)
        }
    };
    let named = |w: &String| weekday(w).is_some();
    let from = said[..at].iter().rposition(named).map_or(0, |i| i + 1);
    let to = (said[end..].iter().position(named)).map_or(said.len(), |i| end + i);
    another_week(&said[from..to], at - from, end - from, theirs).then_some(theirs)
}

/// Whether what stands right beside a weekday, `said[at..end]`, moves it to the week of `date`: "last
/// Friday", "el viernes pasado", "Friday after next", "next week on Friday", "Friday the 8th".
fn another_week(said: &[String], at: usize, end: usize, date: Date) -> bool {
    let small = |w: &&str| {
        matches!(
            *w,
            "on" | "at" | "in" | "of" | "the" | "en" | "de" | "el" | "la"
        )
    };
    fn words(part: &[String]) -> Vec<&str> {
        part.iter().map(String::as_str).collect()
    }
    let (before, after) = (words(&said[..at]), words(&said[end..]));
    let last = before.iter().rposition(|w| !small(w)).map_or(0, |i| i + 1);
    let first = after.iter().position(|w| !small(w)).unwrap_or(after.len());
    let weeks = |count: &str, unit: &str| {
        (matches!(count, "next" | "proxima") || number(count).is_some())
            && matches!(unit, "week" | "weeks" | "semana" | "semanas")
    };
    let word_before = match before[..last] {
        [.., "last" | "past" | "previous" | "pasado" | "ultimo"]
        | [.., "after", "next"]
        | [.., "semana", "que", "viene"] => true,
        [.., count, unit] => weeks(count, unit),
        _ => false,
    };
    let word_after = match after[first..] {
        ["pasado" | "anterior", ..] | ["after", "next", ..] | ["semana", "que", "viene", ..] => {
            true
        }
        [count, unit, ..] => weeks(count, unit),
        _ => false,
    };
    // "The 8th of January", "el 8 de enero", with the weekday beside it: "viernes 8".
    let near = 4;
    word_before
        || word_after
        || says_number(
            &said[at.saturating_sub(near)..(end + near).min(said.len())],
            date,
        )
}

/// Whether `words` hold the number of `date` as a day: "the 8th", "8 January", "el día 8", "viernes 8".
/// "For 8 people", "from 6 to 8" and "Friday 8 pm" are none.
fn says_number(words: &[String], date: Date) -> bool {
    let day = date.day().to_string();
    let months = MONTHS[usize::from(u8::from(date.month())) - 1];
    let at = |i: Option<usize>| i.and_then(|i| words.get(i)).map_or("", String::as_str);
    let month = |word: &str| !word.is_empty() && months.contains(&word);
    (0..words.len()).any(|i| {
        let ends = ["st", "nd", "rd", "th"];
        let ordinal = ends.iter().find_map(|end| words[i].strip_suffix(end));
        let (last, next) = (at(i.checked_sub(1)), at(Some(i + 1)));
        let after = if matches!(next, "de" | "of") {
            at(Some(i + 2))
        } else {
            next
        };
        // "Friday 8 pm", "8 p.m.", "8 de la tarde".
        let hour = matches!(next, "am" | "pm")
            || matches!((next, at(Some(i + 2))), ("a" | "p", "m") | ("de", "la"));
        ordinal.unwrap_or(&words[i]) == day
            && !hour
            && (ordinal.is_some()
                || matches!(last, "el" | "dia")
                || weekday(last).is_some()
                || month(last)
                || month(after))
    })
}

/// `2026-11-27`, or `2026-11-27T10:00` with seconds and an offset that are ignored.
pub(super) fn parse_iso(value: &str) -> Option<(Date, Option<Time>)> {
    let year: i32 = value.get(..4)?.parse().ok()?;
    let month: u8 = value.get(5..7)?.parse().ok()?;
    let day: u8 = value.get(8..10)?.parse().ok()?;
    let date = Date::from_calendar_date(year, time::Month::try_from(month).ok()?, day).ok()?;
    let time = match value.get(10..11) {
        Some("T") => {
            let h: u8 = value.get(11..13)?.parse().ok()?;
            let m: u8 = value.get(14..16)?.parse().ok()?;
            Some(Time::from_hms(h, m, 0).ok()?)
        }
        _ => None,
    };
    Some((date, time))
}

/// One date field checked as [`check_dates`] checks the task tools' (R-11), read as `reading`
/// says: `None` when its words were not said in `said` or neither side has a value.
pub fn check_one(
    words: Option<&str>,
    model: Option<&str>,
    said: &str,
    now: PrimitiveDateTime,
    rules: &DayRules,
    reading: Reading,
) -> Option<DateCheck> {
    let words = words.filter(|w| was_said(w, &tokens(said)))?;
    compare(resolve_on(words, now, rules, reading), model)
}

/// Whether `words` occur, word for word, in `said` (case and accents aside).
pub fn said_in(words: &str, said: &str) -> bool {
    was_said(words, &tokens(said))
}

/// `words` as `said` writes them, when they occur in it as [`said_in`] tells.
pub(super) fn as_said(words: &str, said: &str) -> Option<String> {
    let written: Vec<&str> = split(said).collect();
    let (words, keys) = (tokens(words), tokens(said));
    let mut places = 0..(keys.len() + 1).saturating_sub(words.len());
    let at = places.find(|at| !words.is_empty() && keys[*at..].starts_with(&words))?;
    Some(written[at..at + words.len()].join(" "))
}

/// `words` occur, word for word, in `said`.
fn was_said(words: &str, said: &[String]) -> bool {
    let words = tokens(words);
    !words.is_empty()
        && words.len() <= said.len()
        && said.windows(words.len()).any(|w| w == &words[..])
}

/// The model's ISO value names the same day, and the same hour and minute when both have one.
/// Its offset, if any, is ignored: the model is asked for the user's time zone.
fn agrees(ours: Said, model: &str) -> bool {
    let ours = ours.to_string();
    let date = &ours[..10];
    match (ours.get(11..16), model.get(11..16)) {
        (Some(time), Some(theirs)) => model.starts_with(date) && time == theirs,
        _ => model.get(..10) == Some(date),
    }
}

/// Lower case, accents folded (ñ kept), split at anything but letters, digits and `:`.
pub(super) fn tokens(text: &str) -> Vec<String> {
    split(text).map(dictionary::key).collect()
}

fn split(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !(c.is_alphanumeric() || c == ':'))
        .filter(|w| !w.is_empty())
}

/// Words that may stand around a date without changing it.
pub(crate) const FILLER: [&str; 9] = ["on", "at", "the", "el", "la", "las", "a", "de", "by"];

/// The day and time `words` name, read at `now`, or `None` unless the reader understood every
/// word: one day at most, one time at most, and nothing left over but [`FILLER`].
///
/// "this Friday", "este viernes": the coming Friday, today when today is Friday. "Friday", "on
/// Friday", "next Friday", "el próximo viernes", "el viernes que viene": the next Friday after
/// today.
pub fn resolve(words: &str, now: PrimitiveDateTime) -> Option<Said> {
    resolve_as(words, now, Reading::Task)
}

/// How a bare hour is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reading {
    /// A task's day and due time, as since 0.2: "at 1" is 01:00, and an hour must be digits.
    Task,
    /// A calendar event (spec 232 R-25): an hour may be a word after "at" or "a las" ("at one",
    /// "a la una"), and a bare hour from 1 to 6 with no "am", "pm" or part of the day is in the
    /// afternoon, as people book them: "lunch at one" is 13:00 (AC-13).
    Event,
    /// When a to-do comes back (specs/1291-alerts, R-43): as an event, and a bare hour from 7 to
    /// 12 with no day is the next one to come: "at 8" said at 14:00 is 20:00.
    Reminder,
}

/// [`resolve`], with a bare hour read as `reading` says.
pub fn resolve_as(words: &str, now: PrimitiveDateTime, reading: Reading) -> Option<Said> {
    let midnight = DayRules {
        day_start: Time::MIDNIGHT,
        ..DayRules::default()
    };
    resolve_on(words, now, &midnight, reading)
}

/// [`resolve_as`] by `rules`' day start (spec 92, Day start): the day words ("today",
/// "tomorrow", a weekday, "in 3 days") count from the day the task list is on
/// ([`DayRules::day_of`]), which before the day start is the day before `now`'s date. A time
/// alone ("at 10") is the next time the clock shows it.
///
/// A day word with a time keeps its calendar meaning ("tomorrow at 1am" said on Thursday
/// afternoon is Friday 01:00), except in the after-midnight window, between midnight and the
/// day start, where the list is still on the day before: there a time before the day start is
/// the night at the end of the day named ("today at 2" said at 01:00 on Saturday is Saturday
/// 02:00, "tomorrow at 1am" is Sunday 01:00), and a time that would be past is on the clock's day
/// ("today at 10" said at 01:00 on Saturday is Saturday 10:00).
pub fn resolve_on(
    words: &str,
    now: PrimitiveDateTime,
    rules: &DayRules,
    reading: Reading,
) -> Option<Said> {
    let tokens = tokens(words);
    let mut used = vec![false; tokens.len()];
    let day = day(&tokens, &mut used, rules.day_of(now))?;
    let clock = time_of(&tokens, &mut used, reading)?;
    let (time, bare) = (
        clock.as_ref().map(|c| c.time),
        clock.is_some_and(|c| c.bare),
    );
    let whole = tokens
        .iter()
        .zip(&used)
        .all(|(t, used)| *used || FILLER.contains(&t.as_str()));
    if !whole {
        return None;
    }
    let after_midnight = now.time() < rules.day_start;
    match (day, time) {
        (Some(date), Some(t))
            if after_midnight && (t < rules.day_start || date.with_time(t) <= now) =>
        {
            Some(Said {
                date: date.next_day()?,
                time: Some(t),
            })
        }
        (Some(date), time) => Some(Said { date, time }),
        (None, Some(t)) if bare && reading == Reading::Reminder => next_hour(now, t),
        // A time alone is today, or tomorrow once it has passed.
        (None, Some(t)) => Some(Said {
            date: if t > now.time() {
                now.date()
            } else {
                now.date().next_day()?
            },
            time: Some(t),
        }),
        (None, None) => None,
    }
}

/// The first time after `now` that a clock with twelve hours shows `t`.
fn next_hour(now: PrimitiveDateTime, t: Time) -> Option<Said> {
    let first = now.date().with_hms(t.hour() % 12, t.minute(), 0).ok()?;
    let next = (0..3)
        .map(|halves| first + Duration::hours(12 * halves))
        .find(|at| *at > now)?;
    Some(Said {
        date: next.date(),
        time: Some(next.time()),
    })
}

/// Marks `at..at + len` used.
fn mark(used: &mut [bool], at: usize, len: usize) {
    for u in &mut used[at..at + len] {
        *u = true;
    }
}

fn find(tokens: &[String], phrase: &[&str]) -> Option<usize> {
    (phrase.len() <= tokens.len())
        .then(|| tokens.windows(phrase.len()).position(|w| w == phrase))
        .flatten()
}

/// The day said, if any: `Some(None)` for none, `None` when two days are said (not understood).
fn day(tokens: &[String], used: &mut [bool], today: Date) -> Option<Option<Date>> {
    let plus = |days: i64| today.checked_add(Duration::days(days));
    let mut found: Vec<Date> = Vec::new();
    let mut take = |date: Option<Date>| {
        if let Some(date) = date {
            found.push(date);
        }
    };
    for phrase in [&["pasado", "mañana"][..], &["day", "after", "tomorrow"]] {
        if let Some(at) = find(tokens, phrase) {
            mark(used, at, phrase.len());
            take(plus(2));
        }
    }
    for (i, t) in tokens.iter().enumerate() {
        if used[i] {
            continue;
        }
        let after_la = i > 0 && tokens[i - 1] == "la";
        match t.as_str() {
            "tomorrow" => {
                used[i] = true;
                take(plus(1));
            }
            // "mañana" after "la" is the morning ("por la mañana"), read with the time.
            "mañana" if !after_la => {
                used[i] = true;
                take(plus(1));
            }
            "today" | "hoy" => {
                used[i] = true;
                take(Some(today));
            }
            _ => {
                if let Some(weekday) = weekday(t) {
                    used[i] = true;
                    let this = i > 0 && matches!(tokens[i - 1].as_str(), "this" | "este");
                    if i > 0
                        && matches!(tokens[i - 1].as_str(), "this" | "este" | "next" | "proximo")
                    {
                        used[i - 1] = true;
                    }
                    if tokens
                        .get(i + 1..i + 3)
                        .is_some_and(|w| w == ["que", "viene"])
                    {
                        mark(used, i + 1, 2);
                    }
                    let mut date = if this && today.weekday() == weekday {
                        Some(today)
                    } else {
                        today.next_day()
                    };
                    while let Some(d) = date.filter(|d| d.weekday() != weekday) {
                        date = d.next_day();
                    }
                    take(date);
                }
            }
        }
    }
    // "in 3 days", "en dos días", "in a week".
    for i in 0..tokens.len().saturating_sub(1) {
        if used[i] || used[i + 1] {
            continue;
        }
        let Some(n) = number(&tokens[i]) else {
            continue;
        };
        let days = match tokens[i + 1].as_str() {
            "day" | "days" | "dia" | "dias" => n,
            "week" | "weeks" | "semana" | "semanas" => n * 7,
            _ => continue,
        };
        mark(used, i, 2);
        if i > 0 && matches!(tokens[i - 1].as_str(), "in" | "en") {
            used[i - 1] = true;
        }
        take(plus(days));
    }
    match found.as_slice() {
        [] => Some(None),
        [one] => Some(Some(*one)),
        _ => None,
    }
}

/// Whether a word, accents or not, names a day of the week.
pub(super) fn is_weekday(word: &str) -> bool {
    weekday(&dictionary::key(word)).is_some()
}

pub(crate) fn weekday(token: &str) -> Option<Weekday> {
    Some(match token {
        "monday" | "lunes" => Weekday::Monday,
        "tuesday" | "martes" => Weekday::Tuesday,
        "wednesday" | "miercoles" => Weekday::Wednesday,
        "thursday" | "jueves" => Weekday::Thursday,
        "friday" | "viernes" => Weekday::Friday,
        "saturday" | "sabado" => Weekday::Saturday,
        "sunday" | "domingo" => Weekday::Sunday,
        _ => return None,
    })
}

pub(super) fn number(token: &str) -> Option<i64> {
    if let Ok(n) = token.parse::<i64>() {
        return (1..=365).contains(&n).then_some(n);
    }
    Some(match token {
        "a" | "an" | "one" | "un" | "una" | "uno" => 1,
        "two" | "dos" => 2,
        "three" | "tres" => 3,
        "four" | "cuatro" => 4,
        "five" | "cinco" => 5,
        "six" | "seis" => 6,
        "seven" | "siete" => 7,
        _ => return None,
    })
}

/// Before or after noon, when said.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Half {
    Am,
    Pm,
}

/// A time said.
struct Clock {
    time: Time,
    /// An hour from 7 to 12 with nothing that says which half of the day.
    bare: bool,
}

/// The time said, if any: `Some(None)` for none, `None` when it is not understood (two times,
/// an hour out of range).
fn time_of(tokens: &[String], used: &mut [bool], reading: Reading) -> Option<Option<Clock>> {
    let mut half = None;
    let mut night = false;
    // A part of the day: "por la tarde", "de la mañana", "in the evening".
    for (phrase, h) in [
        (&["por", "la", "mañana"][..], Half::Am),
        (&["de", "la", "mañana"], Half::Am),
        (&["in", "the", "morning"], Half::Am),
        (&["por", "la", "tarde"], Half::Pm),
        (&["de", "la", "tarde"], Half::Pm),
        (&["por", "la", "noche"], Half::Pm),
        (&["de", "la", "noche"], Half::Pm),
        (&["in", "the", "afternoon"], Half::Pm),
        (&["in", "the", "evening"], Half::Pm),
    ] {
        if let Some(at) =
            find(tokens, phrase).filter(|at| !used[*at..*at + phrase.len()].contains(&true))
        {
            mark(used, at, phrase.len());
            half = Some(h);
            night = matches!(*phrase.last()?, "noche" | "evening");
        }
    }
    let mut found: Vec<Clock> = Vec::new();
    for i in 0..tokens.len() {
        if used[i] {
            continue;
        }
        let t = tokens[i].as_str();
        if t == "noon" || t == "mediodia" {
            used[i] = true;
            found.push(Clock {
                time: Time::from_hms(12, 0, 0).ok()?,
                bare: false,
            });
            continue;
        }
        let after_marker = i > 0 && matches!(tokens[i - 1].as_str(), "at" | "las" | "la");
        // "once" is eleven only after "a las" or "la", never in "at once".
        let spanish_marker = i > 0 && matches!(tokens[i - 1].as_str(), "las" | "la");
        let word_hour = (reading != Reading::Task && after_marker)
            .then(|| hour_word(t))
            .flatten()
            .filter(|_| t != "once" || spanish_marker)
            // "A las diecisiete": only reminders read the hours after twelve as words.
            .filter(|hour| *hour <= 12 || reading == Reading::Reminder);
        let Some((mut hour, mut minute, mut said_half)) =
            clock(t, after_marker).or(word_hour.map(|h| (h, 0, None)))
        else {
            continue;
        };
        used[i] = true;
        match tokens.get(i + 1..(i + 3).min(tokens.len())) {
            Some([y, m]) if y == "y" && m == "media" => {
                minute = 30;
                mark(used, i + 1, 2);
            }
            Some([y, m]) if y == "y" && m == "cuarto" => {
                minute = 15;
                mark(used, i + 1, 2);
            }
            _ => {}
        }
        if let Some(next) = tokens
            .get(i + 1)
            .filter(|_| !used.get(i + 1).copied().unwrap_or(true))
        {
            match next.as_str() {
                "pm" => {
                    said_half = Some(Half::Pm);
                    used[i + 1] = true;
                }
                "am" => {
                    said_half = Some(Half::Am);
                    used[i + 1] = true;
                }
                _ => {}
            }
        }
        // "12 de la mañana" is noon to some and midnight to others.
        if reading == Reading::Reminder && half == Some(Half::Am) && hour == 12 {
            return None;
        }
        let said_half = said_half.or(half);
        // "05:30" is written as a clock shows it, so a reminder takes it as it is.
        let as_shown = reading == Reading::Reminder && t.len() > 1 && t.starts_with('0');
        let bare = said_half.is_none() && !as_shown && (7..=12).contains(&hour);
        match said_half {
            Some(Half::Pm) if hour < 12 => hour += 12,
            // 12am is midnight, 12:30am half past it.
            Some(Half::Am) if hour == 12 => hour = 0,
            // An event "at 1" is at 13:00 (spec 232 AC-13).
            None if reading != Reading::Task && !as_shown && (1..=6).contains(&hour) => hour += 12,
            _ => {}
        }
        if minute > 59 || hour > 23 {
            return None;
        }
        // "Tonight at 12", "a la 1 de la noche": the night's end, and which day is not said.
        if reading == Reading::Reminder && night && hour < 17 {
            return None;
        }
        found.push(Clock {
            time: Time::from_hms(hour, minute, 0).ok()?,
            bare,
        });
    }
    match found.len() {
        0 | 1 => Some(found.pop()),
        _ => None,
    }
}

/// A clock time: "9:30" or "3pm" or "12:30am" anywhere, or a bare hour after a marker ("at 10",
/// "a las 10").
fn clock(token: &str, after_marker: bool) -> Option<(u8, u8, Option<Half>)> {
    let (body, half) = if let Some(b) = token.strip_suffix("pm") {
        (b, Some(Half::Pm))
    } else if let Some(b) = token.strip_suffix("am") {
        (b, Some(Half::Am))
    } else {
        (token, None)
    };
    if body.is_empty() {
        return None;
    }
    if let Some((h, m)) = body.split_once(':') {
        return Some((h.parse().ok()?, m.parse().ok()?, half));
    }
    if half.is_some() || after_marker {
        let h: u8 = body.parse().ok()?;
        return (h <= 23).then_some((h, 0, half));
    }
    None
}

/// An hour said as a word, after "at" or "a las" (never a task's): "one" to "twelve", "una" to
/// "veintitrés".
pub(super) fn hour_word(token: &str) -> Option<u8> {
    Some(match token {
        "one" | "una" => 1,
        "two" | "dos" => 2,
        "three" | "tres" => 3,
        "four" | "cuatro" => 4,
        "five" | "cinco" => 5,
        "six" | "seis" => 6,
        "seven" | "siete" => 7,
        "eight" | "ocho" => 8,
        "nine" | "nueve" => 9,
        "ten" | "diez" => 10,
        "eleven" | "once" => 11,
        "twelve" | "doce" => 12,
        "trece" => 13,
        "catorce" => 14,
        "quince" => 15,
        "dieciseis" => 16,
        "diecisiete" => 17,
        "dieciocho" => 18,
        "diecinueve" => 19,
        "veinte" => 20,
        "veintiuna" => 21,
        "veintidos" => 22,
        "veintitres" => 23,
        _ => return None,
    })
}
