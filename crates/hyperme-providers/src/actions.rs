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

/// Asks the settings as they are now whether an outside write may still go (issue 639): `Err`
/// with the words why not (the account or its switch turned off since the card). Every write
/// asks it right before its call, and again when the server's approval card is answered, so a
/// switch turned off while a card or Gmail's approval is open sends nothing.
pub type StillAllowed = std::sync::Arc<dyn Fn() -> Result<(), String> + Send + Sync>;

/// An approver that asks [`StillAllowed`] once the user has chosen: switched off meanwhile, the
/// choice is not sent (the server gets no approval and makes nothing), and why is kept.
struct Rechecked {
    inner: std::sync::Arc<dyn hyperme_core::approval::Approver>,
    still: StillAllowed,
    refused: std::sync::Arc<std::sync::Mutex<Option<String>>>,
}

impl hyperme_core::approval::Approver for Rechecked {
    fn answer(
        &self,
        ask: hyperme_core::approval::ApprovalAsk,
    ) -> hyperme_core::approval::ApprovalFuture<'_> {
        use hyperme_core::approval::Approval;
        Box::pin(async move {
            let answer = self.inner.answer(ask).await;
            if matches!(answer, Approval::Choice(_))
                && let Err(why) = (self.still)()
            {
                *self.refused.lock().unwrap_or_else(|e| e.into_inner()) = Some(why);
                return Approval::NoAnswer;
            }
            answer
        })
    }
}

/// Runs `tool` with `args` on `server` for `account`: a read tool at once; an "ask before"
/// tool only after Enter on its preview, and nothing at all after Esc (`Ok(None)`); `still`
/// asked right before the call (issue 639).
pub async fn run_action<C: Confirmer + Sync>(
    server: &RemoteServer,
    connector: &Connector,
    account: &AccountEntry,
    tool: &str,
    args: Value,
    confirmer: &C,
    still: StillAllowed,
) -> Result<Option<CallToolResult>, ActionError> {
    let gate = actions::gate(connector, account, tool).map_err(ActionError::Refused)?;
    let args = if gate == Gate::Confirm {
        let preview = actions::preview(connector, account, tool, &args);
        if confirmer.confirm(&preview).await == Decision::Esc {
            return Ok(None);
        }
        preview.arguments().clone()
    } else {
        args
    };
    still().map_err(ActionError::Refused)?;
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
    still: StillAllowed,
) -> Result<TicketEnd, ActionError> {
    run_ticket_within(server, plan, confirmer, WRITE_LIMIT, still).await
}

/// How long a ticket's write may take after ↵ before the card says so.
pub const WRITE_LIMIT: std::time::Duration = std::time::Duration::from_secs(30);

/// The card was the confirmation: ↵ was already pressed (a ticket's or a draft's card).
#[derive(Debug, Clone, Copy)]
pub struct Pressed;

impl Confirmer for Pressed {
    async fn confirm(&self, _: &Preview) -> Decision {
        Decision::Enter
    }
}

/// The limit on a write after ↵, and what the card says when it runs out.
struct Limit {
    time: std::time::Duration,
    /// Answers the approval cards the server asks for while the write waits, whose time does
    /// not count (spec 381 R-20). `None`: nobody answers (a ticket), and the limit runs straight.
    approver: Option<std::sync::Arc<dyn hyperme_core::approval::Approver>>,
    timed_out: String,
    /// The settings as they are now, asked before the call and at an approval (issue 639).
    still: StillAllowed,
}

/// What the card says when the server answers the write with an error.
enum OnRefusal<'a> {
    /// The server's own words, cut to 200 characters, or these when it gave none.
    ServerWords(&'a str),
    /// These words, never the server's: they may quote what was written (spec 381 R-30).
    Fixed(&'a str),
}

/// What one write after ↵ came to.
enum Written {
    Dropped,
    Answered(Value),
}

/// One write after ↵ on a card, shared by tickets and drafts: the card first (Esc sends
/// nothing), then `check` on the arguments, which are the preview's own and no others (spec 922,
/// R-32), then `tool` called exactly once under `limit`, never
/// retried, and an answer marked as an error refused in `on_refusal`'s words. A failure or a
/// timeout after ↵ is reported, never repeated (spec 27 R-16, spec 381 R-20).
#[allow(clippy::too_many_arguments)]
async fn write_after_enter<C: Confirmer + Sync>(
    server: &RemoteServer,
    tool: &str,
    preview: &Preview,
    confirmer: &C,
    check: impl FnOnce(&Value) -> Result<(), ActionError>,
    limit: Limit,
    on_refusal: OnRefusal<'_>,
) -> Result<Written, ActionError> {
    if confirmer.confirm(preview).await == Decision::Esc {
        return Ok(Written::Dropped);
    }
    check(preview.arguments())?;
    let Value::Object(arguments) = preview.arguments().clone() else {
        return Err(ActionError::Refused(format!(
            "{tool}: the arguments must be an object"
        )));
    };
    // The card may have waited: the settings now, right before anything leaves (issue 639).
    (limit.still)().map_err(ActionError::Refused)?;
    let cards = hyperme_core::approval::OpenCards::default();
    let refused = std::sync::Arc::new(std::sync::Mutex::new(None));
    let approver = match limit.approver {
        Some(inner) => cards.approver(std::sync::Arc::new(Rechecked {
            inner,
            still: limit.still.clone(),
            refused: refused.clone(),
        })),
        None => std::sync::Arc::new(hyperme_core::approval::Unattended),
    };
    let allowlist = [tool.to_owned()];
    let call = server.call_tool_with(tool, Some(arguments), &allowlist, &*approver);
    let result = hyperme_core::approval::within(limit.time, &cards, call)
        .await
        .ok_or(ActionError::TimedOut(limit.timed_out))?
        .map_err(|error| {
            // An approval held back because the switch went off: say that, not "needs approval".
            match refused.lock().unwrap_or_else(|e| e.into_inner()).take() {
                Some(why) => ActionError::Refused(why),
                None => ActionError::Connector(error),
            }
        })?;
    let answer = serde_json::to_value(&result).unwrap_or_default();
    if answer["isError"] == Value::Bool(true) {
        let words = match on_refusal {
            OnRefusal::ServerWords(otherwise) => answer["content"][0]["text"]
                .as_str()
                .unwrap_or(otherwise)
                .chars()
                .take(200)
                .collect(),
            OnRefusal::Fixed(words) => words.to_owned(),
        };
        return Err(ActionError::Refused(words));
    }
    Ok(Written::Answered(answer))
}

/// [`run_ticket`] with its own limit on the write, for tests.
pub async fn run_ticket_within<C: Confirmer + Sync>(
    server: &RemoteServer,
    plan: &hyperme_core::commands::ticket::TicketPlan,
    confirmer: &C,
    limit: std::time::Duration,
    still: StillAllowed,
) -> Result<TicketEnd, ActionError> {
    let timed_out = format!(
        "No answer in {} s; check {} before you ask again: it may have been made",
        limit.as_secs().max(1),
        plan.check_in
    );
    let written = write_after_enter(
        server,
        &plan.tool,
        &plan.preview,
        confirmer,
        |_| Ok(()),
        Limit {
            time: limit,
            approver: None,
            timed_out,
            still,
        },
        OnRefusal::ServerWords("the server refused the ticket"),
    )
    .await?;
    Ok(match written {
        Written::Dropped => TicketEnd::Dropped,
        Written::Answered(answer) => {
            hyperme_core::commands::ticket::created_with(&answer, &plan.created)
                .map_or(TicketEnd::Made, TicketEnd::Created)
        }
    })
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
    still: StillAllowed,
) -> Result<DraftEnd, ActionError> {
    use hyperme_core::mail::draft::CREATE_DRAFT;
    actions::gate(connector, account, CREATE_DRAFT).map_err(ActionError::Refused)?;
    let preview = actions::preview(connector, account, CREATE_DRAFT, &args);
    let written = write_after_enter(
        server,
        CREATE_DRAFT,
        &preview,
        confirmer,
        |args| match args["to"].as_array() {
            Some(to) if !to.is_empty() => Ok(()),
            _ => Err(ActionError::Refused(
                "Nothing was saved: To is empty".to_owned(),
            )),
        },
        Limit {
            time: limit,
            approver: Some(approver),
            timed_out: DRAFT_MAY_HAVE_SAVED.to_owned(),
            still,
        },
        // Never the server's words: they may quote the draft (spec 381 R-30).
        OnRefusal::Fixed("Gmail refused the draft; nothing was saved"),
    )
    .await?;
    let Written::Answered(answer) = written else {
        return Ok(DraftEnd::Dropped);
    };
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

/// How an event command ended after its card (spec 232 R-27 to R-29).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EventEnd {
    /// Esc on the card: nothing was sent.
    Dropped,
    /// Google added the event; the event from its answer, when the answer held one, for the
    /// done card's Open and the cache (R-29).
    Added { event: Option<Value> },
}

/// What the card says when the write got no answer in time (R-28): no second ↵.
pub const EVENT_MAY_HAVE_BEEN_ADDED: &str = "This event may have been added: check your calendar";

/// Runs an event plan through its card (spec 232 R-27, R-28): `actions::gate` first, which must
/// answer Confirm, so a refusal or a switch set to "read" adds nothing; the card always shows;
/// Esc sends nothing; ↵ sends `create_event` exactly once under `limit`, never retried. Refused
/// too, before any call: arguments that name guests or would notify anyone (CAL-6), which the
/// plan never makes.
pub async fn run_event<C: Confirmer + Sync>(
    server: &RemoteServer,
    connector: &Connector,
    account: &AccountEntry,
    plan: &hyperme_core::commands::event::EventPlan,
    confirmer: &C,
    limit: std::time::Duration,
    still: StillAllowed,
) -> Result<EventEnd, ActionError> {
    if actions::gate(connector, account, &plan.tool).map_err(ActionError::Refused)? != Gate::Confirm
    {
        return Err(ActionError::Refused(format!(
            "{} must ask before it runs",
            plan.tool
        )));
    }
    if account.id() != plan.preview.account() {
        return Err(ActionError::Refused(
            "Nothing was added: this is not the account on the card".to_owned(),
        ));
    }
    let written = write_after_enter(
        server,
        &plan.tool,
        &plan.preview,
        confirmer,
        |args| {
            let guests = ["attendees", "attendeeEmails"]
                .iter()
                .any(|key| args.get(key).is_some());
            if guests || args["notificationLevel"] != "NONE" {
                return Err(ActionError::Refused(
                    "Nothing was added: an event never invites anyone".to_owned(),
                ));
            }
            Ok(())
        },
        Limit {
            time: limit,
            approver: None,
            timed_out: EVENT_MAY_HAVE_BEEN_ADDED.to_owned(),
            still,
        },
        // Never the server's words: they may quote the event.
        OnRefusal::Fixed("Google refused the event; nothing was added"),
    )
    .await?;
    Ok(match written {
        Written::Dropped => EventEnd::Dropped,
        Written::Answered(answer) => EventEnd::Added {
            event: hyperme_core::commands::event::created(&answer),
        },
    })
}
