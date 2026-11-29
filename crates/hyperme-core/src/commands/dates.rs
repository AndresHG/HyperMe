//! The date check of a command (specs/27-voice-commands, R-11; specs/92-daily-tasks, R-2): a
//! date said as words comes back from the model twice, as the words and as an ISO value. The
//! app reads the words itself in the Mac's time zone and, when the two disagree, keeps both for
//! the card instead of picking one.
//!
//! The reader covers the common forms in English and Spanish: today, tomorrow, the day after,
//! a weekday, "in N days", and a time ("at 10", "a las 5 de la tarde", "3pm", "9:30"). Anything
//! else is left to the model's value. No crate reads Spanish date words, so this is local.

use std::fmt;

use serde_json::Value;
use time::{Date, Duration, PrimitiveDateTime, Time, Weekday};

use crate::dictionary;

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
}

/// The word fields and the ISO field the model fills next to each (the task tools, R-11).
const PAIRS: [(&str, &str); 2] = [("day", "day_iso"), ("due", "due_iso")];

/// Checks every date in `arguments` against the words said, read at `now` (local time).
pub fn check_dates(arguments: &Value, now: PrimitiveDateTime) -> Vec<CheckedDate> {
    let mut found = Vec::new();
    walk(arguments, String::new(), now, &mut found);
    found
}

fn walk(value: &Value, at: String, now: PrimitiveDateTime, found: &mut Vec<CheckedDate>) {
    match value {
        Value::Object(map) => {
            for (words_key, iso_key) in PAIRS {
                let words = map.get(words_key).and_then(Value::as_str);
                let model = map.get(iso_key).and_then(Value::as_str);
                let check = match (words.and_then(|w| resolve(w, now)), model) {
                    (Some(ours), Some(model)) if agrees(ours, model) => {
                        DateCheck::Agree(ours.to_string())
                    }
                    (Some(ours), Some(model)) => DateCheck::Disagree {
                        ours: ours.to_string(),
                        model: model.to_owned(),
                    },
                    (None, Some(model)) => DateCheck::ModelOnly(model.to_owned()),
                    (Some(ours), None) => DateCheck::WordsOnly(ours.to_string()),
                    (None, None) => continue,
                };
                found.push(CheckedDate {
                    field: format!("{at}/{words_key}"),
                    words: words.unwrap_or_default().to_owned(),
                    check,
                });
            }
            for (key, inner) in map {
                walk(inner, format!("{at}/{key}"), now, found);
            }
        }
        Value::Array(items) => {
            for (i, inner) in items.iter().enumerate() {
                walk(inner, format!("{at}/{i}"), now, found);
            }
        }
        _ => {}
    }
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

/// The day and time `words` name, read at `now`, or `None` when they name neither.
pub fn resolve(words: &str, now: PrimitiveDateTime) -> Option<Said> {
    let tokens: Vec<String> = words
        .split(|c: char| !(c.is_alphanumeric() || c == ':'))
        .filter(|w| !w.is_empty())
        .map(dictionary::key)
        .collect();
    let today = now.date();
    let day = day(&tokens, today);
    let time = time_of(&tokens);
    match (day, time) {
        (Some(date), time) => Some(Said { date, time }),
        // A time alone is today, or tomorrow once it has passed.
        (None, Some(t)) => Some(Said {
            date: if t > now.time() {
                today
            } else {
                today.next_day()?
            },
            time: Some(t),
        }),
        (None, None) => None,
    }
}

fn day(tokens: &[String], today: Date) -> Option<Date> {
    let has = |w: &str| tokens.iter().any(|t| t == w);
    let phrase = |p: &[&str]| tokens.windows(p.len()).any(|w| w == p);
    // "mañana" after "la" is the morning ("por la mañana"), not tomorrow.
    let tomorrow_es = tokens
        .iter()
        .enumerate()
        .any(|(i, t)| t == "mañana" && (i == 0 || tokens[i - 1] != "la"));
    let plus = |days: i64| today.checked_add(Duration::days(days));
    if phrase(&["pasado", "mañana"]) || phrase(&["day", "after", "tomorrow"]) {
        return plus(2);
    }
    if has("tomorrow") || tomorrow_es {
        return plus(1);
    }
    if has("today") || has("hoy") {
        return Some(today);
    }
    if let Some(weekday) = tokens.iter().find_map(|t| weekday(t)) {
        let mut date = today.next_day()?;
        while date.weekday() != weekday {
            date = date.next_day()?;
        }
        return Some(date);
    }
    // "in 3 days", "en dos días", "in a week".
    for pair in tokens.windows(2) {
        if let Some(n) = number(&pair[0]) {
            match pair[1].as_str() {
                "day" | "days" | "dia" | "dias" => return plus(n),
                "week" | "weeks" | "semana" | "semanas" => return plus(n * 7),
                _ => {}
            }
        }
    }
    None
}

fn weekday(token: &str) -> Option<Weekday> {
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

fn number(token: &str) -> Option<i64> {
    if let Ok(n) = token.parse::<i64>() {
        return (1..=365).contains(&n).then_some(n);
    }
    let words = [
        ["a", "un"],
        ["two", "dos"],
        ["three", "tres"],
        ["four", "cuatro"],
        ["five", "cinco"],
        ["six", "seis"],
        ["seven", "siete"],
    ];
    if token == "one" || token == "una" || token == "uno" {
        return Some(1);
    }
    words
        .iter()
        .position(|forms| forms.contains(&token))
        .map(|i| i as i64 + 1)
}

/// The time said: "at 10", "a las 10 y media", "a las 5 de la tarde", "3pm", "9:30", "noon".
fn time_of(tokens: &[String]) -> Option<Time> {
    if tokens.iter().any(|t| t == "noon" || t == "mediodia") {
        return Time::from_hms(12, 0, 0).ok();
    }
    let (at, mut hour, mut minute, mut pm) = tokens.iter().enumerate().find_map(|(i, t)| {
        let after_marker = i > 0 && matches!(tokens[i - 1].as_str(), "at" | "las" | "la");
        clock(t, after_marker).map(|(h, m, pm)| (i, h, m, pm))
    })?;
    let rest: Vec<&str> = tokens[at + 1..]
        .iter()
        .map(String::as_str)
        .take(3)
        .collect();
    match rest.as_slice() {
        ["y", "media", ..] => minute = 30,
        ["y", "cuarto", ..] => minute = 15,
        ["pm", ..] | ["p", "m", ..] => pm = true,
        ["de", "la", "tarde" | "noche"] | ["in", "the", "evening" | "afternoon"] => pm = true,
        _ => {}
    }
    if pm && hour < 12 {
        hour += 12;
    }
    if minute > 59 {
        return None;
    }
    Time::from_hms(hour, minute, 0).ok()
}

/// A token that is a clock time: "9:30" anywhere, "3pm" anywhere, or a bare hour after a marker.
fn clock(token: &str, after_marker: bool) -> Option<(u8, u8, bool)> {
    if let Some((h, m)) = token.split_once(':') {
        return Some((h.parse().ok()?, m.parse().ok()?, false));
    }
    if let Some(h) = token.strip_suffix("pm") {
        return Some((h.parse().ok()?, 0, true));
    }
    if let Some(h) = token.strip_suffix("am") {
        return Some((h.parse().ok()?, 0, false));
    }
    if after_marker {
        let h: u8 = token.parse().ok()?;
        return (h <= 23).then_some((h, 0, false));
    }
    None
}
