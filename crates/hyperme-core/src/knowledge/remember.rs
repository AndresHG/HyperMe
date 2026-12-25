//! "Hyper, remember …" (spec 12, R-24 and R-25): the tool the command's own model call may choose,
//! and its answer read into a fact. Whose page it goes to is [`super::who`]'s to say.

use serde::Deserialize;
use serde_json::{Value, json};

use super::change::Detail;
use super::fact::{Fact, FactKind, one_line};
use crate::commands::tools::{object, text, when};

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
            "Whom or what it is about, as said; \"me\" for the user. Leave it out when nobody is named.",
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
            json!({"type": "array", "maxItems": SEARCH, "items": {"type": "string"}, "description": "Words to find it by in the other language, English or Spanish."}),
        ),
    ];
    fields.extend(when("date", "date_iso", json!({"format": "date"})));
    object(fields, &["sentence"])
}

/// The most search words kept.
const SEARCH: usize = 8;

/// What the user told Hyper, before it has a page and an id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Told {
    /// `None`: a card asks whose it is (R-25).
    pub about: Option<String>,
    pub fact: Fact,
    pub search: Vec<String>,
}

impl Told {
    /// Reads the tool's arguments, already checked against [`schema`]. `None` when there is nothing
    /// to remember.
    pub fn read(arguments: &Value, today: &str) -> Option<Self> {
        #[derive(Deserialize)]
        struct Answer {
            sentence: String,
            about: Option<String>,
            kind: Option<FactKind>,
            sensitive: Option<bool>,
            #[serde(default)]
            search: Vec<String>,
            date_iso: Option<String>,
        }
        let answer = Answer::deserialize(arguments).ok()?;
        let some =
            |text: String| Some(one_line(&text)).filter(|t| t.contains(char::is_alphanumeric));
        Some(Self {
            about: answer.about.and_then(some),
            fact: Fact {
                words: some(answer.sentence)?,
                kind: answer.kind,
                dates: Some(answer.date_iso.unwrap_or_else(|| today.to_owned())),
                told: true,
                private: answer.sensitive != Some(false),
                ..Fact::default()
            },
            search: answer
                .search
                .into_iter()
                .filter_map(some)
                .take(SEARCH)
                .collect(),
        })
    }

    /// What the log keeps beside the line; `heard` is what the user said.
    pub fn detail(&self, id: &str, heard: &str) -> Detail {
        Detail {
            fact: id.to_owned(),
            said: heard.to_owned(),
            search: self.search.clone(),
        }
    }
}
