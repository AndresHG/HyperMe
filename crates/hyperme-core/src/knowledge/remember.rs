//! "Hyper, remember …" (spec 12, R-24 and R-25): the tool the command's own model call may choose,
//! and its answer read into a fact. Whose page it goes to is [`super::who`]'s to say.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use time::{Date, Duration, Month, PrimitiveDateTime};

use super::change::Detail;
use super::copies::shown;
use super::fact::{Fact, FactKind, is_date, one_line};
use super::link::{Linked, Name, is_user};
use super::to_do::own_words;
use super::who::words;
use crate::commands::dates::{FILLER, said_in, weekday};
use crate::commands::keywords::KeywordRow;
use crate::commands::tools::{object, text, when};

pub const NAME: &str = "remember";
pub const DESCRIPTION: &str = "Keep a fact the user asks to remember about a person, a company, a project or themselves: how somebody is, what was agreed, what somebody else will do, what is past. Not for something to do, nor for what the user or \"we\" have to do, owe or will do, even in only a part of the sentence: that is add_tasks.";

/// The keywords that lead to it. "Remember to call Alex" is a task: [`super::to_do`] says which of the
/// two it is, and the model where code cannot.
/// The app adds the row only while the knowledge base is on: with it off no word reads otherwise.
pub fn keywords() -> KeywordRow {
    KeywordRow {
        command: NAME.to_owned(),
        description: "remember a fact about a person, a company, a project or the user".to_owned(),
        words: super::to_do::openers(),
        tools: vec![NAME.to_owned(), "add_tasks".to_owned()],
        opens: true,
    }
}

/// The days around today with their weekdays, for the request that offers the tool: without them a
/// model puts "on Monday" a week off at times (docs/results/2026-12-24-knowledge-days.md).
pub fn days(today: Date) -> String {
    let days = (-7..=14).filter_map(|n| today.checked_add(Duration::days(n)));
    let days: Vec<_> = days.map(|day| format!("{} {day}", day.weekday())).collect();
    format!("The days around today: {}.", days.join(", "))
}

/// Only the sentence must be there: without a name a card asks, and without `sensitive` the fact is
/// private (R-25, R-26).
pub fn schema() -> Value {
    object(fields(), &["sentence"])
}

/// What a model says of one fact, told or read in a source ([`super::intake`]).
pub(super) fn fields() -> Vec<(String, Value)> {
    let mut fields = vec![
        text(
            "sentence",
            "The fact as one short sentence, without the name when it starts with it, and in lower case unless it starts with another name: \"prefers a call to email\".",
        ),
        (
            "about".to_owned(),
            name(
                "Whom or what it is about; \"me\" for the user. A commitment is about whoever owes it: \"we\" is the user. Leave it out when nobody is named.",
            ),
        ),
        (
            "names".to_owned(),
            json!({"type": "array", "maxItems": MOST, "items": name("One of the other people, companies and projects named in the sentence. No pronouns.")}),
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
        json!({"pattern": r"^\d{4}(-\d{2}){0,2}$", "description": "Since when it is true, only if said: \"since March\". One sure day only: leave it out for a range, a weekend, a time before or after a day, or a maybe. ISO 8601, a month or a year alone when no day was said."}),
    ));
    fields.extend(when(
        "due",
        "due_iso",
        json!({"pattern": r"^\d{4}-\d{2}(-\d{2})?$", "description": "The day it speaks of, a deadline or the day of an event, only if said. Not when something starts or ends. One sure day only: leave it out for a range, a weekend, a time before or after a day, or a maybe. ISO 8601, a month alone when no day was said. The sentence keeps the day as said."}),
    ));
    for (name, field) in &mut fields {
        if matches!(name.as_str(), "date" | "due") {
            field["description"] = json!(WHOLE);
        }
    }
    fields
}

/// What the words of a day are: with all of them the model does not take a day for another, and
/// code can check them.
const WHOLE: &str = "All the words the day rests on, copied whole and in order from what was said, with every word that says which day it is, or that it is not: \"el 15 de enero de 2028\", \"a week on Friday\", \"not before Monday\", \"los viernes\".";

/// One name, as [`Name`] has it.
fn name(what: &str) -> Value {
    let fields = vec![
        text(
            "said",
            "The name, copied as it stands in the sentence, or as it was said.",
        ),
        text(
            "whole",
            "The longest name given to this same one, copied from what was said; the same as said when there is no longer one.",
        ),
        text(
            "other",
            "Words copied in one piece from what was said that say this is another one than one might think: another, new, a relation, a trade or place that tells them apart from someone of the same name. Empty when nothing of the kind is said.",
        ),
    ];
    let mut name = object(fields, &["said"]);
    name["description"] = json!(what);
    name
}

/// The most names and the most search words kept.
const MOST: usize = 8;

/// What the user told Hyper, before it has a page and an id.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Told {
    /// `None`: a card asks whose it is (R-25).
    pub about: Option<Name>,
    /// Who and what else is named in the words, for [`super::link`]. The model's word for it: only
    /// what is in the words counts.
    pub names: Vec<Name>,
    pub fact: Fact,
    pub search: Vec<String>,
}

impl Told {
    /// Reads the tool's arguments, already checked against [`schema`]. `heard` is what the user said
    /// at `now`, their local time: a day whose words are not in it is dropped. `None` when there is
    /// nothing to remember.
    pub fn read(arguments: &Value, heard: &str, now: PrimitiveDateTime) -> Option<Self> {
        #[derive(Deserialize)]
        struct Answer {
            sentence: String,
            about: Option<Name>,
            kind: Option<FactKind>,
            sensitive: Option<bool>,
            #[serde(default)]
            search: Vec<String>,
            #[serde(default)]
            names: Vec<Name>,
            date: Option<String>,
            date_iso: Option<String>,
            due: Option<String>,
            due_iso: Option<String>,
        }
        let answer = Answer::deserialize(arguments).ok()?;
        let some =
            |text: String| Some(one_line(&text)).filter(|t| t.contains(char::is_alphanumeric));
        let list = |all: Vec<String>| all.into_iter().filter_map(some).take(MOST).collect();
        let clean = |name: Name| {
            let line = |text: String| one_line(&plain(&text));
            Some(Name {
                said: some(plain(&name.said))?,
                whole: name.whole.map(line),
                other: name.other.map(line),
                address: None,
            })
        };
        let mut sentence = only_words(&some(answer.sentence)?)?;
        let mut sure = |said: Option<String>, model: Option<String>| {
            let said = said.filter(|said| said_in(said, heard))?;
            let filler = |w: &String| FILLER.contains(&w.as_str());
            let named = !words(&said).iter().all(filler);
            let day = model
                .filter(|_| named)
                .and_then(|model| day_said(&said, &model));
            if named && !said_in(&said, &sentence) {
                sentence.truncate(
                    sentence
                        .trim_end_matches(['.', ',', ';', ':', '!', '?', '…', ' '])
                        .len(),
                );
                sentence += &format!(", {}", plain(&one_line(&said)));
            }
            day
        };
        let since = sure(answer.date, answer.date_iso);
        let due = sure(answer.due, answer.due_iso);
        Some(Self {
            about: answer.about.and_then(clean),
            names: answer
                .names
                .into_iter()
                .filter_map(clean)
                .take(MOST)
                .collect(),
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

    /// What the user said, as a fact no model has read (R-136): their own words, told today. Nobody
    /// judged whether it is sensitive, so it is private (R-26). The names are its words in capitals.
    pub fn in_own_words(heard: &str, today: &str) -> Option<Self> {
        let own = only_words(&one_line(own_words(heard)?))?;
        let capital = |w: &&str| w.starts_with(char::is_uppercase);
        let mut names: Vec<Name> = Vec::new();
        let all: Vec<&str> = own
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .collect();
        for run in all.chunk_by(|a, b| capital(a) && capital(b)) {
            let said = run.join(" ");
            let one = words(&said).concat();
            let day = weekday(&one).is_some() || MONTHS.iter().any(|m| m.contains(&one.as_str()));
            if capital(&run[0]) && !day && !is_user(&said) && names.len() < MOST {
                names.push(Name {
                    whole: Some(said.clone()),
                    other: Some(String::new()),
                    said,
                    address: None,
                });
            }
        }
        Some(Self {
            about: None,
            names,
            fact: Fact {
                words: own,
                dates: Some(today.to_owned()),
                told: true,
                private: true,
                ..Fact::default()
            },
            search: Vec::new(),
        })
    }

    /// For a page that is not whom it was about: the user chose another, or a card asked who owes
    /// it. The sentence was told without the name, which goes back in front, also when it is in it
    /// already: "Ana" may be there as part of somebody else's.
    pub fn on_another_page(mut self) -> Self {
        let Some(about) = self.about.clone().filter(|name| !is_user(&name.said)) else {
            return self;
        };
        self.fact.words = format!("{}: {}", about.said, self.fact.words);
        self.names.insert(0, about);
        self
    }

    /// What the log keeps beside the line; `heard` is what the user said, and `linked` what
    /// [`super::link`] gave back.
    pub fn detail(&self, id: &str, heard: &str, linked: Linked) -> Detail {
        Detail {
            fact: id.to_owned(),
            said: heard.to_owned(),
            search: self.search.clone(),
            open: linked.open,
            links: linked.links,
            ..Detail::default()
        }
    }
}

pub(crate) const MONTHS: [[&str; 5]; 12] = [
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
/// The model's day for `said`, words the user said, unless they plainly say another: a weekday, a
/// month, its number or a year that is not that day's. The model reads a day better than rules do
/// (docs/results/2026-12-24-knowledge-days.md), so there are no more of them here. "Next Friday" is
/// two days for two people, and gives none.
fn day_said(said: &str, model: &str) -> Option<String> {
    let day = real_day(model)?;
    let all = words(said);
    let month = |w: &str| MONTHS.iter().position(|names| names.contains(&w));
    let next = |w: &str| matches!(w, "next" | "proximo");
    let two_readings = all.windows(2).any(|w| {
        (next(&w[0]) && weekday(&w[1]).is_some()) || (weekday(&w[0]).is_some() && w[1] == "proximo")
    }) || all
        .windows(3)
        .any(|w| weekday(&w[0]).is_some() && w[1] == "que" && w[2] == "viene");

    let year = |w: &str| w.parse().ok().filter(|year| (1900..2200).contains(year));
    let years: Vec<i32> = all.iter().filter_map(|w| year(w)).collect();
    let months: Vec<_> = all.iter().filter_map(|w| month(w)).collect();
    let weekdays: Vec<_> = all.iter().filter_map(|w| weekday(w)).collect();
    // "15 January", "January the 15th", "el primer día de enero": the number of a month, beside it.
    let number = |n: usize| {
        let mut after = all[n + 1..].iter().map(String::as_str);
        let after = after.find(|w| !matches!(*w, "de" | "of" | "dia" | "day"));
        let mut before = all[..n].iter().rev().map(String::as_str);
        let before = before.find(|w| *w != "the");
        let its = [before, after]
            .into_iter()
            .flatten()
            .any(|w| month(w).is_some());
        let digits = match all[n].as_str() {
            // Not the end of "treinta y uno" or "twenty-first".
            "first" | "primero" | "primer" | "uno"
                if n == 0 || !matches!(all[n - 1].as_str(), "y" | "twenty" | "thirty") =>
            {
                "1"
            }
            word => word.trim_end_matches(char::is_alphabetic),
        };
        let number = digits.parse::<u8>().ok();
        number.filter(|number| its && *number < 32)
    };
    let numbers: Vec<_> = (0..all.len()).filter_map(number).collect();
    let other = |all_agree: bool, none: bool| !none && !all_agree;
    let whole = model.len() == 10;
    if two_readings
        || other(years.iter().all(|y| *y == day.year()), years.is_empty())
        || (model.len() > 4
            && other(
                months
                    .iter()
                    .all(|m| *m == u8::from(day.month()) as usize - 1),
                months.is_empty(),
            ))
        || (whole
            && other(
                weekdays.iter().all(|w| *w == day.weekday()),
                weekdays.is_empty(),
            ))
        || (whole && other(numbers.iter().all(|n| *n == day.day()), numbers.is_empty()))
    {
        return None;
    }
    // Only a month or a year was said, whatever day the model made of it.
    let small = |w: &str| {
        FILLER.contains(&w) || matches!(w, "in" | "en" | "of" | "since" | "from" | "desde")
    };
    let only = |w: &String| small(w) || month(w).is_some() || year(w).is_some();
    // The first of it is what a model gives for "by March".
    let first = day.day() == 1 && (!months.is_empty() || day.month() == Month::January);
    // "1/1/2027".
    let digits = all.iter().all(|w| w.parse::<u16>().is_ok()) && all.len() == 3;
    let no_day = weekdays.is_empty() && numbers.is_empty() && !digits;
    let named = !months.is_empty() || !years.is_empty();
    let len = match (
        all.iter().all(only) || (named && no_day && first),
        months.is_empty(),
    ) {
        (true, true) => 4,
        (true, false) => 7,
        _ => 10,
    };
    Some(model[..model.len().min(len)].to_owned())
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
