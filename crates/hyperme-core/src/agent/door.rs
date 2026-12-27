//! The door to the agent (specs/922-hyper-agent, R-2 to R-7): one more tool, [`WORK_IT_OUT`],
//! beside a command's own. The app adds it to the registry only while the switch is on and the
//! agent has a fit model ([`offer`]); `commands::stages` then offers it, and only in a request to
//! a Commands model with a measured score.

use crate::commands::tools::{ToolClass, ToolRegistry, object};

/// The tool a Commands model calls to give the request to the agent.
pub const WORK_IT_OUT: &str = "work_it_out";

/// It names only what the agent can do already (R-3), and what stays with `answer`, whose own
/// description is not changed: the fallback's retry is offered `answer` too, and sends today's
/// request (AC-11).
const DESCRIPTION: &str = "Answer a question about the user's own calendar on other days than \
today, tomorrow and this week, such as when they last met someone, or when they next do, about \
their mail: what somebody wrote, or when, or about their to-dos: which are overdue, when one is \
due, which are put off or for later. Not for general knowledge or for the titles and times of \
today, tomorrow and this week: those are answer. Not for a summary of a mail or a reply to it, nor \
for adding or changing anything: a task, an event or a ticket has its own tool.";

/// `registry` with the door open.
pub fn offer(registry: ToolRegistry) -> ToolRegistry {
    registry.with_built_in(
        WORK_IT_OUT,
        DESCRIPTION,
        object(vec![], &[]),
        ToolClass::Read,
    )
}
