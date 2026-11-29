//! The day rows of the keyword table (specs/27-voice-commands, R-8b; specs/271-chat, R-6 and
//! R-15). A **day question** ("what's on today?") is answered on the Mac with the morning card's
//! content, no model call. A **day word** ("tomorrow", "reunión") only lets the answers model ask
//! for the day's titles and times. Pure and local: words in, a yes or no out.

use serde::{Deserialize, Serialize};

use crate::dictionary;

/// `[commands.day]` in config.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DayConfig {
    /// Whole questions, matched against the whole question ignoring case, accents and
    /// punctuation.
    pub questions: Vec<String>,
    /// Words or short phrases, matched as whole words anywhere in a question.
    pub words: Vec<String>,
}

impl DayConfig {
    /// Refuses an empty list, a blank row, or a row twice once case, accents and punctuation
    /// are set aside.
    pub fn check(&self) -> Result<(), String> {
        for (name, list) in [("questions", &self.questions), ("words", &self.words)] {
            if list.is_empty() {
                return Err(format!("{name} is empty"));
            }
            let mut seen = std::collections::HashSet::new();
            for row in list {
                let folded = folded_words(row);
                if folded.is_empty() {
                    return Err(format!("{name} has a blank row"));
                }
                if !seen.insert(folded) {
                    return Err(format!("{name} has {row:?} twice"));
                }
            }
        }
        Ok(())
    }
}

/// The day rows, prepared once from config.
#[derive(Debug, Clone)]
pub struct DayRows {
    questions: Vec<Vec<String>>,
    words: Vec<Vec<String>>,
}

/// The words of `text`, lower case and without accents, split at anything that is not a letter
/// or a digit.
fn folded_words(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(|w| dictionary::key(&w.to_lowercase()))
        .collect()
}

impl DayRows {
    pub fn new(config: &DayConfig) -> DayRows {
        let prepare = |list: &[String]| {
            list.iter()
                .map(|s| folded_words(s))
                .filter(|w| !w.is_empty())
                .collect()
        };
        DayRows {
            questions: prepare(&config.questions),
            words: prepare(&config.words),
        }
    }

    /// The question is one of the day questions (R-6): answered from the morning card.
    pub fn is_day_question(&self, question: &str) -> bool {
        let said = folded_words(question);
        self.questions.contains(&said)
    }

    /// The question holds a day word (R-15): the answers model may ask for the day.
    pub fn has_day_word(&self, question: &str) -> bool {
        let said = folded_words(question);
        self.words.iter().any(|word| {
            let n = word.len();
            n <= said.len() && (0..=said.len() - n).any(|at| said[at..at + n] == word[..])
        })
    }
}
