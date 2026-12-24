//! "Hyper, remember …" (spec 12, R-24 and R-25): the tool the command's own model call may choose,
//! and its answer read into a fact. Whose page it goes to is [`super::who`]'s to say.

use serde::Deserialize;
use serde_json::{Value, json};

use time::PrimitiveDateTime;

use super::change::{Detail, Open};
use super::copies::shown;
use super::fact::{Fact, FactKind, is_date, one_line};
use super::who::words;
use crate::commands::dates::{Reading, check_one, said_in};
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
            "The fact as one short sentence, without the name when it starts with it: \"prefers a call to email\".",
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
        let since = since.and(answer.date_iso).filter(|day| is_date(day));
        let (words, day) = (answer.due.as_deref(), answer.due_iso.as_deref());
        let due = check_one(words, day, heard, now, rules, Reading::Task);
        let due = due.map(|d| d.value().chars().take(10).collect::<String>());
        Some(Self {
            about: answer.about.and_then(some),
            names: list(answer.names),
            fact: Fact {
                words: only_words(&some(answer.sentence)?)?,
                kind: answer.kind,
                due: due.filter(|day| is_date(day) && day.len() > 4),
                dates: Some(since.unwrap_or_else(|| now.date().to_string())),
                told: true,
                private: answer.sensitive != Some(false),
                ..Fact::default()
            },
            search: list(answer.search),
        })
    }

    /// For a page that is not whom it was about: the user chose another, or a card asked who owes
    /// it. The sentence was told without the name, which goes back in front.
    pub fn on_another_page(mut self) -> Self {
        let Some(about) = self.about.clone() else {
            return self;
        };
        let (name, said) = (words(&about), words(&self.fact.words));
        if !said.windows(name.len().max(1)).any(|w| w == name) {
            self.fact.words = format!("{about}: {}", self.fact.words);
        }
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

/// A model's sentence without what a line would read as something else: links nobody checked, a box,
/// and the marks at its end. Dates in brackets are words of the sentence.
fn only_words(sentence: &str) -> Option<String> {
    let plain = shown(sentence);
    let mut rest = plain.trim();
    while let Some(less) = ["- ", "[ ] ", "[x] ", "[X] "]
        .iter()
        .find_map(|mark| rest.strip_prefix(mark))
    {
        rest = less.trim_start();
    }
    let fact = Fact::read(&format!("- {rest}"))?;
    let dates = fact.dates.map(|dates| format!(" ({dates})"));
    Some(fact.words + &dates.unwrap_or_default())
}
