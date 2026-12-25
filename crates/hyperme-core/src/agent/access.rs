//! What the agent may read (specs/922-hyper-agent, R-17, R-20, R-24 to R-26, R-31): the one place
//! that decides whether a tool is a read and may run, and that holds the request's label.
//!
//! The first read settles where the whole request, and its thread, may read from: one of HyperMe's
//! connectors, one connector the user added, or the web. Every other source is taken away then and
//! refused if called. Another of HyperMe's own connectors is refused too, until the check of what
//! a read's arguments carry is in use (R-19, slice 6).
//!
//! The app opens neither the web nor an added connector yet ([`Access::open_to`]).

use std::sync::{Mutex, MutexGuard, PoisonError};

use serde_json::Value;

use super::label::{Label, Mark};
use crate::chat::ToolRunner;
use crate::commands::tools::{Tool, ToolSource};
use crate::registry::{Connector, ToolAccess};
use crate::sync::untrusted_text;

/// The most characters of one read that reach the model.
pub const READ_LIMIT: usize = 16_000;

/// The one tool that reaches the web (R-27).
pub const WEB_SEARCH: &str = "web_search";

/// Whether `tool` of `connector` only reads (R-17): HyperMe's own preset lists it as a read, no
/// `[[actions]]` entry names it, and the user has not taken it away. His switch to Read makes no
/// read, and what the server says of the tool is not asked.
pub fn is_read(connector: &Connector, tool: &str) -> bool {
    connector.builtin
        && connector.tools.listed(tool) == Some(ToolAccess::Read)
        && !connector.actions.iter().any(|action| action.tool == tool)
        && connector.access(tool) == ToolAccess::Read
}

/// A connector the user added, which has no label (R-26).
#[derive(Debug, Clone, Copy)]
pub struct Added<'a> {
    pub connector: &'a Connector,
    /// The tools he marked "only looks", by their own names (R-17). What the server says of them
    /// is not a mark.
    pub only_looks: &'a [&'a str],
}

impl Added<'_> {
    fn is_read(&self, tool: &str) -> bool {
        !self.connector.builtin
            && self.only_looks.contains(&tool)
            && self.connector.access(tool) == ToolAccess::Read
    }
}

/// Where a read reads from.
#[derive(Debug, Clone, Copy)]
enum Place<'a> {
    /// The request's own connector, one of HyperMe's: private.
    Own(&'a Connector),
    /// Private and web at once.
    Added(&'a Connector),
    Web,
}

/// What the request holds so far.
#[derive(Debug)]
struct Held {
    label: Label,
    /// The ids of the connectors read; `None` when they are not known.
    connectors: Option<Vec<String>>,
}

impl Held {
    fn clean() -> Self {
        Held {
            label: Label::Clean,
            connectors: Some(Vec::new()),
        }
    }

    /// What a thread holds, for a follow-up (R-25).
    fn stored(mark: &Mark) -> Self {
        let id = |source: &String| match source.split_once(':') {
            Some((connector, _)) => connector.to_owned(),
            None => source.clone(),
        };
        let connectors: Option<Vec<String>> = mark
            .sources
            .as_ref()
            .map(|sources| sources.iter().map(id).collect());
        // Clean, or only the web's, when it is also known that no connector was read.
        let read_nothing = connectors.as_ref().is_some_and(Vec::is_empty);
        Held {
            label: match mark.label {
                Label::Clean | Label::Web if !read_nothing => Label::Private,
                label => label,
            },
            connectors,
        }
    }

    /// Whether a read of `place` may run now. A private thread whose source is not known may read
    /// nothing more: what it holds could be of any other source (R-19, R-22).
    fn allows(&self, place: Place<'_>) -> bool {
        match (self.label, place) {
            (Label::Clean, _) | (Label::Web, Place::Web) => true,
            (Label::Private, Place::Own(connector)) | (Label::Both, Place::Added(connector)) => {
                self.connectors
                    .as_ref()
                    .is_some_and(|ids| !ids.is_empty() && ids.iter().all(|id| *id == connector.id))
            }
            _ => false,
        }
    }

    /// The request reads from `place` from here on.
    fn take(&mut self, place: Place<'_>) {
        let (label, connectors) = match place {
            Place::Own(connector) => (Label::Private, vec![connector.id.clone()]),
            Place::Added(connector) => (Label::Both, vec![connector.id.clone()]),
            Place::Web => (Label::Web, Vec::new()),
        };
        self.label = label;
        self.connectors = Some(connectors);
    }
}

/// The reads of one request: what is offered, and the runner that runs nothing else, whatever was
/// offered.
#[derive(Debug)]
pub struct Access<'a, R> {
    connector: &'a Connector,
    added: &'a [Added<'a>],
    web: bool,
    held: Mutex<Held>,
    tools: &'a [Tool],
    /// Calls the connector. It gets the name the model used.
    runner: &'a R,
}

impl<'a, R> Access<'a, R> {
    /// The reads of `connector` alone.
    pub fn new(connector: &'a Connector, tools: &'a [Tool], runner: &'a R) -> Self {
        Access {
            connector,
            added: &[],
            web: false,
            held: Mutex::new(Held::clean()),
            tools,
            runner,
        }
    }

    /// Opens the request to connectors the user added and to the web as well. It takes what the
    /// thread holds, so that no follow-up is opened to them without it (R-25).
    pub fn open_to(self, added: &'a [Added<'a>], web: bool, thread: &Mark) -> Self {
        Access {
            added,
            web,
            held: Mutex::new(Held::stored(thread)),
            ..self
        }
    }

    /// The tools to offer the model.
    pub fn offered(&self) -> Vec<&'a Tool> {
        let held = self.held();
        self.tools
            .iter()
            .filter(|tool| self.place(tool).is_some_and(|place| held.allows(place)))
            .collect()
    }

    fn held(&self) -> MutexGuard<'_, Held> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Where `tool` reads from, if it is a read this request is open to.
    fn place(&self, tool: &Tool) -> Option<Place<'a>> {
        match &tool.source {
            ToolSource::Connector { connector, tool } if *connector == self.connector.id => {
                is_read(self.connector, tool).then_some(Place::Own(self.connector))
            }
            ToolSource::Connector { connector, tool } => self
                .added
                .iter()
                .find(|added| added.connector.id == *connector && added.is_read(tool))
                .map(|added| Place::Added(added.connector)),
            ToolSource::BuiltIn => (self.web && tool.name == WEB_SEARCH).then_some(Place::Web),
        }
    }
}

impl<R: ToolRunner + Sync> ToolRunner for Access<'_, R> {
    /// Runs a read. What it returns, an error's words included, comes from outside: it is cut to
    /// [`READ_LIMIT`] and fenced as data (R-20).
    async fn run(&self, tool: &str, arguments: &Value) -> Result<String, String> {
        let from = self.enter(tool)?;
        match self.runner.run(tool, arguments).await {
            Ok(content) => Ok(fenced(from, &content)),
            Err(why) => Err(fenced(from, &why)),
        }
    }

    fn closed(&self, tool: &Tool) -> bool {
        self.place(tool)
            .is_some_and(|place| !self.held().allows(place))
    }

    /// The private reads go before the web, whatever their order in the reply (R-24), and a source
    /// with a label before one without.
    fn together(&self, tools: &[&str]) {
        let places: Vec<Place<'_>> = tools.iter().filter_map(|tool| self.named(tool)).collect();
        let own = places.iter().find(|p| matches!(p, Place::Own(_)));
        let first = own.or_else(|| places.iter().find(|p| matches!(p, Place::Added(_))));
        if let Some(place) = first {
            let mut held = self.held();
            if held.allows(*place) {
                held.take(*place);
            }
        }
    }
}

impl<'a, R> Access<'a, R> {
    /// The place of the tool the model calls `name`.
    fn named(&self, name: &str) -> Option<Place<'a>> {
        self.place(self.tools.iter().find(|tool| tool.name == name)?)
    }

    /// Asked again at each call, not taken from what was offered. The label is set before the read
    /// starts, so one that fails counts too. Gives the name of the place read.
    fn enter(&self, name: &str) -> Result<&'a str, String> {
        let place = self
            .named(name)
            .ok_or("it is not a read, so it did not run")?;
        let mut held = self.held();
        if !held.allows(place) {
            return Err(
                "it did not run: this request already reads from somewhere else, and the two \
                 never go together. Say what you found and what is missing"
                    .to_owned(),
            );
        }
        held.take(place);
        Ok(match place {
            Place::Own(connector) | Place::Added(connector) => &connector.name,
            Place::Web => "the web",
        })
    }
}

fn fenced(from: &str, text: &str) -> String {
    match text.char_indices().nth(READ_LIMIT) {
        None => untrusted_text(from, text),
        Some((cut, _)) => format!(
            "{}\nThis is only the first part of what the tool returned. If you use it, say that \
             you saw only part.",
            untrusted_text(from, &text[..cut])
        ),
    }
}
