//! What the agent may read (specs/922-hyper-agent, R-17, R-20, R-31): the one place that decides
//! whether a tool is a read and may run.
//!
//! For now a request has one source, one connector's account. The web, a tool with no source and
//! any other connector's are never offered and never run; they come with slice 2's label.

use serde_json::Value;

use crate::chat::ToolRunner;
use crate::commands::tools::{Tool, ToolSource};
use crate::registry::{Connector, ToolAccess};
use crate::sync::untrusted_text;

/// The most characters of one read that reach the model.
pub const READ_LIMIT: usize = 16_000;

/// Whether `tool` of `connector` only reads (R-17): HyperMe's own preset lists it as a read, no
/// `[[actions]]` entry names it, and the user has not taken it away. His switch to Read makes no
/// read, and what the server says of the tool is not asked.
pub fn is_read(connector: &Connector, tool: &str) -> bool {
    connector.builtin
        && connector.tools.listed(tool) == Some(ToolAccess::Read)
        && !connector.actions.iter().any(|action| action.tool == tool)
        && connector.access(tool) == ToolAccess::Read
}

/// The reads of one request: what is offered, and the runner that runs nothing else, whatever was
/// offered.
#[derive(Debug)]
pub struct Access<'a, R> {
    connector: &'a Connector,
    tools: &'a [Tool],
    /// Calls the connector. It gets the name the model used.
    runner: &'a R,
}

impl<'a, R> Access<'a, R> {
    pub fn new(connector: &'a Connector, tools: &'a [Tool], runner: &'a R) -> Self {
        Access {
            connector,
            tools,
            runner,
        }
    }

    /// The tools to offer the model.
    pub fn offered(&self) -> Vec<&'a Tool> {
        self.tools.iter().filter(|tool| self.allows(tool)).collect()
    }

    fn allows(&self, tool: &Tool) -> bool {
        match &tool.source {
            ToolSource::Connector { connector, tool } => {
                *connector == self.connector.id && is_read(self.connector, tool)
            }
            ToolSource::BuiltIn => false,
        }
    }
}

impl<R: ToolRunner + Sync> ToolRunner for Access<'_, R> {
    /// Runs a read. What it returns, an error's words included, comes from outside: it is cut to
    /// [`READ_LIMIT`] and fenced as data (R-20).
    async fn run(&self, tool: &str, arguments: &Value) -> Result<String, String> {
        if !self.runs(tool) {
            return Err("it is not a read, so it did not run".to_owned());
        }
        match self.runner.run(tool, arguments).await {
            Ok(content) => Ok(self.fenced(&content)),
            Err(why) => Err(self.fenced(&why)),
        }
    }
}

impl<R> Access<'_, R> {
    /// Asked again at each call, not taken from what was offered.
    fn runs(&self, name: &str) -> bool {
        self.tools
            .iter()
            .any(|tool| tool.name == name && self.allows(tool))
    }

    fn fenced(&self, text: &str) -> String {
        match text.char_indices().nth(READ_LIMIT) {
            None => untrusted_text(&self.connector.name, text),
            Some((cut, _)) => format!(
                "{}\nThis is only the first part of what the tool returned. If you use it, say that \
                 you saw only part.",
                untrusted_text(&self.connector.name, &text[..cut])
            ),
        }
    }
}
