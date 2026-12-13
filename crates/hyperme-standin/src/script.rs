//! Scripts (R-8): what changes one tool's answers for a run. Each is set before the calls it
//! changes and touches only its own tool; every answer a script changed is marked `scripted` in
//! the record.

use std::collections::HashMap;
use std::time::Duration;

use serde_json::{Value, json};

/// One script on one tool.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Script {
    /// Every call of `tool` waits this long before it is answered.
    Delay { tool: String, delay: Duration },
    /// The next `count` calls of `tool` fail, as `how` says.
    Fail {
        tool: String,
        count: usize,
        how: Failure,
    },
    /// The next `count` calls of `tool` are answered first with Google's approval form
    /// (`approval_choice`, spec 166): sent again with its `requestState` and an `ALLOW_*`
    /// choice, the call completes; with `DENY_ONCE`, or any other choice, it ends as Google's
    /// "Action canceled." error result. `count` falls only when a form is answered, so a call
    /// that drops the form and simply tries again is asked again, as Google would. The
    /// "always" choices are taken as `ALLOW_ONCE`: a later call is still asked.
    Approval { tool: String, count: usize },
}

/// How a scripted failure fails.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    /// HTTP 503, before the MCP server sees the call.
    Http503,
    /// A tool error result (`isError`).
    ToolError,
}

/// What a script does to one tool call that reached the MCP handler.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Turn {
    /// Answer this error result.
    ToolError,
    /// Answer `input_required` with this form.
    Ask(Value),
    /// The form was answered with an allow: answer as usual.
    Allowed,
    /// The form was answered with anything else.
    Denied,
}

#[derive(Debug, Default)]
pub(crate) struct Scripts {
    list: Vec<Script>,
    /// Forms sent and not yet answered: their `requestState`, and the tool asked for.
    pending: HashMap<String, String>,
    asked: usize,
}

impl Scripts {
    pub(crate) fn add(&mut self, script: Script) {
        self.list.push(script);
    }

    /// The delay scripted on `tool`, if any.
    pub(crate) fn delay(&self, tool: &str) -> Option<Duration> {
        self.list.iter().find_map(|s| match s {
            Script::Delay { tool: t, delay } if t == tool => Some(*delay),
            _ => None,
        })
    }

    /// Whether this call of `tool` gets HTTP 503; counts it when it does.
    pub(crate) fn take_http_failure(&mut self, tool: &str) -> bool {
        self.take_failure(tool, Failure::Http503)
    }

    fn take_failure(&mut self, tool: &str, failure: Failure) -> bool {
        for script in &mut self.list {
            if let Script::Fail {
                tool: t,
                count,
                how,
            } = script
                && t == tool
                && *how == failure
                && *count > 0
            {
                *count -= 1;
                return true;
            }
        }
        false
    }

    /// What the scripts do to a call of `tool` that carries `request_state` and, from its
    /// `inputResponses`, the `approval_choice` value `choice`. `None`: no script applies.
    pub(crate) fn turn(
        &mut self,
        tool: &str,
        request_state: Option<&str>,
        choice: Option<&str>,
    ) -> Option<Turn> {
        if let Some(state) = request_state
            && self.pending.get(state).is_some_and(|t| t == tool)
        {
            self.pending.remove(state);
            for script in &mut self.list {
                if let Script::Approval { tool: t, count } = script
                    && t == tool
                    && *count > 0
                {
                    *count -= 1;
                    break;
                }
            }
            return Some(if choice.is_some_and(|c| c.starts_with("ALLOW_")) {
                Turn::Allowed
            } else {
                Turn::Denied
            });
        }
        if self.take_failure(tool, Failure::ToolError) {
            return Some(Turn::ToolError);
        }
        for script in &self.list {
            if let Script::Approval { tool: t, count } = script
                && t == tool
                && *count > 0
            {
                self.asked += 1;
                let state = format!("standin-state-{}", self.asked);
                self.pending.insert(state.clone(), tool.to_owned());
                return Some(Turn::Ask(form(tool, &state)));
            }
        }
        None
    }
}

/// Google's approval form for `tool` (spec 166: `input_required`, an `inputRequests` map with
/// `approval_choice`, four choices, and a `requestState`).
fn form(tool: &str, state: &str) -> Value {
    json!({
        "resultType": "input_required",
        "inputRequests": {"approval_choice": {
            "method": "elicitation/create",
            "params": {
                "mode": "form",
                "message": format!("HyperMe wants to use **{tool}** on invented mail."),
                "requestedSchema": {
                    "type": "object",
                    "required": ["approval_choice"],
                    "properties": {"approval_choice": {
                        "type": "string",
                        "title": format!("Allow HyperMe to use {tool}?"),
                        "enum": ["ALLOW_ONCE", "ALLOW_OWNER_ALWAYS", "ALLOW_TOOL_ALWAYS",
                                 "DENY_ONCE"],
                        "enumNames": ["Allow once", "Always allow for these owners",
                                      "Always allow this tool", "Don't allow"],
                    }},
                },
            }
        }},
        "requestState": state,
    })
}

/// Google's answer to a denied approval.
pub(crate) fn canceled() -> Value {
    json!({
        "resultType": "complete",
        "isError": true,
        "content": [{"type": "text", "text": "Action canceled."}],
    })
}
