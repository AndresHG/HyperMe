//! "Hyper, remember …" (spec 12, R-24 and R-25): the tool the command's own model call may choose,
//! and its answer read into a fact. Whose page it goes to is [`super::who`]'s to say.

use serde::Deserialize;
use serde_json::{Value, json};

use time::{Date, Month, PrimitiveDateTime};

use super::change::{Detail, Open};
use super::copies::shown;
use super::fact::{Fact, FactKind, is_date, one_line};
use super::link::is_user;
use super::who::words;
use crate::commands::dates::{FILLER, Reading, resolve_on, said_in, weekday};
use crate::commands::tools::{object, text, when};
use crate::tasks::DayRules;

pub const NAME: &str = "remember";
pub const DESCRIPTION: &str =
    "Keep a fact the user asks to remember about a person, a company, a project or themselves.";

/// Only the sentence must be there: without a name a card asks, and without `sensitive` the fact is
/// private (R-25, R-26).
pub fn schema() -> Value {
    let mut fields = vec![
        text(
            "sentence",
            "The fact as one short sentence, without the name when it starts with it, and in lower case unless it starts with another name: \"prefers a call to email\".",
        ),
        text(
            "about",
            "Whom or what it is about, as said; \"me\" for the user. A commitment is about whoever owes it: \"we\" is the user. Leave it out when nobody is named.",
        ),
        (
            "names".to_owned(),
            json!({"type": "array", "maxItems": MOST, "items": {"type": "string"}, "description": "The other people, companies and projects named in the sentence, each whole and as written there. No pronouns."}),
        ),
        (
            "kind".to_owned(),
            json!({"type": "string", "enum": FactKind::names()}),
        ),
        (
            "sensitive".to_owned(),
            json!({"type": "boolean", "description": "True for health, a person's money, beliefs or private life."}),
        ),
        (
            "search".to_owned(),
            json!({"type": "array", "maxItems": MOST, "items": {"type": "string"}, "description": "Words to find it by in the other language, English or Spanish."}),
        ),
    ];
    fields.extend(when(
        "date",
        "date_iso",
        json!({"pattern": r"^\d{4}(-\d{2}){0,2}$", "description": "Since when it is true, only if said: \"since March\". ISO 8601, a month or a year alone when no day was said."}),
    ));
    fields.extend(when(
        "due",
        "due_iso",
        json!({"pattern": r"^\d{4}-\d{2}(-\d{2})?$", "description": "The day it speaks of, a deadline or the day of an event, only if said. Not when something starts or ends. ISO 8601, a month alone when no day was said. The sentence keeps the day as said."}),
    ));
    object(fields, &["sentence"])
}

/// The most names and the most search words kept.
const MOST: usize = 8;

/// What the user told Hyper, before it has a page and an id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Told {
    /// `None`: a card asks whose it is (R-25).
    pub about: Option<String>,
    /// Who and what else is named in the words, for [`super::link`]. The model's word for it: only
    /// what is in the words counts.
    pub names: Vec<String>,
    pub fact: Fact,
    pub search: Vec<String>,
}

impl Told {
    /// Reads the tool's arguments, already checked against [`schema`]. `heard` is what the user said
    /// at `now`, their local time: a day whose words are not in it is dropped. `None` when there is
    /// nothing to remember.
    pub fn read(
        arguments: &Value,
        heard: &str,
        now: PrimitiveDateTime,
        rules: &DayRules,
    ) -> Option<Self> {
        #[derive(Deserialize)]
        struct Answer {
            sentence: String,
            about: Option<String>,
            kind: Option<FactKind>,
            sensitive: Option<bool>,
            #[serde(default)]
            search: Vec<String>,
            #[serde(default)]
            names: Vec<String>,
            date: Option<String>,
            date_iso: Option<String>,
            due: Option<String>,
            due_iso: Option<String>,
        }
        let answer = Answer::deserialize(arguments).ok()?;
        let some =
            |text: String| Some(one_line(&text)).filter(|t| t.contains(char::is_alphanumeric));
        let list = |all: Vec<String>| all.into_iter().filter_map(some).take(MOST).collect();
        let mut sentence = only_words(&some(answer.sentence)?)?;
        let of = match answer.kind {
            Some(FactKind::Commitment) => Of::Promise,
            _ => Of::Event,
        };
        let mut sure = |said: Option<String>, model: Option<String>, of| {
            let said = said.filter(|said| said_in(said, heard))?;
            let day = model.and_then(|model| sure_day(&said, heard, &model, of, now, rules));
            let filler = |w: &String| FILLER.contains(&w.as_str());
            if !said_in(&said, &sentence) && !words(&said).iter().all(filler) {
                sentence.truncate(
                    sentence
                        .trim_end_matches(['.', ',', ';', ':', '!', '?', '…', ' '])
                        .len(),
                );
                sentence += &format!(", {}", plain(&one_line(&said)));
            }
            day
        };
        let since = sure(answer.date, answer.date_iso, Of::Since);
        let due = sure(answer.due, answer.due_iso, of);
        Some(Self {
            about: answer.about.map(|name| plain(&name)).and_then(some),
            names: list(answer.names.iter().map(|name| plain(name)).collect()),
            fact: Fact {
                words: sentence,
                kind: answer.kind,
                due: due.filter(|day| day.len() > 4),
                dates: Some(since.unwrap_or_else(|| now.date().to_string())),
                told: true,
                private: answer.sensitive != Some(false),
                ..Fact::default()
            },
            search: list(answer.search),
        })
    }

    /// For a page that is not whom it was about: the user chose another, or a card asked who owes
    /// it. The sentence was told without the name, which goes back in front, also when it is in it
    /// already: "Ana" may be there as part of somebody else's.
    pub fn on_another_page(mut self) -> Self {
        let Some(about) = self.about.clone().filter(|name| !is_user(name)) else {
            return self;
        };
        self.fact.words = format!("{about}: {}", self.fact.words);
        self.names.insert(0, about);
        self
    }

    /// What the log keeps beside the line; `heard` is what the user said, and `open` the names that
    /// [`super::link`] gave back.
    pub fn detail(&self, id: &str, heard: &str, open: Vec<Open>) -> Detail {
        Detail {
            fact: id.to_owned(),
            said: heard.to_owned(),
            search: self.search.clone(),
            open,
        }
    }
}

const MONTHS: [[&str; 5]; 12] = [
    ["january", "jan", "enero", "", ""],
    ["february", "feb", "febrero", "", ""],
    ["march", "mar", "marzo", "", ""],
    ["april", "apr", "abril", "", ""],
    ["may", "mayo", "", "", ""],
    ["june", "jun", "junio", "", ""],
    ["july", "jul", "julio", "", ""],
    ["august", "aug", "agosto", "", ""],
    ["september", "sept", "sep", "septiembre", "setiembre"],
    ["october", "oct", "octubre", "", ""],
    ["november", "nov", "noviembre", "", ""],
    ["december", "dec", "diciembre", "", ""],
];
const SINCE: [&str; 3] = ["since", "from", "desde"];
const PAST: [&str; 4] = ["last", "past", "pasado", "ultimo"];
const AHEAD: [&str; 5] = ["next", "this", "este", "proximo", "viene"];
/// Beside a day they change nothing.
const BESIDE: [&str; 8] = ["para", "for", "dia", "del", "que", "of", "in", "en"];
/// With one of these the day named is not the day meant.
const OTHER: [&str; 20] = [
    "not", "no", "nor", "never", "nunca", "ni", "before", "after", "until", "till", "than",
    "except", "antes", "despues", "hasta", "salvo", "prior", "every", "cada", "menos",
];

/// What a day is said of.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Of {
    Since,
    Promise,
    Event,
}

/// The day that `said`, part of `heard`, speaks of: the model's, and only as far as the words confirm
/// it. They do when our own reader finds the same day, or when it is the weekday, the month or the
/// year said. When the two differ either may be right, so there is none. No crate that is kept by
/// more than one person reads Spanish, and a longer list of our own would always miss a way to say
/// it.
fn sure_day(
    said: &str,
    heard: &str,
    model: &str,
    of: Of,
    now: PrimitiveDateTime,
    rules: &DayRules,
) -> Option<String> {
    let day = real_day(model)?;
    let spoken = words(said);
    if another_day(&words(heard), &spoken) {
        return None;
    }
    if said.trim() == model {
        return Some(model.to_owned());
    }
    let today = rules.day_of(now);
    let behind = (today - day).whole_days();
    let all = without_the_hour(&spoken);
    let has = |list: &[&str]| all.iter().any(|w| list.contains(&w.as_str()));
    let past = has(&PAST);
    let weekdays: Vec<_> = all.iter().filter_map(|w| weekday(w)).collect();
    let the_weekday = weekdays == [day.weekday()];

    // Our own reader only looks forward: "since yesterday", and "met them on Monday", but for what
    // was promised.
    let yesterday = ["yesterday", "ayer"];
    let bare = |w: &String| weekday(w).is_some() || among(&[&FILLER, &SINCE, &PAST], w);
    let was = if has(&yesterday) {
        behind == 1 && all.iter().all(|w| among(&[&yesterday, &SINCE, &FILLER], w))
    } else {
        the_weekday
            && all.iter().all(bare)
            && (past || of != Of::Promise)
            && (i64::from(past)..=6 + i64::from(past)).contains(&behind)
    };
    if was {
        return Some(day.to_string());
    }
    // Our reader knows "in the morning", and not "tomorrow morning" or "para el viernes".
    let told: Vec<_> = said.split_whitespace().collect();
    let loose = |n: usize| match told[n].to_lowercase().as_str() {
        "para" | "for" | "dentro" => true,
        "morning" | "afternoon" | "evening" => n == 0 || !told[n - 1].eq_ignore_ascii_case("the"),
        _ => false,
    };
    let less: Vec<_> = (0..told.len())
        .filter(|n| !loose(*n))
        .map(|n| told[n])
        .collect();
    if let Some(ours) = resolve_on(&less.join(" "), now, rules, Reading::Task) {
        // "One day" and "at 5" name none.
        let named = ["today", "hoy", "tomorrow", "manana", "in", "en", "dentro"];
        let named = !weekdays.is_empty() || has(&named);
        return (named && ours.date == day).then(|| day.to_string());
    }
    let year = day.year().to_string();
    let years: Vec<_> = all.iter().filter(|w| digits(w) == 4).collect();
    // "Last year", and not "the year 2021".
    let another_year = years.is_empty() && has(&["year", "ano"]);
    if another_year || has(&OTHER) || has(&["each", "todos", "todas"]) {
        return None;
    }

    if years.iter().any(|w| **w != year) {
        return None;
    }
    let mut months = (1..).zip(MONTHS).filter(|(_, names)| has(names));
    let month = months.next();
    let names = month.map_or([""; 5], |(_, names)| names);
    // The number of the day: not the year of "enero del 27", nor the order of "the 2nd Saturday".
    let number = |n: usize| {
        let of_a_month =
            n > 1 && among(&[&["de", "del"]], &all[n - 1]) && among(&[&names], &all[n - 2]);
        let in_order = all.get(n + 1).is_some_and(|w| weekday(w).is_some());
        (1..=2).contains(&digits(&all[n])) && !of_a_month && !in_order
    };
    let numbers: Vec<_> = (0..all.len()).filter(|n| number(*n)).collect();
    let the_number =
        matches!(numbers[..], [n] if all[n][..digits(&all[n])].parse() == Ok(day.day()));
    let known = |n: usize| {
        let w = &all[n];
        number(n)
            || digits(w) == 4
            || weekday(w).is_some()
            || among(&[&FILLER, &SINCE, &PAST, &AHEAD, &BESIDE, &names], w)
    };
    let known = (0..all.len()).all(known);
    let Some((month, _)) = month else {
        // "El viernes 25".
        let near = (if of == Of::Promise { -31..=0 } else { -31..=31 }).contains(&behind);
        if known && the_weekday && the_number && near {
            return Some(day.to_string());
        }
        return (!years.is_empty()).then_some(year);
    };
    if months.next().is_some() || month != u8::from(day.month()) {
        return None;
    }
    // Without a year, a day most of a year away may be a slip of the model's in the year.
    let far = if past || of == Of::Since { 366 } else { 183 };
    let ahead = if has(&AHEAD) { -366 } else { -300 };
    if years.is_empty() && !(ahead..=far).contains(&behind) {
        return None;
    }
    let exact = model.len() == 10 && the_number && (weekdays.is_empty() || the_weekday) && known;
    let sure = model.get(..if exact { 10 } else { 7 })?;
    // "Last January", and not "the last day of January".
    let beside = |w: &[String]| {
        let named = |n: usize| among(&[&names], &w[n]);
        (among(&[&PAST], &w[0]) && named(1)) || (named(0) && w[1] == "pasado")
    };
    let today = &today.to_string()[..sure.len()];
    let wrong = if past && (exact || all.windows(2).any(beside)) {
        sure >= today
    } else if has(&["since"]) {
        sure > today
    } else {
        sure < today && years.is_empty() && (of == Of::Promise || has(&AHEAD))
    };
    (!wrong).then(|| sure.to_owned())
}

fn among(lists: &[&[&str]], word: &str) -> bool {
    lists.iter().any(|list| list.contains(&word))
}

/// How many digits a word begins with.
fn digits(word: &str) -> usize {
    word.bytes().take_while(u8::is_ascii_digit).count()
}

/// Whether what was heard around `said` makes it another day, which the model may leave out: "not on
/// Friday", "a week on Friday", "el 15 de enero de 2028". Past the small words on each side, the next
/// one is about days too.
fn another_day(heard: &[String], said: &[String]) -> bool {
    let small = [
        "single",
        "second",
        "third",
        "segundo",
        "tercer",
        "un",
        "una",
        "one",
        "two",
        "dos",
        "other",
        "or",
        "o",
        "y",
        "and",
        "to",
        "hace",
        "al",
        "this",
        "este",
        "por",
        "dentro",
        "partir",
        "morning",
        "noon",
        "afternoon",
        "evening",
        "manana",
        "tarde",
        "noche",
    ];
    let small =
        |w: &&String| among(&[&FILLER, &SINCE, &BESIDE, &small], w) || (1..=2).contains(&digits(w));
    let units = [
        "week", "weeks", "days", "dias", "month", "months", "year", "years", "semana", "semanas",
        "mes", "meses", "ano", "anos",
    ];
    let more = [
        "next",
        "proximo",
        "coming",
        "siguiente",
        "each",
        "ago",
        "following",
        "fortnight",
        "eve",
        "vispera",
        "instead",
        "vez",
        "apart",
        "excepto",
    ];
    let of_days = |w: &String| {
        weekday(w).is_some()
            || digits(w) == 4
            || among(&[&PAST, &OTHER, &units, &more], w)
            || MONTHS.iter().any(|names| names.contains(&w.as_str()))
    };
    let around = |at: usize| {
        let before = heard[..at].iter().rev().find(|w| !small(w));
        let after = heard[at + said.len()..].iter().find(|w| !small(w));
        // "Los viernes" are all of them, and "viene" is a verb before a day.
        before.is_some_and(|w| of_days(w) || w == "los")
            || after.is_some_and(|w| of_days(w) || w == "viene")
    };
    let mut places = heard.windows(said.len().max(1)).enumerate();
    places.any(|(at, w)| w == said && around(at))
}

/// The words of a day without its hour or its part of the day: "at 10:30", "a las 10 de la mañana".
fn without_the_hour(all: &[String]) -> Vec<String> {
    let mut kept: Vec<String> = Vec::new();
    let mut n = 0;
    while let Some(w) = all.get(n) {
        let after = |by: usize| all.get(n + by).map_or("", |w| w.as_str());
        let part = matches!(
            (w.as_str(), after(1), after(2)),
            ("por" | "de", "la", "manana" | "tarde" | "noche")
                | ("in", "the", "morning" | "afternoon" | "evening")
        );
        let hour = matches!(w.as_str(), "at" | "las" | "la") && digits(after(1)) > 0;
        let alone = matches!(
            w.as_str(),
            "morning" | "afternoon" | "evening" | "am" | "pm"
        ) || (digits(w) > 0 && matches!(&w[digits(w)..], "am" | "pm" | "h"));
        n += if part {
            3
        } else if hour {
            2 + usize::from(digits(after(2)) == 2)
        } else {
            1
        };
        if !(part || alone) {
            kept.push(w.clone());
        }
    }
    kept
}

/// The day, or the first one of a month or a year. `None` when there is no such day.
fn real_day(day: &str) -> Option<Date> {
    let mut parts = day.split('-').map(|part| part.parse::<u16>().ok());
    let mut part = || parts.next().flatten();
    let (year, month, date) = (part()?, part().unwrap_or(1), part().unwrap_or(1));
    let month = Month::try_from(u8::try_from(month).ok()?).ok()?;
    let real = Date::from_calendar_date(year.into(), month, u8::try_from(date).ok()?);
    real.ok().filter(|_| is_date(day))
}

/// A model's words without links, which nobody checked.
fn plain(text: &str) -> String {
    let mut text = text.to_owned();
    loop {
        let less = shown(&text).replace("[[", "").replace("]]", "");
        if less == text {
            return text;
        }
        text = less;
    }
}

/// A model's sentence without what a line would read as something else: links, a box, and the marks
/// at its end, however many. Dates in brackets are words of the sentence.
fn only_words(sentence: &str) -> Option<String> {
    let mut text = plain(sentence);
    loop {
        let mut rest = text.trim();
        while let Some(less) = ["- ", "[ ] ", "[x] ", "[X] "]
            .iter()
            .find_map(|mark| rest.strip_prefix(mark))
        {
            rest = less.trim_start();
        }
        let fact = Fact::read(&format!("- {rest}"))?;
        let dates = fact.dates.map(|dates| format!(" ({dates})"));
        let less = fact.words + &dates.unwrap_or_default();
        if less == text {
            return Some(text);
        }
        text = less;
    }
}
