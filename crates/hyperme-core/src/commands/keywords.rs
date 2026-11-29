//! Stage 1 of a command, keywords (specs/27-voice-commands, R-8): the command, with the name
//! already stripped, is matched against a keyword table from config, in English and Spanish.
//! When exactly one row matches, its tools go straight to stage 3 and stage 2 (the classifier)
//! is skipped. Pure, local and microseconds: no model, no allocation beyond the words.

use serde::{Deserialize, Serialize};

use super::tools::ToolRegistry;
use crate::dictionary;

/// One row of `[[commands.keywords]]`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct KeywordRow {
    /// The command this row stands for, as the classifier names it (stage 2).
    pub command: String,
    /// What the row is for, in a few words: the classifier's list (stage 2, R-8a).
    pub description: String,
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

/// The tools of `row` that the registry has, each once.
fn row_tools(registry: &ToolRegistry, row: &KeywordRow) -> Vec<String> {
    let mut tools: Vec<String> = Vec::new();
    for pattern in &row.tools {
        for tool in registry.matching(pattern) {
            if !tools.contains(&tool.name) {
                tools.push(tool.name.clone());
            }
        }
    }
    tools
}

/// `tools` with `just_dictation` last, always offered (R-8a).
pub(super) fn with_dictation(mut tools: Vec<String>) -> Vec<String> {
    if !tools.iter().any(|t| t == "just_dictation") {
        tools.push("just_dictation".to_owned());
    }
    tools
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

    /// The rows a command can go to now: those whose tools the registry has, each with its
    /// tools plus `just_dictation`. The classifier picks among them (stage 2, R-8a).
    pub fn offered(&self, registry: &ToolRegistry) -> Vec<(&KeywordRow, Vec<String>)> {
        self.rows
            .iter()
            .filter_map(|(row, _)| {
                let tools = row_tools(registry, row);
                (!tools.is_empty()).then(|| (row, with_dictation(tools)))
            })
            .collect()
    }

    /// Stage 1 for `command`, the transcript with the name stripped (R-8). A row matches when
    /// one of its keywords is in the command and the registry has at least one of its tools.
    /// The rows whose keywords are in `command`, whatever tools the registry has: what the
    /// words say, before any connector is asked (spec 27, R-5).
    pub fn rows_said(&self, command: &str) -> Vec<&str> {
        let said = words(command);
        let folded: Vec<String> = said.iter().map(|w| dictionary::key(w)).collect();
        self.rows
            .iter()
            .filter(|(_, keywords)| keywords.iter().any(|k| find(k, &said, &folded).is_some()))
            .map(|(row, _)| row.command.as_str())
            .collect()
    }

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
            let tools = row_tools(registry, row);
            if !tools.is_empty() {
                matched.push((row, at, tools));
            }
        }
        match matched.as_slice() {
            [(row, at, tools)] => Stage1::Hit {
                command: row.command.clone(),
                tools: with_dictation(tools.clone()),
                confidence: if *at == 0 {
                    Confidence::High
                } else {
                    Confidence::Low
                },
            },
            _ => Stage1::Miss {
                rows: matched
                    .iter()
                    .map(|(row, _, _)| row.command.clone())
                    .collect(),
            },
        }
    }
}
