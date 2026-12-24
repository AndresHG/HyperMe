//! When a to-do comes back (specs/1291-alerts, R-20 to R-22, R-43, R-44): the choices of "Remind me
//! later", the words that name a time, typed or said, in English and Spanish, and how that time is
//! shown.
//!
//! The days and hours are read by [`super::dates`], the lengths by [`super::event`]. Only what a
//! reminder adds is here: "tonight", "next week", an hour for a day that has none, and what
//! happens with a time already past.

use time::{SignedDuration, UtcDateTime};

use super::dates::{self, Reading};
use super::event;
use crate::schedule::Zone;
use crate::tasks::{DayRules, Reminder};

/// Why words gave no reminder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoReminder {
    /// Not a day or a time this reader knows.
    NotRead,
    /// A time already past (R-21).
    Past,
    /// No time in them: "later", or a part of the day already past. The choices ask (R-44).
    Open,
}

/// "Later" with no time (R-44).
const OPEN: [&str; 5] = ["later", "later on", "luego", "mas tarde", "despues"];

/// Said before the time, and nothing to do with it: "until Monday", "dentro de 2 horas".
const LEADING: [&str; 7] = ["until", "till", "for", "hasta", "para", "dentro de", "in"];

/// A reminder's own words, as [`dates`] says them.
const SAME: [(&str, &str); 10] = [
    ("this morning", "today in the morning"),
    ("esta mañana", "today in the morning"),
    ("this afternoon", "today in the afternoon"),
    ("esta tarde", "today in the afternoon"),
    ("this evening", "today in the evening"),
    ("tonight", "today in the evening"),
    ("esta noche", "today in the evening"),
    ("next week", "next monday"),
    ("la semana que viene", "next monday"),
    ("la proxima semana", "next monday"),
];

/// The hour of a part of the day said with none (R-43).
const PARTS: [(&str, &str); 6] = [
    ("morning", "at 9"),
    ("la mañana", "at 9"),
    ("afternoon", "at 16"),
    ("la tarde", "at 16"),
    ("evening", "at 20"),
    ("la noche", "at 20"),
];

/// The numbers people say before "minutes" that [`dates`] does not read.
const NUMBERS: [(&str, &str); 14] = [
    ("ten", "10"),
    ("fifteen", "15"),
    ("twenty", "20"),
    ("thirty", "30"),
    ("forty", "40"),
    ("forty five", "45"),
    ("fifty", "50"),
    ("diez", "10"),
    ("quince", "15"),
    ("veinte", "20"),
    ("treinta", "30"),
    ("cuarenta", "40"),
    ("cuarenta y cinco", "45"),
    ("cincuenta", "50"),
];

/// The reminder `words` name at `now`: a length, or a day and an hour by `rules`' day start. A day
/// with no hour means 9:00 (R-22). Words not read whole are not guessed.
pub fn read(
    words: &str,
    now: UtcDateTime,
    zone: &dyn Zone,
    rules: &DayRules,
) -> Result<Reminder, NoReminder> {
    let words = dates::tokens(words).join(" ");
    if OPEN.contains(&words.as_str()) {
        return Err(NoReminder::Open);
    }
    if let Some(length) = length(&words) {
        return Ok(Reminder::after(now, length));
    }
    let mut words = after_leading(&words).to_owned();
    for (ours, theirs) in SAME {
        words = replaced(&words, ours, theirs);
    }
    // "tomorrow afternoon", "Friday night".
    words = replaced(&words, "night", "evening");
    for part in ["morning", "afternoon", "evening"] {
        if !has(&words, &format!("the {part}")) {
            words = replaced(&words, part, &format!("in the {part}"));
        }
    }
    let local = now.to_offset(zone.offset_at(now));
    let local = local.date().with_time(local.time());
    let resolve = |words: &str| dates::resolve_on(words, local, rules, Reading::Reminder);

    let mut said = resolve(&words).ok_or(NoReminder::NotRead)?;
    let mut past = NoReminder::Past;
    if said.time.is_none() {
        let part = PARTS.iter().find(|(part, _)| has(&words, part));
        if part.is_some() {
            past = NoReminder::Open;
        }
        let hour = part.map_or("at 9", |(_, hour)| hour);
        said = resolve(&format!("{words} {hour}")).ok_or(NoReminder::NotRead)?;
    }
    let reminder = Reminder::on(said.date, said.time, zone);
    if reminder.instant() > now {
        Ok(reminder)
    } else {
        Err(past)
    }
}

/// "in 30 minutes", "en media hora", "dentro de 2 horas".
fn length(words: &str) -> Option<SignedDuration> {
    let words = after_leading(words);
    let words = words.strip_prefix("en ").unwrap_or(words);
    if matches!(
        words,
        "a quarter of an hour" | "un cuarto de hora" | "cuarto de hora"
    ) {
        return Some(SignedDuration::minutes(15));
    }
    let digits = NUMBERS.iter().find_map(|(number, digits)| {
        let unit = words.strip_prefix(number)?.strip_prefix(' ')?;
        event::length(&format!("{digits} {unit}"))
    });
    digits
        .or_else(|| event::length(words))
        .map(SignedDuration::minutes)
}

fn after_leading(words: &str) -> &str {
    LEADING
        .iter()
        .find_map(|lead| words.strip_prefix(lead)?.strip_prefix(' '))
        .unwrap_or(words)
}

/// Whether `phrase` is in `words`, whole words only.
fn has(words: &str, phrase: &str) -> bool {
    format!(" {words} ").contains(&format!(" {phrase} "))
}

fn replaced(words: &str, from: &str, to: &str) -> String {
    format!(" {words} ")
        .replace(&format!(" {from} "), &format!(" {to} "))
        .trim()
        .to_owned()
}

/// One line of "Remind me later" (R-20).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Choice {
    /// The digit that picks it; the same on every list.
    pub key: u8,
    pub label: &'static str,
    pub reminder: Reminder,
}

/// The choices 1 to 5 at `now`. "0 At 16:00" is the alert's own, and "6 Pick a day and time" has
/// no time yet: its words go to [`read`].
pub fn choices(now: UtcDateTime, zone: &dyn Zone, rules: &DayRules) -> Vec<Choice> {
    let labels = [
        "In 30 minutes",
        "In 1 hour",
        "In 3 hours",
        "Tomorrow",
        "Monday",
    ];
    (1..)
        .zip(labels)
        .filter_map(|(key, label)| {
            Some(Choice {
                key,
                label,
                reminder: read(label, now, zone, rules).ok()?,
            })
        })
        .collect()
}

/// When it comes back, as a row or a choice shows it: "15:30", "Thu 24, 09:00", and "Fri 1 Jan,
/// 09:00" in another month.
pub fn shown(reminder: &Reminder, now: UtcDateTime, zone: &dyn Zone) -> String {
    let today = now.to_offset(zone.offset_at(now)).date();
    let at = reminder.local_in(zone);
    let time = event::clock_text(at.time());
    if at.date() == today {
        return time;
    }
    let day = event::day_text(at.date());
    if (at.year(), at.month()) == (today.year(), today.month()) {
        let day = day.rsplit_once(' ').map_or(day.as_str(), |(day, _)| day);
        return format!("{day}, {time}");
    }
    format!("{day}, {time}")
}
