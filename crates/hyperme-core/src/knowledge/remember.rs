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
use crate::commands::dates::{Reading, check_one, said_in, weekday};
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
        // No reader of ours for "since Friday": it looks forward, and that Friday is behind.
        let since = answer.date.filter(|words| said_in(words, heard));
        let since = since.and_then(|words| as_said(&words, &answer.date_iso?));
        let (words, day) = (answer.due.as_deref(), answer.due_iso.as_deref());
        let due = if answer.kind != Some(FactKind::Commitment) && is_behind(words, day, now.date())
        {
            words
                .filter(|w| said_in(w, heard))
                .and_then(|w| as_said(w, day?))
        } else {
            let due = check_one(words, day, heard, now, rules, Reading::Task);
            due.and_then(|d| as_said(words?, d.value().get(..10).unwrap_or(d.value())))
        };
        Some(Self {
            about: answer.about.map(|name| plain(&name)).and_then(some),
            names: list(answer.names.iter().map(|name| plain(name)).collect()),
            fact: Fact {
                words: only_words(&some(answer.sentence)?)?,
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

/// Words that name a month.
const MONTHS: [&str; 39] = [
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
    "jan",
    "feb",
    "mar",
    "apr",
    "jun",
    "jul",
    "aug",
    "sep",
    "sept",
    "oct",
    "nov",
    "dec",
    "enero",
    "febrero",
    "marzo",
    "abril",
    "mayo",
    "junio",
    "julio",
    "agosto",
    "septiembre",
    "setiembre",
    "octubre",
    "noviembre",
    "diciembre",
    "month",
    "mes",
];
/// Words that make a day of it, beside digits, weekdays and "fifteenth".
const DAYS: [&str; 55] = [
    "today",
    "hoy",
    "tomorrow",
    "manana",
    "yesterday",
    "ayer",
    "end",
    "fin",
    "final",
    "finales",
    "twenty",
    "thirty",
    "primero",
    "uno",
    "dos",
    "tres",
    "cuatro",
    "cinco",
    "seis",
    "siete",
    "ocho",
    "nueve",
    "diez",
    "once",
    "doce",
    "trece",
    "catorce",
    "quince",
    "dieciseis",
    "diecisiete",
    "dieciocho",
    "diecinueve",
    "veinte",
    "treinta",
    "cierre",
    "close",
    "ultimo",
    "two",
    "three",
    "four",
    "five",
    "six",
    "seven",
    "eight",
    "nine",
    "ten",
    "eleven",
    "twelve",
    "thirteen",
    "fourteen",
    "fifteen",
    "sixteen",
    "seventeen",
    "eighteen",
    "nineteen",
];
/// With these, "first" is no day: "the first week of January".
const PARTS: [&str; 7] = [
    "week",
    "semana",
    "half",
    "mitad",
    "quincena",
    "quarter",
    "trimestre",
];
/// Words that name no day by themselves.
const AROUND: [&str; 43] = [
    "in",
    "on",
    "by",
    "the",
    "of",
    "since",
    "from",
    "before",
    "next",
    "this",
    "last",
    "early",
    "late",
    "mid",
    "year",
    "during",
    "around",
    "about",
    "sometime",
    "some",
    "time",
    "en",
    "el",
    "la",
    "de",
    "del",
    "para",
    "desde",
    "antes",
    "este",
    "proximo",
    "pasado",
    "que",
    "viene",
    "a",
    "an",
    "ano",
    "durante",
    "hacia",
    "un",
    "una",
    "principios",
    "mediados",
];

/// "Met them on Monday": what is no promise may be behind, and our own reader only looks forward. The
/// model's day is taken when it is that weekday, today or in the week before, and the words do not
/// say that it is ahead.
fn is_behind(said: Option<&str>, day: Option<&str>, today: Date) -> bool {
    let (Some(said), Some(day)) = (said, day.and_then(real_day)) else {
        return false;
    };
    let said = words(said);
    let ahead = ["next", "this", "coming", "proximo", "este", "viene"];
    (0..=7).contains(&(today - day).whole_days())
        && said.iter().any(|w| weekday(w) == Some(day.weekday()))
        && !said.iter().any(|w| ahead.contains(&w.as_str()))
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

/// A model's day, when there is one, no finer than its words: "in January" and "next month" are a
/// month, whatever day came with them.
fn as_said(said: &str, day: &str) -> Option<String> {
    real_day(day)?;
    let all = words(said);
    let is_month = |w: &String| MONTHS.contains(&w.as_str());
    let is_year = |w: &String| w.len() == 4 && w.bytes().all(|b| b.is_ascii_digit());
    let part = all.iter().any(|w| PARTS.contains(&w.as_str()));
    let is_day = |(n, w): (usize, &String)| {
        let digits = w.bytes().take_while(u8::is_ascii_digit).count();
        // "Enero del 27" is a year.
        let year = n > 1 && matches!(all[n - 1].as_str(), "de" | "del") && is_month(&all[n - 2]);
        let nth = matches!(w.as_str(), "first" | "second" | "third" | "primer")
            || (w.ends_with("th") && w != "month");
        ((1..=2).contains(&digits) && !year)
            || (nth && !part)
            || weekday(w).is_some()
            || DAYS.contains(&w.as_str())
            || w.starts_with("veinti")
    };
    let around = |w: &String| is_year(w) || AROUND.contains(&w.as_str());
    // "The last of January", "the last day", and not "last month".
    let last = all
        .windows(2)
        .any(|w| w[0] == "last" && matches!(w[1].as_str(), "of" | "day"));
    let long = if all.iter().any(is_month) && !last && !all.iter().enumerate().any(is_day) {
        7
    } else if !all.iter().all(around) {
        day.len()
    } else if all.iter().any(|w| is_year(w) || w == "year" || w == "ano") {
        4
    } else {
        return None;
    };
    Some(day.get(..long).unwrap_or(day).to_owned())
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
