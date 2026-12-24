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
        let promise = answer.kind == Some(FactKind::Commitment);
        let mut sure = |said: Option<String>, model: Option<String>, promise| {
            let said = said.filter(|said| said_in(said, heard))?;
            let day = sure_day(&said, model.as_deref(), promise, now, rules);
            // What is not saved as said stays in words.
            let whole = day
                .as_ref()
                .is_some_and(|day| day.len() >= model.map_or(10, |m| m.len()));
            let filler = |w: &String| FILLER.contains(&w.as_str());
            if !whole && !said_in(&said, &sentence) && !words(&said).iter().all(filler) {
                sentence += &format!(", {}", plain(&one_line(&said)));
            }
            day
        };
        let since = sure(answer.date, answer.date_iso, false);
        let due = sure(answer.due, answer.due_iso, promise);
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

/// The day that `said` speaks of, only as far as the words themselves confirm it: read by our own
/// reader, or the model's when it is the weekday, the month or the year that was said. In doubt
/// there is none: no crate that is kept by more than one person reads Spanish, and a longer list of
/// our own would always miss a way to say it.
fn sure_day(
    said: &str,
    model: Option<&str>,
    promise: bool,
    now: PrimitiveDateTime,
    rules: &DayRules,
) -> Option<String> {
    let today = rules.day_of(now);
    let all = words(said);
    let has = |list: &[&str]| all.iter().any(|w| list.contains(&w.as_str()));
    let days: Vec<_> = all.iter().filter_map(|w| weekday(w)).collect();
    let model = model.and_then(|day| Some((day, real_day(day)?)));
    if all.last().is_some_and(|w| w == "yesterday" || w == "ayer")
        && all
            .iter()
            .rev()
            .skip(1)
            .all(|w| SINCE.contains(&w.as_str()))
    {
        return today.previous_day().map(|day| day.to_string());
    }
    let only = |w: &String| {
        let w = w.as_str();
        weekday(w).is_some() || FILLER.contains(&w) || SINCE.contains(&w) || PAST.contains(&w)
    };
    let past = has(&PAST);
    // "Met them on Monday": our own reader only looks forward. Not for what was promised.
    if let (Some((_, day)), [one]) = (model, days.as_slice())
        && all.iter().all(only)
        && day.weekday() == *one
        && (past || !promise)
        && (i64::from(past)..=6 + i64::from(past)).contains(&(today - day).whole_days())
    {
        return Some(day.to_string());
    }
    if let Some(ours) = resolve_on(said, now, rules, Reading::Task) {
        // A bare weekday is the next one only when that is sure.
        let ahead = days.is_empty() || promise || has(&AHEAD);
        let agree = model.is_some_and(|(_, day)| day == ours.date);
        return (ahead || agree).then(|| ours.date.to_string());
    }
    let (iso, day) = model?;
    if said.trim() == iso {
        return Some(iso.to_owned());
    }
    // How many words begin with a number of so many digits.
    let digits = |w: &String| w.bytes().take_while(u8::is_ascii_digit).count();
    let years: Vec<_> = all.iter().filter(|w| digits(w) == 4).collect();
    let year = day.year().to_string();
    if years.iter().any(|w| **w != year)
        || (years.is_empty() && (day - today).whole_days().abs() > 366)
    {
        return None;
    }
    let mut months = (1..).zip(MONTHS).filter(|(_, names)| has(names));
    let Some((month, _)) = months.next() else {
        let alone = all
            .iter()
            .all(|w| digits(w) == 4 || w == "in" || w == "en" || only(w));
        return (alone && !years.is_empty()).then_some(year);
    };
    if months.next().is_some() || month != u8::from(day.month()) {
        return None;
    }
    // Not the hour of "at 10" and "a las 10".
    let hour = |n: usize| n > 0 && matches!(all[n - 1].as_str(), "at" | "las");
    let numbers = all
        .iter()
        .enumerate()
        .filter(|(n, w)| (1..=2).contains(&digits(w)) && !hour(*n));
    let numbers: Vec<_> = numbers.map(|(_, w)| w[..digits(w)].parse().ok()).collect();
    let exact = iso.len() == 10
        && numbers == [Some(day.day())]
        && days.iter().all(|one| *one == day.weekday());
    iso.get(..if exact { 10 } else { 7 }).map(str::to_owned)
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
