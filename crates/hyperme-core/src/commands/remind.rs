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

/// The parts of today, as [`dates`] says them.
const TODAY: [(&str, &str); 7] = [
    ("this morning", "today in the morning"),
    ("esta mañana", "today in the morning"),
    ("this afternoon", "today in the afternoon"),
    ("esta tarde", "today in the afternoon"),
    ("this evening", "today in the evening"),
    ("tonight", "today in the evening"),
    ("esta noche", "today in the evening"),
];

/// A reminder's own words, as [`dates`] says them.
const SAME: [(&str, &str); 3] = [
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
/// with no hour means [`DayRules::no_hour`] (R-22, R-62). Words not read whole are not guessed.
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
    words = day_parts(&words);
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
            None => format!("at {}", event::clock_text(rules.no_hour)),
        };
        said = resolve(&format!("{words} {hour}")).ok_or(NoReminder::NotRead)?;
    }
    let time = said.time.ok_or(NoReminder::NotRead)?;
    let reminder = Reminder::on(said.date, time, zone);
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

/// `words` with the parts of a day as [`dates`] says them: "tonight", "tomorrow afternoon", "Friday night".
pub(super) fn day_parts(words: &str) -> String {
    let said = |words: String, (ours, theirs): &(&str, &str)| replaced(&words, ours, theirs);
    let mut words = replaced(
        &TODAY.iter().fold(words.to_owned(), said),
        "night",
        "evening",
    );
    for part in ["morning", "afternoon", "evening"] {
        if !has(&words, &format!("the {part}")) {
            words = replaced(&words, part, &format!("in the {part}"));
        }
    }
    words
}

/// What asks for a reminder (R-40): a command with none of these sets none, whatever the model
/// says.
const ASKS: [&str; 24] = [
    "remind me",
    "set a reminder",
    "create a reminder",
    "add a reminder",
    "make a reminder",
    "put a reminder",
    "don t let me forget",
    "recuerdame",
    "recuerdamelo",
    "recuerdamela",
    "recuerdamelos",
    "recuerdamelas",
    "recuerdanos",
    "puedes recordarme",
    "puedes recordarmelo",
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

/// What may stand between a date and the word it goes with: "para el viernes", "by next Friday".
const BETWEEN: [&str; 12] = [
    "the", "el", "la", "los", "las", "on", "this", "next", "este", "esta", "proximo", "proxima",
];

/// Words of time on their own. A name that is also one ("May") asks too.
const DAYS: [&str; 41] = [
    "today",
    "tomorrow",
    "tonight",
    "morning",
    "afternoon",
    "evening",
    "night",
    "noon",
    "midday",
    "midnight",
    "weekend",
    "hoy",
    "mañana",
    "tarde",
    "noche",
    "mediodia",
    "medianoche",
    "january",
    "february",
    "march",
    "april",
    "may",
    "june",
    "july",
    "august",
    "september",
    "october",
    "november",
    "december",
    "enero",
    "febrero",
    "marzo",
    "abril",
    "mayo",
    "junio",
    "julio",
    "agosto",
    "septiembre",
    "octubre",
    "noviembre",
    "diciembre",
];

/// Words of time when they are counted, and not in "pedir hora" or "plan the week".
const UNITS: [&str; 22] = [
    "min", "mins", "minute", "minutes", "minuto", "minutos", "hour", "hours", "hora", "horas",
    "day", "days", "dia", "dias", "week", "weeks", "semana", "semanas", "month", "months", "mes",
    "meses",
];

/// What counts them, besides a number.
const COUNTS: [&str; 19] = [
    "half", "media", "this", "next", "last", "every", "each", "per", "few", "couple", "of", "de",
    "unos", "unas", "este", "esta", "proximo", "proxima", "cada",
];

/// A number after one of these may be an hour or a day: "around 5", "el 15".
const AT: [&str; 10] = [
    "at", "las", "la", "around", "about", "by", "past", "before", "sobre", "el",
];

/// What joins a second number to an hour: "las 5 y 20", "at 5 or 6".
const AND: [&str; 6] = ["y", "menos", "or", "o", "to", "and"];

/// Said before an hour: "half past five", "a las cinco".
const CLOCK: [&str; 7] = ["at", "las", "la", "past", "to", "around", "about"];

/// In the words of one reminder, they make it more than one: "todos los lunes", "from 5 to 7".
const SEVERAL: [&str; 13] = [
    "every", "each", "cada", "todos", "todas", "los", "daily", "weekly", "monthly", "between",
    "entre", "from", "desde",
];

/// Just before a date, they make it another thing's, or more than one: "la demo del jueves",
/// "every Monday".
const ELSE: [&str; 15] = [
    "every", "each", "cada", "last", "since", "from", "desde", "of", "del", "de", "between",
    "entre", "until", "till", "hasta",
];

/// The same in a to-do's title, where the date is the title's own.
const OWNERS: [&str; 10] = [
    "of", "from", "for", "by", "due", "before", "del", "de", "para", "durante",
];

/// A reminder read from the whole command does not start with one of these, nor with a number:
/// "for 2 hours" is how long something takes.
const NOT_FIRST: [&str; 11] = [
    "by", "de", "for", "until", "till", "hasta", "para", "a", "half", "media", "hora",
];

/// The most words of one time: "el viernes que viene a las 5 y media de la tarde".
const LONGEST: usize = 12;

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

/// The words of `text`, with no colon left on one ("recuérdame: llamar a Ana") and "p.m." as one.
fn spoken(text: &str) -> Vec<String> {
    let mut words: Vec<String> = Vec::new();
    for word in dates::tokens(text) {
        let word = word.trim_matches(':');
        if word == "m" && half_of_day(&words) {
            let half = words.pop().unwrap_or_default();
            words.push(format!("{half}m"));
        } else {
            words.push(word.to_owned());
        }
    }
    words
}

/// Whether `words` end in an hour and the "a" or "p" of "a.m." or "p.m.": "8 p", "8p".
fn half_of_day(words: &[String]) -> bool {
    match words {
        [.., hour, half] if half == "a" || half == "p" => is_hour(hour),
        [.., last] => is_digit(last) && last.ends_with(['a', 'p']),
        [] => false,
    }
}

fn is_digit(word: &str) -> bool {
    word.starts_with(|c: char| c.is_ascii_digit())
}

fn is_hour(word: &str) -> bool {
    is_digit(word) || dates::hour_word(word).is_some()
}

fn is_number(word: &str) -> bool {
    is_hour(word)
        || dates::number(word).is_some()
        || NUMBERS.iter().any(|(number, _)| *number == word)
}

/// Whether the command `said` asks for a reminder.
pub(crate) fn asked(said: &str) -> bool {
    let said = spoken(said).join(" ");
    ASKS.iter().any(|phrase| has(&said, phrase))
}

/// Whether `words`, a date in the command `said`, is a deadline there: the word that says so is
/// their first or just before them. "Para cenar mañana" is none, nor is any "para" after
/// "recordatorio": "un recordatorio de llamar a Ana para el viernes".
pub(super) fn is_deadline(words: &str, said: &str) -> bool {
    let (words, said) = (spoken(words), spoken(said));
    let at = (0..said.len()).find(|&at| !words.is_empty() && said[at..].starts_with(&words));
    let Some(at) = at else {
        return false;
    };
    let mut by = at;
    if DEADLINE.contains(&said[at].as_str()) {
        let between = |w: &str| BETWEEN.contains(&w) || matches!(w, "de" | "del");
        let date = (at + 1..said.len()).find(|&i| !between(&said[i]));
        let is_date = |i: usize| {
            let end = matches!(
                said[i].as_str(),
                "end" | "eod" | "fin" | "final" | "finales"
            );
            end || is_time(&said, i)
        };
        if !date.is_some_and(is_date) {
            return false;
        }
    } else {
        let Some(before) = before(&said, at) else {
            return false;
        };
        // "Antes del viernes".
        let of = matches!(said[before].as_str(), "de" | "del");
        by = if of { before.saturating_sub(1) } else { before };
    }
    let asks = by.checked_sub(1).map_or("", |i| said[i].as_str());
    let noun = |word: &String| matches!(word.as_str(), "recordatorio" | "reminder");
    if said[by] == "para" && said[..by].iter().any(noun) {
        return false;
    }
    DEADLINE.contains(&said[by].as_str())
        && !matches!(asks, "recordatorio" | "reminder")
        && !asks.starts_with("recuerdame")
}

/// The date of a deadline, without the words that say it is one: "by Friday", "antes del viernes".
pub(super) fn date_of(deadline: &str) -> String {
    let lead = |w: &String| DEADLINE.contains(&w.as_str()) || matches!(w.as_str(), "de" | "del");
    let words: Vec<String> = spoken(deadline).into_iter().skip_while(lead).collect();
    words.join(" ")
}

/// The time in the command `said`, when the model gave none (R-43): the first words [`read`] takes
/// that are no deadline and not in `named`, what the command calls its to-do.
pub(super) fn find(
    said: &str,
    named: &str,
    now: UtcDateTime,
    zone: &dyn Zone,
    rules: &DayRules,
) -> Option<String> {
    let words = spoken(said);
    let names = spoken(named);
    let starts = |at: &usize| {
        let word = words[*at].as_str();
        !NOT_FIRST.contains(&word) && !is_number(word)
    };
    (0..words.len()).filter(starts).find_map(|at| {
        let last = words.len().min(at + LONGEST);
        let run = (at + 1..=last)
            .rev()
            .map(|end| &words[at..end])
            .find(|run| read(&run.join(" "), now, zone, rules) != Err(NoReminder::NotRead))?;
        let time = run.join(" ");
        let theirs = dates::said_in(&time, named)
            || run.iter().any(|word| is_day(word) && names.contains(word));
        (!theirs && !is_deadline(&time, said)).then_some(time)
    })
}

/// Whether the command `said` has a time that `saved`, the words of what will be saved, leave out,
/// or have only a part of, or whether one of `saved` is more than one time. A time in `names`, what
/// the command calls a to-do on the list, does not count, nor one that is a title's own
/// ("Thursday's demo"), in `titles`.
pub(super) fn left_out(said: &str, saved: &[String], names: &[String], titles: &[String]) -> bool {
    if saved.iter().any(|part| is_several(&spoken(part))) {
        return true;
    }
    let words = spoken(said);
    let mut used = vec![false; words.len()];
    for name in names {
        take(&words, &mut used, &spoken(name));
    }
    let named = used.clone();
    for part in saved {
        take(&words, &mut used, &spoken(part));
    }
    let titles = spoken(&titles.join(" "));
    // "Las cinco y veinticinco": minutes, unless a title says "comprar leche" there.
    let minutes = |i: usize| {
        i > 1 && matches!(words[i - 1].as_str(), "y" | "menos") && is_clock(&words, i - 2)
    };
    (0..words.len()).filter(|&i| !named[i]).any(|i| {
        if used[i] {
            is_time(&words, i) && is_of_another(&words, &used, i)
        } else {
            let titled = titles.contains(&words[i]);
            (minutes(i) && !titled) || (is_time(&words, i) && !(titled && is_owned(&words, i)))
        }
    })
}

/// Whether `words`, saved as one time, are a repetition or two times: "every Monday at 9", "at 5
/// or 6".
fn is_several(words: &[String]) -> bool {
    let is = |i: usize, some: &[&str]| some.contains(&words[i].as_str());
    let day = |i: usize| {
        dates::weekday(&words[i]).is_some()
            || is(i, &["today", "tomorrow", "hoy"])
            || (is(i, &["mañana"]) && !(i > 0 && is(i - 1, &["la"])))
    };
    let days = |word: &String| {
        let one = word.strip_suffix('s').and_then(dates::weekday);
        one.is_some() && dates::weekday(word).is_none()
    };
    if words.iter().any(days) || (0..words.len()).any(|i| is(i, &SEVERAL)) {
        return true;
    }
    let joins = |&j: &usize| is(j, &["and", "or", "y", "o", "to", "a", "al"]);
    (1..words.len()).filter(joins).any(|j| {
        let marks = |i: usize| is(i, &["at", "las", "la", "el"]);
        let skipped = |i: usize| is(i, &BETWEEN) || is(i, &["at", "a"]);
        let Some(next) = (j + 1..words.len()).find(|&i| !skipped(i)) else {
            return false;
        };
        let hour = is_hour(&words[next]) && (is(j, &["and", "or", "o"]) || (j..next).any(marks));
        let clock = (0..j).any(|i| is_clock(words, i));
        (hour && clock) || (day(next) && (clock || (0..j).any(day)))
    })
}

/// Whether `words` have an hour, read or not: "tomorrow at half past five".
pub(super) fn has_hour(words: &str) -> bool {
    let words = spoken(words);
    let named = |i: usize| matches!(words[i].as_str(), "midnight" | "midday" | "medianoche");
    (0..words.len()).any(|i| named(i) || is_clock(&words, i))
}

/// Whether `words[i]` is an hour, by its form or by the word before it.
fn is_clock(words: &[String], i: usize) -> bool {
    let word = words[i].as_str();
    let ends = |end: &&str| word.ends_with(*end);
    word.contains(':')
        || matches!(word, "am" | "pm")
        || (is_digit(word) && ["am", "pm", "h"].iter().any(ends))
        || (is_hour(word) && i > 0 && CLOCK.contains(&words[i - 1].as_str()))
}

/// Marks `part` as used in `words`: together where it was said so, else word by word.
fn take(words: &[String], used: &mut [bool], part: &[String]) {
    let whole = (0..words.len())
        .find(|&at| words[at..].starts_with(part) && !used[at..at + part.len()].contains(&true));
    if let Some(at) = whole {
        used[at..at + part.len()].fill(true);
        return;
    }
    for word in part {
        if let Some(i) = (0..words.len()).find(|&i| !used[i] && words[i] == *word) {
            used[i] = true;
        }
    }
}

/// The word `words[i]` goes with, past an article: "para" in "para el viernes". For a length its
/// number is passed too: "for" in "for 2 hours".
fn before(words: &[String], i: usize) -> Option<usize> {
    let counted = UNITS.contains(&words[i].as_str());
    (0..i).rev().find(|&b| {
        let word = words[b].as_str();
        !BETWEEN.contains(&word) && !(counted && is_number(word))
    })
}

/// Whether the time at `words[i]`, which will be saved, is said of something else or is one of
/// several, by a word beside it that will not: "la demo del jueves", "every Monday".
fn is_of_another(words: &[String], used: &[bool], i: usize) -> bool {
    let after = words.get(i + 1).filter(|_| !used[i + 1]);
    if after.is_some_and(|w| matches!(w.as_str(), "s" | "pasado" | "pasada")) {
        return true;
    }
    // "Por la mañana" is not tomorrow, and "los lunes" are many.
    let article = i.checked_sub(1).filter(|&b| !used[b]);
    let article = article.map_or("", |b| words[b].as_str());
    if article == "los" || (article == "la" && words[i] == "mañana") {
        return true;
    }
    before(words, i).filter(|&b| !used[b]).is_some_and(|b| {
        let asks = b.checked_sub(1).map_or("", |a| words[a].as_str());
        let lasts = matches!(words[b].as_str(), "for" | "durante") && asks != "reminder";
        ELSE.contains(&words[b].as_str()) || (lasts && UNITS.contains(&words[i].as_str()))
    })
}

/// Whether the time at `words[i]` is said as a part of what the to-do is about.
fn is_owned(words: &[String], i: usize) -> bool {
    words.get(i + 1).is_some_and(|w| w == "s")
        || before(words, i).is_some_and(|b| OWNERS.contains(&words[b].as_str()))
}

/// A word of time on its own: "Thursday", "tonight", "los lunes", "January".
fn is_day(word: &str) -> bool {
    let one = word.strip_suffix('s').unwrap_or(word);
    dates::weekday(word).is_some() || dates::weekday(one).is_some() || DAYS.contains(&word)
}

/// Whether `words[i]` looks like a time, or a part of one, read or not. In doubt it does: a
/// question costs less than a time that is lost.
fn is_time(words: &[String], i: usize) -> bool {
    let back = |n: usize| i.checked_sub(n).map_or("", |b| words[b].as_str());
    let (word, prev) = (words[i].as_str(), back(1));
    let next = words.get(i + 1).map_or("", String::as_str);
    let ends = |ends: &[&str]| is_digit(word) && ends.iter().any(|end| word.ends_with(end));
    let joined = AND.contains(&prev) && is_hour(back(2)) && AT.contains(&back(3));
    // "At five thirty", and not "at five a call".
    let count = is_number(word) && !matches!(word, "a" | "an" | "one" | "un" | "una" | "uno");
    let minutes = count && is_hour(prev) && AT.contains(&back(2));
    match word {
        // "At once".
        "once" if !matches!(prev, "las" | "la") => false,
        "am" | "pm" => is_number(prev),
        "cuarto" | "media" | "pico" if matches!(prev, "y" | "menos") => true,
        "quarter" | "half" if matches!(next, "to" | "past") => true,
        "half" if prev == "at" || (prev == "a" && back(2) == "and") => true,
        "rato" | "soon" | "pronto" => true,
        // "No llegar tarde".
        "tarde" => matches!(prev, "la" | "esta" | "mas") || is_day(prev),
        "bit" | "while" | "moment" | "momento" => matches!(back(2), "in" | "en"),
        _ if UNITS.contains(&word) => is_number(prev) || COUNTS.contains(&prev) || next == "que",
        _ => {
            is_day(word)
                || word.contains(':')
                || ends(&["am", "pm", "h", "st", "nd", "rd", "th"])
                || (is_hour(word) && AT.contains(&prev))
                || (is_number(word) && joined)
                || minutes
        }
    }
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

/// Before the name of a to-do the person already has (R-41): "of the budget", "lo del presupuesto".
const OF: [&str; 11] = [
    "of the",
    "of my",
    "about the",
    "about my",
    "lo del",
    "lo de",
    "lo de la",
    "lo de los",
    "lo de las",
    "lo de el",
    "lo de mi",
];

/// What may be left of "remind me of the budget at 5" besides the to-do and the time.
const COURTESY: [&str; 8] = [
    "please", "por", "favor", "can", "could", "you", "puedes", "hyper",
];

/// Whether `said` is only "remind me of the X" ("recuérdame lo del X") and `times`, X being what a
/// new to-do is called (R-41). "Remind me to X", "of a X" or one more word is not.
pub(super) fn is_of(title: &str, times: &[String], said: &str) -> bool {
    if times.iter().any(|words| is_deadline(words, said)) {
        return false;
    }
    let mut name = spoken(title);
    let lead = |word: &String| {
        let article = matches!(
            word.as_str(),
            "the" | "my" | "la" | "el" | "los" | "las" | "mi"
        );
        article || matches!(word.as_str(), "lo" | "de" | "del")
    };
    name.drain(..name.iter().take_while(|word| lead(word)).count());
    if name.is_empty() {
        return false;
    }
    let name = name.join(" ");
    let said = format!(" {} ", spoken(said).join(" "));
    let times = spoken(&times.join(" "));
    let rest = |ask: &str, of: &str| {
        let (before, after) = said.split_once(&format!(" {ask} "))?;
        let (between, after) = format!(" {after}")
            .split_once(&format!(" {of} {name} "))
            .map(|(between, after)| (between.to_owned(), after.to_owned()))?;
        Some(format!("{before} {between} {after}"))
    };
    let only_times = |rest: String| {
        let mut rest = rest.split_whitespace();
        rest.all(|word| COURTESY.contains(&word) || times.iter().any(|time| time == word))
    };
    ["remind me", "recuerdame", "recordarme"]
        .iter()
        .any(|ask| (OF.iter().filter_map(|of| rest(ask, of))).any(only_times))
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
