//! Similar open issues on a ticket's card (spec 382, L-4, R-27 to R-33): the search the card
//! runs beside itself, built from the preset's `[actions.similar]`, and the issues read from
//! its answer. Data only, no integration code: the tool, its arguments and the answer's paths
//! come from the preset. The app runs the search; nothing here sends anything.
//!
//! The search runs only with the 0.3 switch on (R-27, AC-19), only when the account's effective
//! setting for the search tool is read (R-32), and only when the cleaned title keeps a word
//! (R-33). The title is the only thing about the ticket it sends (R-25, R-30).

use std::collections::BTreeMap;

use serde_json::Value;

use crate::commands::ticket::TicketPlan;
use crate::registry::{Registry, Similar, ToolAccess};

/// At most this many issues are listed on the card (R-28).
pub const MAX_SHOWN: usize = 3;

/// How long the card waits for the list after it opens (R-29).
pub const CUT_OFF: std::time::Duration = std::time::Duration::from_millis(1500);

/// The line a card shows when the search was slow, failed or could not sign in (R-29).
pub const COULD_NOT_CHECK: &str = "Could not check for similar issues";

/// The search for one card: the call to make on the plan's account and server, and how to read
/// its answer.
#[derive(Debug, Clone, PartialEq)]
pub struct SimilarSearch {
    pub account: String,
    pub connector: String,
    pub server: String,
    pub tool: String,
    pub arguments: Value,
    similar: Similar,
}

/// The account a ticket's similar search will likely go to, known before the ticket is planned
/// (#476).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchTarget {
    pub account: String,
    pub connector: String,
    pub server: String,
}

/// The account a ticket said in `words` most likely searches (#476), for its session to open
/// while the ticket is planned: the one [`plan_with`](crate::commands::ticket::plan_with) would
/// most likely pick (the tracker or team named, else the default or `last_used`), never every
/// tracker. `None` with the 0.3 switch off, or when that account's preset reads no similar
/// search.
pub fn likely_target(
    registry: &Registry,
    connectors: &crate::config::Connectors,
    words: &str,
    last_used: Option<&str>,
    v0_3: bool,
) -> Option<SearchTarget> {
    if !v0_3 {
        return None;
    }
    let (account, connector, action, server) =
        crate::commands::ticket::likely_tracker(registry, connectors, words, last_used)?;
    let similar = action.similar.as_ref()?;
    (connector.access(&similar.tool) == ToolAccess::Read).then(|| SearchTarget {
        account,
        connector: connector.id.clone(),
        server,
    })
}

/// One similar open issue: its key (`MOB-31`, `#42`), title and link.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SimilarIssue {
    pub identifier: String,
    pub title: String,
    pub url: Option<String>,
}

/// The longest query the title's words make: GitHub's search allows 256 characters, and the
/// preset adds the repository and `is:issue is:open`.
const MAX_WORDS_LEN: usize = 200;

/// The longest title shown for a similar issue.
const MAX_TITLE: usize = 120;

/// GitHub's search operators, removed from a title (R-30).
const OPERATORS: [&str; 3] = ["OR", "AND", "NOT"];

/// The title's words for a search query that must not widen (R-30): each word reduced to
/// letters, digits and inner hyphens; a qualifier (`repo:x`), an operator (`OR`, `AND`, `NOT`),
/// and a leading `-` or `+` removed; quotes and brackets dropped. Empty when no word is left.
pub fn title_words(title: &str) -> String {
    title
        .split_whitespace()
        .filter(|word| !word.contains(':'))
        .map(|word| {
            word.chars()
                .filter(|c| c.is_alphanumeric() || *c == '-')
                .collect::<String>()
                .trim_matches('-')
                .to_owned()
        })
        .filter(|word| !word.is_empty() && !OPERATORS.contains(&word.as_str()))
        .fold(String::new(), |mut kept, word| {
            // Whole words only, up to MAX_WORDS_LEN characters.
            let more = usize::from(!kept.is_empty()) + word.chars().count();
            if kept.chars().count() + more <= MAX_WORDS_LEN {
                if !kept.is_empty() {
                    kept.push(' ');
                }
                kept.push_str(&word);
            }
            kept
        })
}

/// `template` with each placeholder replaced in one pass, so text put in (a title holding
/// `{destination}`) is never read as a placeholder again.
fn placeholders(template: &str, title: &str, words: &str, destination: &str) -> String {
    let mut out = String::new();
    let mut rest = template;
    'scan: while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let tail = &rest[open..];
        for (name, value) in [
            ("{title_words}", words),
            ("{title}", title),
            ("{destination}", destination),
        ] {
            if let Some(after) = tail.strip_prefix(name) {
                out.push_str(value);
                rest = after;
                continue 'scan;
            }
        }
        out.push('{');
        rest = &tail[1..];
    }
    out.push_str(rest);
    out
}

/// Fills `{title}`, `{title_words}` and `{destination}` in every string of `args`, nested ones
/// too; other values go as they are.
fn fill(args: &BTreeMap<String, Value>, title: &str, words: &str, destination: &str) -> Value {
    fn walk(value: &Value, title: &str, words: &str, destination: &str) -> Value {
        match value {
            Value::String(text) => Value::String(placeholders(text, title, words, destination)),
            Value::Array(items) => Value::Array(
                items
                    .iter()
                    .map(|v| walk(v, title, words, destination))
                    .collect(),
            ),
            Value::Object(map) => Value::Object(
                map.iter()
                    .map(|(k, v)| (k.clone(), walk(v, title, words, destination)))
                    .collect(),
            ),
            other => other.clone(),
        }
    }
    Value::Object(
        args.iter()
            .map(|(k, v)| (k.clone(), walk(v, title, words, destination)))
            .collect(),
    )
}

/// A destination that cannot widen a query: `owner/name` or a team key, letters, digits, `.`,
/// `_`, `-` and one `/` at most (security review of PR 437: a saved value with a space or a
/// `:` would add a qualifier).
fn plain_destination(destination: &str) -> bool {
    !destination.is_empty()
        && destination.matches('/').count() <= 1
        && destination
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '/'))
}

/// The search for `plan`'s card, or `None` when none is made: the 0.3 switch off (R-27,
/// AC-19), no `[actions.similar]` in the preset, the search tool not read for this account
/// (R-32, AC-20), or a title with no word left once cleaned (R-33).
pub fn search(plan: &TicketPlan, registry: &Registry, v0_3: bool) -> Option<SimilarSearch> {
    if !v0_3 {
        return None;
    }
    let connector = registry.get(&plan.connector)?;
    let action = connector.actions.iter().find(|a| a.tool == plan.tool)?;
    let similar = action.similar.as_ref()?;
    if connector.access(&similar.tool) != ToolAccess::Read {
        return None;
    }
    let title = plan.arguments["title"].as_str().unwrap_or_default().trim();
    let words = title_words(title);
    if words.is_empty() || !plain_destination(&plan.destination) {
        return None;
    }
    Some(SimilarSearch {
        account: plan.account.clone(),
        connector: plan.connector.clone(),
        server: plan.server.clone(),
        tool: similar.tool.clone(),
        arguments: fill(&similar.args, title, &words, &plan.destination),
        similar: similar.clone(),
    })
}

/// `url` is `https://` on one of `hosts`, with no user part (`https://github.com@evil.example`).
fn on_hosts(url: &str, hosts: &[String]) -> bool {
    let Some(rest) = url.strip_prefix("https://") else {
        return false;
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    if authority.contains('@') {
        return false;
    }
    let host = authority.split(':').next().unwrap_or_default();
    hosts.iter().any(|h| h.eq_ignore_ascii_case(host))
}

/// The value at a dotted `path` in `item`.
fn at<'v>(item: &'v Value, path: &str) -> Option<&'v Value> {
    if path.is_empty() {
        return Some(item);
    }
    path.split('.').try_fold(item, |value, key| value.get(key))
}

/// A field as text: a string without control or format characters (bidi marks, zero-width;
/// security review of PR 437), a number with `#` (GitHub's issue number).
fn text(value: Option<&Value>) -> Option<String> {
    match value? {
        Value::String(s) => {
            let shown: String = s.chars().filter(|c| !is_hidden(*c)).collect();
            let shown = shown.trim();
            let capped = if shown.chars().count() > MAX_TITLE {
                let cut: String = shown.chars().take(MAX_TITLE - 1).collect();
                format!("{}…", cut.trim_end())
            } else {
                shown.to_owned()
            };
            Some(capped).filter(|t| !t.is_empty())
        }
        Value::Number(n) => Some(format!("#{n}")),
        _ => None,
    }
}

/// Control characters and the format characters that reorder or hide text.
fn is_hidden(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{00AD}' | '\u{061C}' | '\u{180E}' | '\u{FEFF}')
        || ('\u{200B}'..='\u{200F}').contains(&c)
        || ('\u{202A}'..='\u{202E}').contains(&c)
        || ('\u{2060}'..='\u{2069}').contains(&c)
}

impl SimilarSearch {
    /// The open issues in a tool answer (structured content, or JSON in the first text block
    /// that parses), in the server's order, at most [`MAX_SHOWN`] (R-28). An issue whose state
    /// is not open, or that lacks a key or a title, is left out.
    pub fn issues(&self, answer: &Value) -> Vec<SimilarIssue> {
        let body = if answer["structuredContent"].is_object() {
            answer["structuredContent"].clone()
        } else {
            answer["content"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|block| block["text"].as_str())
                .find_map(|text| serde_json::from_str::<Value>(text).ok())
                .unwrap_or_default()
        };
        let fields = &self.similar.fields;
        at(&body, &self.similar.list)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter(|item| {
                at(item, &fields.state)
                    .and_then(Value::as_str)
                    .is_some_and(|state| self.similar.open.iter().any(|o| o == state))
            })
            .filter_map(|item| {
                Some(SimilarIssue {
                    identifier: text(at(item, &fields.identifier))?,
                    title: text(at(item, &fields.title))?,
                    url: fields
                        .url
                        .as_deref()
                        .and_then(|path| at(item, path))
                        .and_then(Value::as_str)
                        .filter(|u| on_hosts(u, &self.similar.hosts))
                        .map(str::to_owned),
                })
            })
            .take(MAX_SHOWN)
            .collect()
    }
}
