//! The door to the agent (specs/922-hyper-agent, R-2 to R-7): one more tool, [`WORK_IT_OUT`],
//! beside a command's own. The app adds it to the registry only while the switch is on and the
//! agent has a fit model ([`offer`]); `commands::stages` then offers it, and only in a request to
//! a Commands model with a measured score.

use crate::commands::tools::{ToolClass, ToolRegistry, object};

/// The tool a Commands model calls to give the request to the agent.
pub const WORK_IT_OUT: &str = "work_it_out";

/// It names only what the agent can do already (R-3; for its changes, slice 7, decision 11), and what stays
/// with `answer`, whose own description is not changed: the fallback's retry is offered `answer` too, and
/// sends today's request (AC-11).
const DESCRIPTION: &str = "Answer a question about the user's own calendar on other days than \
today, tomorrow and this week, such as when they last met someone, or when they next do, about \
their mail: what somebody wrote, or when, or about their to-dos: which are overdue, when one is \
due, which are put off or for later. Not for general knowledge or for the titles and times of \
today, tomorrow and this week: those are answer. Also to add a task or an event, or to draft a reply \
to a mail, when something has to be looked up first, such as the day of another event, a free gap or \
the mail itself, and when the user asks for two different things at once. Not for a summary of a mail, \
nor for one plain task, event or ticket: each has its own tool.";

/// `registry` with the door open.
pub fn offer(registry: ToolRegistry) -> ToolRegistry {
    registry.with_built_in(
        WORK_IT_OUT,
        DESCRIPTION,
        object(vec![], &[]),
        ToolClass::Read,
    )
}
