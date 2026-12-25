//! Onboarding's cost estimate (docs/UX.md, "Models and keys in onboarding"; U-11): what the
//! recommended setup costs a month for a given amount of talking a day. Every price and estimate
//! comes from the config file, next to the model names (R-26); none is written here.

use crate::config::{Cleanup, Config, ModelEntry, Role};

/// A month for the estimate.
const DAYS_PER_MONTH: f64 = 30.0;

/// One of the three choices the wizard offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Choice {
    pub label: &'static str,
    pub minutes_per_day: u32,
    /// The same amount said another way, under the label.
    pub detail: &'static str,
}

/// U-11: three choices by talking time a day.
pub const CHOICES: [Choice; 3] = [
    Choice {
        label: "A little",
        minutes_per_day: 10,
        detail: "10 min a day, about 1 h a week",
    },
    Choice {
        label: "A fair amount",
        minutes_per_day: 30,
        detail: "30 min a day, about 3.5 h a week",
    },
    Choice {
        label: "A lot",
        minutes_per_day: 60,
        detail: "1 h a day, about 7 h a week",
    },
];

/// A month's cost in USD, by provider.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cost {
    pub speech_usd: f64,
    pub cleanup_usd: f64,
}

impl Cost {
    pub fn total_usd(&self) -> f64 {
        self.speech_usd + self.cleanup_usd
    }
}

/// The monthly cost of `minutes_per_day` of talking (time actually speaking), a month being 30
/// days.
pub fn monthly_cost(config: &Config, minutes_per_day: u32) -> Cost {
    Cost {
        speech_usd: speech_usd(&config.speech_model(), minutes_per_day),
        cleanup_usd: cleanup_usd(&config.cleanup_model(), &config.cleanup, minutes_per_day),
    }
}

/// Hours of talking in a month of `minutes_per_day`.
fn hours_a_month(minutes_per_day: u32) -> f64 {
    f64::from(minutes_per_day) * DAYS_PER_MONTH / 60.0
}

/// A month of one speech model, from its catalogue price; 0 when the catalogue has none.
pub fn speech_usd(model: &ModelEntry, minutes_per_day: u32) -> f64 {
    hours_a_month(minutes_per_day) * model.price_per_hour_usd.unwrap_or_default()
}

/// A month of one cleanup model, from its catalogue prices and the cleanup section's estimate
/// of what an hour of talking sends; 0 when the catalogue has no prices.
pub fn cleanup_usd(model: &ModelEntry, estimate: &Cleanup, minutes_per_day: u32) -> f64 {
    let dictations = hours_a_month(minutes_per_day) * estimate.estimate_dictations_per_hour();
    let per_token = |price_per_million: Option<f64>| price_per_million.unwrap_or_default() / 1e6;
    dictations
        * (estimate.estimate_input_tokens() * per_token(model.price_input_per_million_usd)
            + estimate.estimate_output_tokens() * per_token(model.price_output_per_million_usd))
}

/// The tokens of one or more requests, as `llm::Event::Usage` counts them: `input` is the whole
/// prompt, and `cached` and `cache_written` are parts of it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Tokens {
    pub input: u64,
    pub cached: u64,
    pub cache_written: u64,
    pub output: u64,
}

/// What a model's tokens cost, in USD per million, from its catalogue entry.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TokenPrices {
    input: f64,
    cached: f64,
    cache_write: f64,
    output: f64,
}

impl TokenPrices {
    /// The prices of `model`, or `None` when the catalogue lacks its input or its output price.
    /// A missing cache price never counts too little: a cached token costs as a new one, and a
    /// written one twice that (the dearest write of Anthropic's, the one-hour cache).
    pub fn of(model: &ModelEntry) -> Option<Self> {
        let input = model.price_input_per_million_usd?;
        Some(TokenPrices {
            input,
            cached: model.price_cached_per_million_usd.unwrap_or(input),
            cache_write: model
                .price_cache_write_per_million_usd
                .unwrap_or(2.0 * input),
            output: model.price_output_per_million_usd?,
        })
    }

    /// What `tokens` cost, in USD.
    pub fn usd(&self, tokens: &Tokens) -> f64 {
        let new = tokens
            .input
            .saturating_sub(tokens.cached + tokens.cache_written);
        (new as f64 * self.input
            + tokens.cached as f64 * self.cached
            + tokens.cache_written as f64 * self.cache_write
            + tokens.output as f64 * self.output)
            / 1e6
    }
}

/// "About $6 a month", or cents under a dollar.
pub fn shown_as(usd: f64) -> String {
    if usd >= 1.0 {
        format!("About ${} a month", usd.round())
    } else {
        format!("About ${usd:.2} a month")
    }
}

/// The provider's name as people write it: "speechmatics" becomes "Speechmatics".
pub fn display_name(provider: &str) -> String {
    let mut chars = provider.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

/// "Speechmatics gives new accounts USD 100 of free credit, about 250 hours of talking.", or
/// nothing when the config names no credit.
pub fn free_credit_line(config: &Config) -> Option<String> {
    let credit = config.speech.free_credit_usd();
    let price = config.speech_model().price_per_hour_usd.unwrap_or_default();
    if credit <= 0.0 || price <= 0.0 {
        return None;
    }
    Some(format!(
        "{} gives new accounts USD {} of free credit, about {} hours of talking.",
        config
            .provider(&config.speech.provider)
            .map_or_else(|| display_name(&config.speech.provider), |p| p.name.clone()),
        credit.round(),
        (credit / price).round()
    ))
}

/// For onboarding: the providers for a role other than the one in use whose catalogue entry has a
/// key note, as "Anthropic: <note> Choose it later in Settings, Providers." The words come from
/// the catalogue.
pub fn other_key_notes(config: &Config, role: Role) -> Vec<String> {
    let in_use = match role {
        Role::Speech => config.speech.provider.clone(),
        Role::Cleanup => config.cleanup.provider.clone(),
        Role::Commands => config.task(crate::config::Task::Commands).provider,
    };
    config
        .providers_for(role)
        .filter(|(id, _)| *id != in_use)
        .filter_map(|(_, entry)| {
            entry.key_note.as_ref().map(|note| {
                format!(
                    "{}: {note} Choose it later in Settings, Providers.",
                    entry.name
                )
            })
        })
        .collect()
}
