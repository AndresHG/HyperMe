//! `[learning]`: what HyperMe may learn from by itself, with which model and for how much
//! (specs/12-knowledge-base/intake.md, R-82 and R-83). The default file does not show it while the
//! knowledge base is not for users yet.

use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use super::edit::quoted;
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

/// Whether learning from questions is on, and if not, what is missing first (R-115 to R-117).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FromChat {
    On,
    /// All it needs is there, and the user has not turned it on.
    Off,
    NoModel,
    /// The one chosen is not in the catalogue any more, or lost its price or its tools.
    ModelGone,
    NoLimit,
    /// Chats are not kept, so there is nothing to read.
    NoChats,
}

/// What the user changes in the settings of the knowledge.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SetLearning<'a> {
    /// From this moment on, in RFC 3339; `None` turns it off.
    Questions(Option<&'a str>),
    Model {
        provider: &'a str,
        model: &'a str,
    },
    /// Dollars a month; `None` when the field is emptied.
    Month(Option<f64>),
    KeepChats(bool),
}

const QUESTIONS: &str = "learning.questions";
const MODEL: &str = "learning.model";

impl Config {
    pub fn from_chat(&self) -> FromChat {
        let set = &self.learning;
        if !self.history.keep_chats {
            return FromChat::NoChats;
        }
        if self.learns_from_questions().is_some() {
            return FromChat::On;
        }
        if set.model.provider.is_none() || set.model.model.is_none() {
            return FromChat::NoModel;
        }
        // As if the rest were there: what is left to say no is the model.
        let mut all = self.clone();
        all.learning.month_usd = Some(1.0);
        all.learning.questions.since = Some("2026-01-01T00:00:00Z".to_owned());
        if all.learns_from_questions().is_none() {
            return FromChat::ModelGone;
        }
        let month = set.month_usd;
        if month.is_none_or(|usd| !usd.is_finite() || usd <= 0.0) {
            return FromChat::NoLimit;
        }
        FromChat::Off
    }

    /// The models that can write down facts (R-83), by provider: whether the user has a key for it is
    /// the caller's to know.
    pub fn models_to_learn_with(&self) -> Vec<(String, String)> {
        let priced = |usd: Option<f64>| usd.is_some_and(|usd| usd.is_finite() && usd >= 0.0);
        let mut all = Vec::new();
        for (id, provider) in &self.providers {
            let can = provider.models.iter().filter(|m| {
                m.tools
                    && priced(m.price_input_per_million_usd)
                    && priced(m.price_output_per_million_usd)
            });
            all.extend(can.map(|m| (id.clone(), m.id.clone())));
        }
        all
    }
}

/// The settings file without the yes. A yes written in a form that `clear_value` does not find, as
/// `questions = { since = "…" }`, is an error and never left standing: the caller goes on to write
/// another model beside it.
fn without_yes(text: &str) -> Result<String, ConfigError> {
    let path = Path::new("config.toml");
    let out = clear_value(text, QUESTIONS, "since")?;
    if Config::parse(&out, path)?
        .learning
        .questions
        .since
        .is_some()
    {
        return Err(ConfigError::Invalid {
            path: path.to_owned(),
            key: "learning.questions.since".to_owned(),
            message: "was written by hand, and has to be taken out by hand".to_owned(),
        });
    }
    Ok(out)
}

/// The settings file with one change to learning, and with learning from Chat turned off by whatever
/// leaves it without what the user agreed to (R-116). It is one text for one write, so the file never
/// has another model with the old yes.
pub fn set_learning(text: &str, set: SetLearning<'_>) -> Result<String, ConfigError> {
    let path = Path::new("config.toml");
    // Whatever is missing may be what this change brings back.
    let without = drop_old_yes(text)?;
    let text = without.as_deref().unwrap_or(text);
    let before = Config::parse(text, path)?;
    let refused = |key: &str, message: &str| ConfigError::Invalid {
        path: path.to_owned(),
        key: key.to_owned(),
        message: message.to_owned(),
    };
    match set {
        SetLearning::Questions(None) => without_yes(text),
        SetLearning::Questions(Some(now)) => {
            match before.from_chat() {
                FromChat::Off => {}
                // Pressed twice: it began the first time.
                FromChat::On => return Ok(text.to_owned()),
                _ => return Err(refused(QUESTIONS, "needs a model, a limit and kept chats")),
            }
            let out = set_value(text, QUESTIONS, "since", &quoted(now))?;
            if Config::parse(&out, path)?.from_chat() != FromChat::On {
                return Err(refused("learning.questions.since", "is not a moment"));
            }
            Ok(out)
        }
        SetLearning::Model { provider, model } => {
            let now = &before.learning.model;
            if (now.provider.as_deref(), now.model.as_deref()) == (Some(provider), Some(model)) {
                return Ok(text.to_owned());
            }
            let mut can = before.models_to_learn_with().into_iter();
            if !can.any(|(p, m)| p == provider && m == model) {
                return Err(refused(MODEL, "cannot be used to learn"));
            }
            let mut out = without_yes(text)?;
            // The level and the address were of the one before.
            for key in ["reasoning", "endpoint"] {
                out = clear_value(&out, MODEL, key)?;
            }
            out = set_value(&out, MODEL, "provider", &quoted(provider))?;
            set_value(&out, MODEL, "model", &quoted(model))
        }
        SetLearning::Month(None) => {
            let out = without_yes(text)?;
            clear_value(&out, "learning", "month_usd")
        }
        SetLearning::Month(Some(usd)) => {
            if !usd.is_finite() || usd <= 0.0 {
                return Err(refused("learning.month_usd", "must be more than zero"));
            }
            set_value(text, "learning", "month_usd", &usd.to_string())
        }
        SetLearning::KeepChats(keep) => {
            let out = if keep {
                text.to_owned()
            } else {
                without_yes(text)?
            };
            set_value(&out, "history", "keep_chats", &keep.to_string())
        }
    }
}

/// The settings file with learning from Chat turned on at `at`, when it still names the provider and
/// the model that the user was shown: the yes is to those (R-116).
pub fn turn_on(text: &str, at: &str, shown: (&str, &str)) -> Result<String, ConfigError> {
    let path = Path::new("config.toml");
    let now = Config::parse(text, path)?.learning.model;
    if (now.provider.as_deref(), now.model.as_deref()) != (Some(shown.0), Some(shown.1)) {
        return Err(ConfigError::Invalid {
            path: path.to_owned(),
            key: MODEL.to_owned(),
            message: "changed meanwhile".to_owned(),
        });
    }
    set_learning(text, SetLearning::Questions(Some(at)))
}

/// The settings file without a yes that nothing stands behind any more, as after an edit by hand or
/// when the model left the catalogue: it must not come on again by itself (R-116). `None` when there is
/// nothing to change.
pub fn drop_old_yes(text: &str) -> Result<Option<String>, ConfigError> {
    let config = Config::parse(text, Path::new("config.toml"))?;
    if config.learning.questions.since.is_none() || config.from_chat() == FromChat::On {
        return Ok(None);
    }
    without_yes(text).map(Some)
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
