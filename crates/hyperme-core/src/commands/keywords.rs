//! Stage 1 of a command, keywords (specs/27-voice-commands, R-8): the command, with the name
//! already stripped, is matched against a keyword table from config, in English and Spanish.
//! When exactly one row matches, its tools go straight to stage 3 and stage 2 (the classifier)
//! is skipped. Pure, local and microseconds: no model, no allocation beyond the words.

use serde::{Deserialize, Serialize};

use super::tools::{ToolClass, ToolRegistry};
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
    /// "cuándo" (a question) is not "cuando" (a conjunction). A phrase with "…" in it matches
    /// with up to [`GAP`] words in place of each "…" ("put … on my calendar"), and wins over
    /// another row's keywords said inside it ("add … to my calendar" over "add").
    pub words: Vec<String>,
    /// The tools offered when the row matches: names, or patterns with `*` for connector tools
    /// (`*__create_issue`).
    pub tools: Vec<String>,
    /// The row matches only when one of its keywords opens the command, so the same words later
    /// in another command ("remind me to summarise the email from the bank") leave it alone
    /// (spec 381, review of PR 521). Off by default.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub opens: bool,
}

/// The keyword table of a config file with the shipped rows in it (issue 869). The first run
/// copies the whole shipped file, keyword rows included, so an older file keeps the rows of the
/// build that wrote it: a tool or a row shipped since (the built-in ticket tool, the event
/// rows) would never be reached. So each shipped row applies: one the file has gets the
/// shipped words and tools it lacks, after its own; one it lacks is added. Rows of the file's
/// own stay as written, and so do a row's description and `opens`. A tool is stopped by
/// switching it off (`commands.off`), never by leaving it out of a row.
pub fn with_shipped(mut mine: Vec<KeywordRow>, shipped: &[KeywordRow]) -> Vec<KeywordRow> {
    fn add(to: &mut Vec<String>, from: &[String]) {
        for item in from {
            if !to.contains(item) {
                to.push(item.clone());
            }
        }
    }
    for row in shipped {
        match mine.iter_mut().find(|r| r.command.trim() == row.command) {
            Some(own) => {
                add(&mut own.words, &row.words);
                add(&mut own.tools, &row.tools);
            }
            None => mine.push(row.clone()),
        }
    }
    mine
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

/// A keyword as compared: its words (in parts split at "…"), and whether accents must match.
#[derive(Debug, Clone)]
struct Keyword {
    parts: Vec<Vec<String>>,
    exact: bool,
}

/// The most words a "…" in a keyword stands for.
pub const GAP: usize = 8;

/// Where a keyword was found: the words `start..end` of the command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Found {
    start: usize,
    end: usize,
    /// A phrase with a gap ("put … on my calendar").
    gapped: bool,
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

/// Where `part` starts in `haystack` at or after `from`, and before `until`, if anywhere.
fn find_part(haystack: &[String], part: &[String], from: usize, until: usize) -> Option<usize> {
    let n = part.len();
    if n == 0 || n > haystack.len() {
        return None;
    }
    (from..=(haystack.len() - n).min(until)).find(|&at| haystack[at..at + n] == part[..])
}

/// Whether `phrase` is said in `text`: its whole words, one after another, whatever their case,
/// accents and punctuation. A phrase with no words never is.
pub(crate) fn holds(text: &str, phrase: &str) -> bool {
    let folded = |text| -> Vec<String> { words(text).iter().map(|w| dictionary::key(w)).collect() };
    find_part(&folded(text), &folded(phrase), 0, usize::MAX).is_some()
}

/// Where `keyword` first starts in `said` (its words and their folded forms), if anywhere.
fn find(keyword: &Keyword, said: &[String], folded: &[String]) -> Option<Found> {
    let haystack = if keyword.exact { said } else { folded };
    let (first, rest) = keyword.parts.split_first()?;
    let mut from = 0;
    while let Some(start) = find_part(haystack, first, from, usize::MAX) {
        let mut end = start + first.len();
        let whole = rest
            .iter()
            .all(|part| match find_part(haystack, part, end, end + GAP) {
                Some(at) => {
                    end = at + part.len();
                    true
                }
                None => false,
            });
        if whole {
            return Some(Found {
                start,
                end,
                gapped: !rest.is_empty(),
            });
        }
        from = start + 1;
    }
    None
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
                        let said: Vec<Vec<String>> = keyword
                            .split(['…'])
                            .flat_map(|part| part.split("..."))
                            .map(words)
                            .filter(|part| !part.is_empty())
                            .collect();
                        let folded: Vec<Vec<String>> = said
                            .iter()
                            .map(|part| part.iter().map(|w| dictionary::key(w)).collect())
                            .collect();
                        let exact = said != folded;
                        Keyword {
                            parts: if exact { said } else { folded },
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

    /// The tools of a joined call (spec 1037, R-1, R-27): every tool of every row [`offered`]
    /// gives, each once and in the rows' order, then `just_dictation`.
    ///
    /// [`offered`]: Self::offered
    pub fn offered_union(&self, registry: &ToolRegistry) -> Vec<String> {
        let mut tools: Vec<String> = Vec::new();
        for (_, row_tools) in self.offered(registry) {
            for tool in row_tools {
                if !tools.contains(&tool) {
                    tools.push(tool);
                }
            }
        }
        tools.retain(|t| t != "just_dictation");
        with_dictation(tools)
    }

    /// Stage 1 for `command`, the transcript with the name stripped (R-8). A row matches when
    /// one of its keywords is in the command and the registry has at least one of its tools.
    /// The rows whose keywords are in `command`, whatever tools the registry has: what the
    /// words say, before any connector is asked (spec 27, R-5).
    pub fn rows_said(&self, command: &str) -> Vec<&str> {
        self.said(command)
            .into_iter()
            .map(|row| row.command.as_str())
            .collect()
    }

    /// Whether `command` names an action by its keywords: a row said in it lists a tool that
    /// changes something, by the classes in `registry`, a tool it lacks counting as one (an
    /// outside tool not offered now). Only the question and summary rows read. A command that
    /// a reading row opens ("how do I add a filter?", "¿qué tengo pendiente hoy?") is a
    /// question, whatever action words come later. A router that failed on action words shows
    /// that nothing was done, never Chat (issue 868, decision card #871).
    pub fn acts_said(&self, registry: &ToolRegistry, command: &str) -> bool {
        let reads = |row: &KeywordRow| {
            let mut any = false;
            let only_reads = row.tools.iter().all(|pattern| {
                registry.matching(pattern).all(|tool| {
                    any = true;
                    tool.class == ToolClass::Read
                })
            });
            any && only_reads
        };
        let said = self.said_at(command);
        if said.iter().any(|&(row, at)| at == 0 && reads(row)) {
            return false;
        }
        said.iter().any(|&(row, _)| !reads(row))
    }

    /// The rows whose keywords are in `command`, an `opens` row only when it opens it.
    fn said(&self, command: &str) -> Vec<&KeywordRow> {
        self.said_at(command)
            .into_iter()
            .map(|(row, _)| row)
            .collect()
    }

    /// [`Self::said`], each row with the first word where one of its keywords starts.
    fn said_at(&self, command: &str) -> Vec<(&KeywordRow, usize)> {
        let said = words(command);
        let folded: Vec<String> = said.iter().map(|w| dictionary::key(w)).collect();
        self.rows
            .iter()
            .filter_map(|(row, keywords)| {
                let at = keywords
                    .iter()
                    .filter_map(|k| find(k, &said, &folded))
                    .map(|f| f.start)
                    .min()?;
                (!row.opens || at == 0).then_some((row, at))
            })
            .collect()
    }

    pub fn stage1(&self, registry: &ToolRegistry, command: &str) -> Stage1 {
        let said = words(command);
        let folded: Vec<String> = said.iter().map(|w| dictionary::key(w)).collect();
        let mut matched = Vec::new();
        for (row, keywords) in &self.rows {
            let found: Vec<Found> = keywords
                .iter()
                .filter_map(|k| find(k, &said, &folded))
                .collect();
            let Some(at) = found.iter().map(|f| f.start).min() else {
                continue;
            };
            if row.opens && at != 0 {
                continue;
            }
            let tools = row_tools(registry, row);
            if !tools.is_empty() {
                matched.push((row, at, tools, found));
            }
        }
        // A gapped phrase that holds every keyword of the other rows it met wins alone: "add
        // lunch to my calendar" is an event, not a task. One row at most can hold them all.
        if matched.len() > 1 {
            let covering = |i: usize| -> Option<usize> {
                matched[i].3.iter().filter(|f| f.gapped).find_map(|span| {
                    let holds = matched.iter().enumerate().all(|(j, other)| {
                        j == i
                            || other
                                .3
                                .iter()
                                .all(|f| f.start >= span.start && f.end <= span.end)
                    });
                    holds.then_some(span.start)
                })
            };
            let winners: Vec<(usize, usize)> = (0..matched.len())
                .filter_map(|i| covering(i).map(|at| (i, at)))
                .collect();
            if let [(i, at)] = winners[..] {
                let (row, _, tools, _) = matched.swap_remove(i);
                matched = vec![(row, at, tools, Vec::new())];
            }
        }
        match matched.as_slice() {
            [(row, at, tools, _)] => Stage1::Hit {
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
                    .map(|(row, _, _, _)| row.command.clone())
                    .collect(),
            },
        }
    }
}
