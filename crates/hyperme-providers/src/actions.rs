//! Running an action through its preview (specs/97-google-connectors, slice 9; R-23): a tool
//! that creates something runs only after the user presses Enter on the preview card; Esc
//! leaves nothing behind. The card is the app's; it answers through [`Confirmer`].

use std::fmt;

use hyperme_core::actions::{self, Gate, Preview};
use hyperme_core::connector_settings::AccountEntry;
use hyperme_core::registry::Connector;
use rmcp::model::CallToolResult;
use serde_json::Value;

use crate::mcp::{ConnectorError, RemoteServer};

/// What the user did on the preview card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    Enter,
    Esc,
}

/// Shows the preview card and waits for Enter or Esc.
pub trait Confirmer {
    fn confirm(&self, preview: &Preview) -> impl Future<Output = Decision> + Send;
}

/// Why an action did not run.
#[derive(Debug)]
pub enum ActionError {
    /// Never runs, switched off, or needs a switch the account does not have.
    Refused(String),
    Connector(ConnectorError),
    /// A write sent after ↵ got no answer in time. It may still have been made, so it is not
    /// sent again; the message says to check (coordinator's review of PR 345).
    TimedOut(String),
}

impl fmt::Display for ActionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ActionError::Refused(reason) => write!(f, "{reason}"),
            ActionError::Connector(error) => write!(f, "{error}"),
            ActionError::TimedOut(what) => write!(f, "{what}"),
        }
    }
}

impl std::error::Error for ActionError {}

/// Runs `tool` with `args` on `server` for `account`: a read tool at once; an "ask before"
/// tool only after Enter on its preview, and nothing at all after Esc (`Ok(None)`).
pub async fn run_action<C: Confirmer + Sync>(
    server: &RemoteServer,
    connector: &Connector,
    account: &AccountEntry,
    tool: &str,
    args: Value,
    confirmer: &C,
) -> Result<Option<CallToolResult>, ActionError> {
    let gate = actions::gate(connector, account, tool).map_err(ActionError::Refused)?;
    if gate == Gate::Confirm {
        let preview = actions::preview(connector, account, tool, &args);
        if confirmer.confirm(&preview).await == Decision::Esc {
            return Ok(None);
        }
    }
    let arguments = match args {
        Value::Object(map) => Some(map),
        Value::Null => None,
        other => {
            return Err(ActionError::Refused(format!(
                "{tool}: arguments must be an object, not {other}"
            )));
        }
    };
    server
        .call_tool(tool, arguments, &[tool.to_owned()])
        .await
        .map(Some)
        .map_err(ActionError::Connector)
}

/// How a ticket command ended (spec 27 slice 7).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TicketEnd {
    /// Esc on the card: nothing was sent (R-19).
    Dropped,
    /// The issue was made; its number or identifier and link, for the done card.
    Created(hyperme_core::commands::ticket::Created),
    /// The server took the write but its answer held no link.
    Made,
}

/// Runs a ticket plan through its card (AC-8): Esc sends nothing; ↵ sends the one write, which
/// is never retried, so a failure or a timeout after ↵ is reported, not repeated (R-16).
pub async fn run_ticket<C: Confirmer + Sync>(
    server: &RemoteServer,
    plan: &hyperme_core::commands::ticket::TicketPlan,
    confirmer: &C,
) -> Result<TicketEnd, ActionError> {
    run_ticket_within(server, plan, confirmer, WRITE_LIMIT).await
}

/// How long a ticket's write may take after ↵ before the card says so.
pub const WRITE_LIMIT: std::time::Duration = std::time::Duration::from_secs(30);

/// [`run_ticket`] with its own limit on the write, for tests.
pub async fn run_ticket_within<C: Confirmer + Sync>(
    server: &RemoteServer,
    plan: &hyperme_core::commands::ticket::TicketPlan,
    confirmer: &C,
    limit: std::time::Duration,
) -> Result<TicketEnd, ActionError> {
    if confirmer.confirm(&plan.preview).await == Decision::Esc {
        return Ok(TicketEnd::Dropped);
    }
    let Value::Object(arguments) = plan.arguments.clone() else {
        return Err(ActionError::Refused(
            "a ticket's arguments must be an object".to_owned(),
        ));
    };
    let call = server.call_tool(
        &plan.tool,
        Some(arguments),
        std::slice::from_ref(&plan.tool),
    );
    let result = tokio::time::timeout(limit, call)
        .await
        .map_err(|_| {
            ActionError::TimedOut(format!(
                "No answer in {} s; check {} before you ask again: it may have been made",
                limit.as_secs().max(1),
                plan.check_in
            ))
        })?
        .map_err(ActionError::Connector)?;
    let answer = serde_json::to_value(&result).unwrap_or_default();
    if answer["isError"] == Value::Bool(true) {
        let text = answer["content"][0]["text"]
            .as_str()
            .unwrap_or("the server refused the ticket");
        return Err(ActionError::Refused(text.chars().take(200).collect()));
    }
    Ok(
        hyperme_core::commands::ticket::created_with(&answer, &plan.created)
            .map_or(TicketEnd::Made, TicketEnd::Created),
    )
}

/// How a Draft ended after its card (spec 381 R-20).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DraftEnd {
    /// Esc on the card: nothing was sent.
    Dropped,
    /// Gmail saved the draft; its link when the answer gave one on Gmail's web app.
    Saved { link: Option<String> },
}

/// How long a draft's write may take after ↵, not counting an approval card from Gmail's
/// server (R-20).
pub const DRAFT_WRITE_LIMIT: std::time::Duration = std::time::Duration::from_secs(30);

/// What the card says when the write got no answer in time (R-20): not the ticket's wording.
pub const DRAFT_MAY_HAVE_SAVED: &str = "May have been saved: check Drafts in Gmail";

/// Gmail's web app: the only place a draft's link may go.
const GMAIL_WEB: &str = "https://mail.google.com/";

/// Runs a reply draft through its card (spec 381 R-20, R-20a): `actions::gate` first, so a
/// refusal ends here and creates nothing; the card always shows, even when the user set
/// `create_draft` to Read (`Gate::Run` is treated as Confirm, unlike [`run_action`]); Esc sends
/// nothing; ↵ sends `create_draft` exactly once, never retried. The write's time limit pauses
/// while an approval card from Gmail's server is open (spec 166), and `approver` shows it.
/// Refused too: an empty To, which the card already refuses (R-17).
#[allow(clippy::too_many_arguments)]
pub async fn run_draft<C: Confirmer + Sync>(
    server: &RemoteServer,
    connector: &Connector,
    account: &AccountEntry,
    args: Value,
    confirmer: &C,
    approver: std::sync::Arc<dyn hyperme_core::approval::Approver>,
    limit: std::time::Duration,
) -> Result<DraftEnd, ActionError> {
    use hyperme_core::mail::draft::CREATE_DRAFT;
    actions::gate(connector, account, CREATE_DRAFT).map_err(ActionError::Refused)?;
    let preview = actions::preview(connector, account, CREATE_DRAFT, &args);
    if confirmer.confirm(&preview).await == Decision::Esc {
        return Ok(DraftEnd::Dropped);
    }
    if args["to"].as_array().is_none_or(Vec::is_empty) {
        return Err(ActionError::Refused(
            "Nothing was saved: To is empty".to_owned(),
        ));
    }
    let Value::Object(arguments) = args else {
        return Err(ActionError::Refused(
            "a draft's arguments must be an object".to_owned(),
        ));
    };
    let cards = hyperme_core::approval::OpenCards::default();
    let approver = cards.approver(approver);
    let allowlist = [CREATE_DRAFT.to_owned()];
    let call = server.call_tool_with(CREATE_DRAFT, Some(arguments), &allowlist, &*approver);
    let result = hyperme_core::approval::within(limit, &cards, call)
        .await
        .ok_or_else(|| ActionError::TimedOut(DRAFT_MAY_HAVE_SAVED.to_owned()))?
        .map_err(ActionError::Connector)?;
    let answer = serde_json::to_value(&result).unwrap_or_default();
    if answer["isError"] == Value::Bool(true) {
        // Never the server's words: they may quote the draft (spec 381 R-30).
        return Err(ActionError::Refused(
            "Gmail refused the draft; nothing was saved".to_owned(),
        ));
    }
    let link = answer["structuredContent"]["viewUrl"]
        .as_str()
        .map(str::to_owned)
        .or_else(|| {
            answer["content"][0]["text"]
                .as_str()
                .and_then(|t| serde_json::from_str::<Value>(t).ok())
                .and_then(|v| v["viewUrl"].as_str().map(str::to_owned))
        })
        .filter(|l| l.starts_with(GMAIL_WEB));
    Ok(DraftEnd::Saved { link })
}
