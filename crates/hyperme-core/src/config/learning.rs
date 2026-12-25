//! `[learning]`: what HyperMe may learn from by itself, with which model and for how much
//! (specs/12-knowledge-base/intake.md, R-82 and R-83). The default file does not show it while the
//! knowledge base is not for users yet.

use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use super::*;

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Learning {
    /// The most a month may cost, over all it learns from.
    pub month_usd: Option<f64>,
    pub reads_a_day: Option<u32>,
    /// Never the default model: the user names it.
    pub model: TaskModel,
    pub questions: Questions,
}

/// The user's questions in Chat.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Questions {
    /// Only a conversation that began after this moment is read, in RFC 3339. Without it, none is.
    pub since: Option<String>,
}

/// What learning from questions needs, all of it there.
#[derive(Debug, Clone, PartialEq)]
pub struct FromQuestions {
    pub since_ms: i64,
    pub task: ResolvedTask,
    pub reasoning: ReasoningWire,
    /// Dollars for a million tokens sent, and for a million that come back.
    pub price: (f64, f64),
    pub month_usd: f64,
    pub reads_a_day: u32,
}

impl Config {
    /// `None` when it is off, or when something it needs is missing or cannot be used.
    pub fn learns_from_questions(&self) -> Option<FromQuestions> {
        let set = &self.learning;
        let since = OffsetDateTime::parse(set.questions.since.as_deref()?, &Rfc3339).ok()?;
        let month_usd = set.month_usd.filter(|usd| usd.is_finite() && *usd > 0.0)?;
        let (provider, model) = (set.model.provider.as_ref()?, set.model.model.as_ref()?);
        let listed = self.listed_model(provider, model).filter(|m| m.tools)?;
        let reasoning = set.model.reasoning.as_deref();
        if !reasoning.is_none_or(|level| listed.takes(level)) {
            return None;
        }
        let price = |usd: Option<f64>| usd.filter(|usd| usd.is_finite() && *usd >= 0.0);
        let protocol = self.provider(provider)?.protocol;
        Some(FromQuestions {
            since_ms: i64::try_from(since.unix_timestamp_nanos().div_euclid(1_000_000)).ok()?,
            task: ResolvedTask {
                provider: provider.clone(),
                model: model.clone(),
                endpoint: self.endpoint_of(provider, set.model.endpoint.as_deref()),
                reasoning: set.model.reasoning.clone(),
                section: "learning.model".to_owned(),
            },
            reasoning: reasoning_wire(protocol, Some(listed), reasoning),
            price: (
                price(listed.price_input_per_million_usd)?,
                price(listed.price_output_per_million_usd)?,
            ),
            month_usd,
            reads_a_day: set.reads_a_day.unwrap_or(50),
        })
    }
}

/// Its keys, for the check of misspelt ones.
pub(super) fn add_known(known: &mut known::Known) {
    for (table, keys) in [
        ("", &["learning"][..]),
        (
            "learning",
            &["month_usd", "reads_a_day", "model", "questions"],
        ),
        (
            "learning.model",
            &["provider", "model", "endpoint", "reasoning"],
        ),
        ("learning.questions", &["since"]),
    ] {
        let known = known.entry(table.to_owned()).or_default();
        known.extend(keys.iter().map(|&key| key.to_owned()));
    }
}
