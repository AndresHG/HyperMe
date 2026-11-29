//! Stage 1 of a command, keywords (specs/27-voice-commands, R-8): the command, with the name
//! already stripped, is matched against a keyword table from config, in English and Spanish.
//! When exactly one row matches, its tools go straight to stage 3 and stage 2 (the classifier)
//! is skipped. Pure, local and microseconds: no model, no allocation beyond the words.

use serde::{Deserialize, Serialize};

use super::tools::ToolRegistry;
use crate::dictionary;

/// One row of `[[commands.keywords]]`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct KeywordRow {
    /// The command this row stands for, as the classifier names it (stage 2).
    pub command: String,
    /// Words or short phrases. Case and punctuation never matter. A keyword written without
    /// accents matches with or without them; one written with accents needs them, so
    /// "cuándo" (a question) is not "cuando" (a conjunction).
    pub words: Vec<String>,
    /// The tools offered when the row matches: names, or patterns with `*` for connector tools
    /// (`*__create_issue`).
    pub tools: Vec<String>,
}

/// How sure stage 1 is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Confidence {
    /// The keyword opens the command ("remind me …").
    High,
    /// The keyword comes later ("tomorrow, remind me …").
    Low,
}

/// What stage 1 decided.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stage1 {
    /// One row matched: its tools that the registry has, then `just_dictation`.
    Hit {
        command: String,
        tools: Vec<String>,
        confidence: Confidence,
    },
    /// Go to stage 2. `rows` names the rows that matched: none, or more than one.
    Miss { rows: Vec<String> },
}

/// A keyword as compared: its words, and whether accents must match.
#[derive(Debug, Clone)]
struct Keyword {
    words: Vec<String>,
    exact: bool,
}

/// The keyword table, prepared once from config.
#[derive(Debug, Clone)]
pub struct KeywordTable {
    rows: Vec<(KeywordRow, Vec<Keyword>)>,
}

/// The words of `text`: lower case, split at anything that is not a letter or a digit.
fn words(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect()
}

/// Where `keyword` first starts in `said` (its words and their folded forms), if anywhere.
fn find(keyword: &Keyword, said: &[String], folded: &[String]) -> Option<usize> {
    let haystack = if keyword.exact { said } else { folded };
    let n = keyword.words.len();
    if n == 0 || n > haystack.len() {
        return None;
    }
    (0..=haystack.len() - n).find(|&at| haystack[at..at + n] == keyword.words[..])
}

impl KeywordTable {
    pub fn new(rows: &[KeywordRow]) -> KeywordTable {
        let rows = rows
            .iter()
            .map(|row| {
                let keywords = row
                    .words
                    .iter()
                    .map(|keyword| {
                        let said = words(keyword);
                        let folded: Vec<String> = said.iter().map(|w| dictionary::key(w)).collect();
                        let exact = said != folded;
                        Keyword {
                            words: if exact { said } else { folded },
                            exact,
                        }
                    })
                    .collect();
                (row.clone(), keywords)
            })
            .collect();
        KeywordTable { rows }
    }

    /// Stage 1 for `command`, the transcript with the name stripped (R-8). A row matches when
    /// one of its keywords is in the command and the registry has at least one of its tools.
    pub fn stage1(&self, registry: &ToolRegistry, command: &str) -> Stage1 {
        let said = words(command);
        let folded: Vec<String> = said.iter().map(|w| dictionary::key(w)).collect();
        let mut matched = Vec::new();
        for (row, keywords) in &self.rows {
            let Some(at) = keywords
                .iter()
                .filter_map(|k| find(k, &said, &folded))
                .min()
            else {
                continue;
            };
            let mut tools: Vec<String> = Vec::new();
            for pattern in &row.tools {
                for tool in registry.matching(pattern) {
                    if !tools.contains(&tool.name) {
                        tools.push(tool.name.clone());
                    }
                }
            }
            if !tools.is_empty() {
                matched.push((row, at, tools));
            }
        }
        match matched.as_slice() {
            [(row, at, tools)] => {
                let mut tools = tools.clone();
                if !tools.iter().any(|t| t == "just_dictation") {
                    tools.push("just_dictation".to_owned());
                }
                Stage1::Hit {
                    command: row.command.clone(),
                    tools,
                    confidence: if *at == 0 {
                        Confidence::High
                    } else {
                        Confidence::Low
                    },
                }
            }
            _ => Stage1::Miss {
                rows: matched
                    .iter()
                    .map(|(row, _, _)| row.command.clone())
                    .collect(),
            },
        }
    }
}
