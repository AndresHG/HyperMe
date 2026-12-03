//! "Hyper, create a ticket for this in GitHub" (specs/27-voice-commands, slice 7, #282): the
//! built-in `create_ticket` tool, the plan a valid call becomes, and the created issue read
//! from the answer.
//!
//! The model fills only what the user said: the title, a body, a repository and labels when
//! said aloud. Everything else comes from the connector's preset and the account in Settings
//! (docs/research/2026-11-29-trackers.md, decisions of 29 November 2026): the repository is the
//! account's default unless one of its named repositories was said (D-3), nobody is assigned
//! (D-4), and only issues are made (D-7). The plan is an outside action (R-13, R-14): the card
//! shows its preview and the one write runs only on ↵, never retried (R-16).

use std::fmt;

use serde_json::{Map, Value, json};

use crate::actions::{Gate, Preview, gate, preview};
use crate::commands::tools::ToolRegistry;
use crate::config::Connectors;
use crate::connector_settings::AccountEntry;
use crate::registry::{Action, Connector, Registry};

/// The built-in tool's name.
pub const CREATE_TICKET: &str = "create_ticket";

/// Why a ticket command stopped before any write.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TicketError {
    /// No tracker account is connected and on.
    NoTracker,
    /// The account has no default repository and none was said.
    NoDefault,
    /// The repository said is not among the account's repositories.
    UnknownRepo(String),
    /// The name said fits more than one repository: the name, and the repositories.
    Ambiguous(String, Vec<String>),
    /// The tool is switched off, or the account lacks what it needs.
    Refused(String),
}

impl fmt::Display for TicketError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TicketError::NoTracker => {
                write!(
                    f,
                    "Connect GitHub in Settings → Connectors to create tickets"
                )
            }
            TicketError::NoDefault => write!(
                f,
                "Pick a default repository for tickets in Settings → Connectors → GitHub"
            ),
            TicketError::UnknownRepo(said) => write!(
                f,
                "No repository called \"{said}\": add it in Settings → Connectors → GitHub"
            ),
            TicketError::Ambiguous(said, repos) => write!(
                f,
                "\"{said}\" could be {}: say the owner too",
                repos.join(" or ")
            ),
            TicketError::Refused(reason) => write!(f, "{reason}"),
        }
    }
}

impl std::error::Error for TicketError {}

/// A ticket ready for its card: where it goes, the one call ↵ makes, and what the card shows.
#[derive(Debug, Clone, PartialEq)]
pub struct TicketPlan {
    /// The account, such as `github:work`.
    pub account: String,
    pub connector: String,
    pub server: String,
    pub tool: String,
    pub arguments: Value,
    pub preview: Preview,
}

/// The issue a confirmed ticket made, for the done card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Created {
    pub number: Option<u64>,
    pub url: String,
}

/// `owner/name`, as GitHub names a repository: two parts of letters, digits, `-`, `_`, `.`.
pub fn check_repo(repo: &str) -> Result<(), String> {
    let part = |p: &str| {
        !p.is_empty()
            && p.chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    };
    match repo.split_once('/') {
        Some((owner, name)) if part(owner) && part(name) => Ok(()),
        _ => Err(format!(
            "{repo:?} is not a repository: write it as owner/name, such as AndresHG/HyperMe"
        )),
    }
}

fn tool_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "title": {"type": "string", "minLength": 1, "description": "A short title for the ticket, in the user's words."},
            "body": {"type": "string", "description": "What the ticket is about: the selected text when there is one, otherwise a sentence or two from what was said."},
            "repo": {"type": "string", "description": "The repository, only when the user named one (\"in mobile app\")."},
            "labels": {"type": "array", "items": {"type": "string"}, "description": "Labels, only when said aloud (\"as a bug\")."},
        },
        "required": ["title"],
        "additionalProperties": false,
    })
}

/// The connector's ticket action, if it has one this build's planner can run: one whose keys
/// wait for spec 382 slice 5 (Linear's) is left out until then.
pub fn tracker_action(connector: &Connector) -> Option<&Action> {
    connector
        .actions
        .iter()
        .find(|a| a.ticket)
        .filter(|a| !a.waits_for_later_slice())
}

/// The accounts that can take a ticket: on, with a connector whose preset has a ticket action.
fn trackers<'a>(
    registry: &'a Registry,
    connectors: &'a Connectors,
) -> impl Iterator<Item = (&'a AccountEntry, &'a Connector, &'a Action)> {
    connectors
        .accounts
        .iter()
        .filter(|a| a.enabled)
        .filter_map(|account| {
            let connector = registry.get(&account.connector)?;
            let action = tracker_action(connector)?;
            Some((account, connector, action))
        })
}

impl ToolRegistry {
    /// Adds `create_ticket` when a tracker account is connected and on (R-13: an outside tool).
    pub fn with_tickets(self, registry: &Registry, connectors: &Connectors) -> ToolRegistry {
        if trackers(registry, connectors).next().is_none() {
            return self;
        }
        self.with_built_in_outside(
            CREATE_TICKET,
            "Create a ticket (an issue) in the user's tracker.",
            tool_schema(),
        )
    }
}

/// Letters and digits only, lower case, so "the Mobile App" matches `mobile-app`.
fn squash(text: &str) -> String {
    text.chars()
        .filter(char::is_ascii_alphanumeric)
        .collect::<String>()
        .to_ascii_lowercase()
}

/// Where the ticket goes (D-3): with no repository said, the first tracker account's default;
/// with one said, the account repository it names, by `owner/name` or by the name alone, with a
/// leading "the" and any spacing or case ignored. A name two repositories share is refused
/// rather than guessed (coordinator's review of PR 345).
fn pick<'a>(
    trackers: &[(&'a AccountEntry, &'a Connector, &'a Action)],
    said: Option<&str>,
) -> Result<(usize, String), TicketError> {
    let Some(said) = said.map(str::trim).filter(|s| !s.is_empty()) else {
        return trackers
            .iter()
            .enumerate()
            .find_map(|(i, (account, _, _))| Some((i, account.default_repo.clone()?)))
            .ok_or(TicketError::NoDefault);
    };
    let words = said.strip_prefix("the ").unwrap_or(said);
    let wanted = squash(words);
    let mut found: Vec<(usize, String)> = Vec::new();
    for (i, (account, _, _)) in trackers.iter().enumerate() {
        for repo in account.default_repo.iter().chain(&account.repos) {
            if squash(repo) == wanted {
                return Ok((i, repo.clone()));
            }
            let by_name = repo
                .split_once('/')
                .is_some_and(|(_, name)| squash(name) == wanted);
            if by_name && !found.iter().any(|(_, r)| r == repo) {
                found.push((i, repo.clone()));
            }
        }
    }
    match found.len() {
        0 => Err(TicketError::UnknownRepo(said.to_owned())),
        1 => Ok(found.remove(0)),
        _ => Err(TicketError::Ambiguous(
            said.to_owned(),
            found.into_iter().map(|(_, r)| r).collect(),
        )),
    }
}

/// The plan for a valid `create_ticket` call (AC-8). Nothing is sent: the card shows
/// `preview`, and ↵ makes the one call.
pub fn plan(
    args: &Value,
    registry: &Registry,
    connectors: &Connectors,
) -> Result<TicketPlan, TicketError> {
    let all: Vec<_> = trackers(registry, connectors).collect();
    if all.is_empty() {
        return Err(TicketError::NoTracker);
    }
    let (at, repo) = pick(&all, args["repo"].as_str())?;
    let (account, connector, action) = all[at];
    if gate(connector, account, &action.tool).map_err(TicketError::Refused)? != Gate::Confirm {
        // R-14: a write is never run without the card, even if a switch says read.
        return Err(TicketError::Refused(format!(
            "{} must ask before it runs",
            action.tool
        )));
    }
    let (owner, name) = repo.split_once('/').unwrap_or_default();

    let mut call = Map::new();
    for (key, value) in &action.fixed {
        call.insert(key.clone(), Value::String(value.clone()));
    }
    call.insert("owner".to_owned(), json!(owner));
    call.insert("repo".to_owned(), json!(name));
    call.insert("title".to_owned(), args["title"].clone());
    if let Some(body) = args["body"].as_str().filter(|b| !b.trim().is_empty()) {
        call.insert("body".to_owned(), json!(body));
    }
    if let Some(labels) = args["labels"].as_array().filter(|l| !l.is_empty()) {
        call.insert("labels".to_owned(), Value::Array(labels.clone()));
    }
    let arguments = Value::Object(call);

    let mut shown = preview(connector, account, &action.tool, &arguments);
    shown
        .lines
        .insert(0, ("Repository".to_owned(), repo.clone()));
    let server = action
        .server
        .clone()
        .or_else(|| connector.servers.first().map(|s| s.id.clone()))
        .unwrap_or_default();
    Ok(TicketPlan {
        account: account.id(),
        connector: connector.id.clone(),
        server,
        tool: action.tool.clone(),
        arguments,
        preview: shown,
    })
}

/// The issue in a tool answer: its link and number, from structured content or from the JSON
/// in a text block. `None` when the answer holds no link.
pub fn created(answer: &Value) -> Option<Created> {
    let from = |item: &Value| -> Option<Created> {
        let url = item["html_url"]
            .as_str()
            .or(item["url"].as_str())?
            .to_owned();
        let number = item["number"].as_u64().or_else(|| {
            url.rsplit('/')
                .next()
                .and_then(|tail| tail.parse::<u64>().ok())
        });
        Some(Created { number, url })
    };
    if let Some(found) = from(&answer["structuredContent"]) {
        return Some(found);
    }
    answer["content"].as_array()?.iter().find_map(|block| {
        let text = block["text"].as_str()?;
        from(&serde_json::from_str::<Value>(text).ok()?)
    })
}
