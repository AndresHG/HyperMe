//! When a to-do comes back (specs/1291-alerts, R-20 to R-22, R-43, R-44): the choices of "Remind me
//! later", the words that name a time, typed or said, in English and Spanish, and how that time is
//! shown.
//!
//! The days and hours are read by [`super::dates`], the lengths by [`super::event`]. Only what a
//! reminder adds is here: "tonight", "next week", an hour for a day that has none, and what
//! happens with a time already past.

use time::{SignedDuration, Time, UtcDateTime};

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
    let words = spoken(words).join(" ");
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
        let hour = match part {
            Some((_, hour)) => (*hour).to_owned(),
            None => format!("at {}", event::clock_text(day_hour())),
        };
        said = resolve(&format!("{words} {hour}")).ok_or(NoReminder::NotRead)?;
    }
    let reminder = Reminder::on(said.date, said.time, zone);
    if reminder.instant() > now {
        Ok(reminder)
    } else {
        Err(past)
    }
}

/// The hour of a day given with none, read here or by the model: 9:00 (R-22).
pub(super) fn day_hour() -> Time {
    Time::from_hms(9, 0, 0).expect("valid time")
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

/// What asks for a reminder (R-40): a command with none of these sets none, whatever the model
/// says.
const ASKS: [&str; 19] = [
    "remind me",
    "set a reminder",
    "create a reminder",
    "add a reminder",
    "don t let me forget",
    "recuerdame",
    "recuerdamelo",
    "recuerdamela",
    "recuerdamelos",
    "recuerdamelas",
    "me recuerdes",
    "me lo recuerdes",
    "pon un recordatorio",
    "ponme un recordatorio",
    "pon un reminder",
    "ponme un reminder",
    "crea un recordatorio",
    "añade un recordatorio",
    "que no se me olvide",
];

/// Said before a date that is a deadline, and not when to remind: "due Friday", "para el viernes".
const DEADLINE: [&str; 6] = ["due", "by", "before", "para", "antes", "vence"];

/// A to-do named by no name (R-42), as a model may write it.
const IT: [&str; 13] = [
    "it",
    "this",
    "that",
    "this one",
    "that one",
    "lo",
    "la",
    "eso",
    "esto",
    "ese",
    "esa",
    "recuerdamelo",
    "recuerdamela",
];

/// The words of `text`, with no colon left on one: "recuérdame: llamar a Ana".
fn spoken(text: &str) -> Vec<String> {
    let bare = |word: String| word.trim_matches(':').to_owned();
    dates::tokens(text).into_iter().map(bare).collect()
}

/// Whether the command `said` asks for a reminder.
pub(super) fn asked(said: &str) -> bool {
    let said = spoken(said).join(" ");
    ASKS.iter().any(|phrase| has(&said, phrase))
}

/// Whether the command ends in "later" (R-44), which a model may leave out of what it fills.
pub(super) fn ends_open(said: &str) -> bool {
    let said = spoken(said).join(" ");
    OPEN.iter()
        .any(|later| said.ends_with(&format!(" {later}")))
}

/// Whether `words`, a date in the command `said`, is a deadline there: the word that says so is
/// their first or up to two before them. "Un recordatorio para el viernes" is none.
pub(super) fn is_deadline(words: &str, said: &str) -> bool {
    let (words, said) = (spoken(words), spoken(said));
    let Some(at) = said
        .windows(words.len().max(1))
        .position(|window| window == &words[..])
    else {
        return false;
    };
    (at.saturating_sub(2)..=at).any(|i| {
        let before = i.checked_sub(1).map_or("", |i| said[i].as_str());
        DEADLINE.contains(&said[i].as_str())
            && !matches!(before, "recordatorio" | "reminder")
            && !before.starts_with("recuerdame")
    })
}

/// Whether every word of `words` is in `said`, in any place: "tomorrow at 5" is, in "remind me
/// tomorrow to call Ana at 5".
pub(super) fn all_in(words: &str, said: &str) -> bool {
    let said = spoken(said);
    spoken(words).iter().all(|word| said.contains(word))
}

/// Whether `name` is "it", and names no to-do.
pub(super) fn is_it(name: &str) -> bool {
    IT.contains(&spoken(name).join(" ").as_str())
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
