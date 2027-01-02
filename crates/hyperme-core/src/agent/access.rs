//! What the agent may read (specs/922-hyper-agent, R-17, R-20, R-24 to R-26, R-31): the one place
//! that decides whether a tool is a read and may run, and that holds the request's label.
//!
//! The first read settles where the whole request, and its thread, may read from: one of HyperMe's
//! connectors, one connector the user added, or the web. Every other source is taken away then and
//! refused if called. Each account of the connector is a source of its own (R-19): what one holds
//! goes to another only as the check of a read's arguments lets it ([`super::check`]), and three
//! words of it at most in the life of the chat.
//!
//! The to-dos are private and stay on the Mac: they go together with that connector, and never with one
//! the user added or the web.
//!
//! What is read is a [`Source`]. It gets [`Cleared`] places, which only this module makes, so no
//! read can start without having gone through here: [`Access`] is the agent's one [`ToolRunner`].
//!
//! The app opens neither the web nor an added connector yet ([`Access::open_to`]).

use std::sync::{Mutex, MutexGuard, PoisonError};

use futures_util::future::BoxFuture;
use serde_json::Value;

use super::change::{self, Fit, His};
use super::check::{Check, Checked, NOT_NOTED};
use super::label::{Label, Mark};
use super::todos::READ_TODOS;
use crate::chat::ToolRunner;
use crate::commands::tools::{Tool, ToolSource};
use crate::outgoing::{Id, Left, Stopped};
use crate::registry::{Connector, ToolAccess};
use crate::sync::untrusted_text;

/// The most characters of one read that reach the model.
pub const READ_LIMIT: usize = 16_000;

/// The one tool that reaches the web (R-27).
pub const WEB_SEARCH: &str = "web_search";

/// What the model hears of a read that did not run because of what it carried.
const LIMIT: &str = "it did not run: this chat has searched for all the words it may that the \
                     user did not write in it. Say that they have to give the words, \
                     all in one message";
const SEARCHED: &str = "it did not run: this chat has made all the searches it may. Say what you \
                        found and that they have to start a new chat for the rest";
const REFUSED: &str = "it did not run: it carried something you read somewhere else. Search with \
                       the user's own words, or for a surname alone, or say what is missing";
const CONTACT: &str = "it did not run: a number or an address goes only when the user wrote it whole, \
                       and only with words of that same message. Search without it, or say that they \
                       have to write it whole, with all the words to look for, in one message";
const NOT_HIS: &str = "it did not run: after an earlier answer, a search there holds only words the \
                       user wrote in this chat. Search with those, or say that they have to give \
                       the words";
const LEFT_OUT: &str = "Some of the user's accounts were not searched.\n";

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

/// One thing the agent can read, such as the calendar.
pub trait Source: Sync {
    /// What the model is offered.
    fn tool(&self) -> &Tool;

    /// The accounts a read with `arguments` goes to, such as `google:personal`, or what is wrong
    /// with them. It asks nobody anything.
    fn goes_to(&self, arguments: &Value) -> Result<Vec<String>, &'static str>;

    /// Whether what a read with `arguments` takes from `account` holds text of a mail, which no chat keeps
    /// long (R-22).
    fn holds_mail(&self, _account: &str, _arguments: &Value) -> bool {
        false
    }

    /// Reads from `places`, each with its own arguments, and gives what the model gets, in order.
    /// What a service says of a failure stays out of it: only sentences of ours tell of one.
    fn read(&self, places: Vec<Cleared>) -> BoxFuture<'_, Result<Vec<Piece>, &'static str>>;
}

/// An account a read may go to, and with what. Only [`Access`] makes one.
pub struct Cleared {
    source: String,
    arguments: Value,
}

impl Cleared {
    /// The account, such as `google:personal`.
    pub fn source(&self) -> &str {
        &self.source
    }

    /// The arguments to send, and to show in the step: never the ones the model wrote.
    pub fn arguments(&self) -> &Value {
        &self.arguments
    }
}

impl std::fmt::Debug for Cleared {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Cleared")
            .field("source", &self.source)
            .finish_non_exhaustive()
    }
}

/// A part of what a read gives the model.
pub enum Piece {
    /// Text that was read.
    Read {
        /// The account it came from.
        source: String,
        text: String,
        /// The ids and addresses the service gave in it, taken from the fields that hold them.
        ids: Vec<Id>,
    },
    /// A sentence of ours, which holds nothing that was read.
    Ours(&'static str),
}

impl Piece {
    fn text(&self) -> &str {
        match self {
            Piece::Read { text, .. } => text,
            Piece::Ours(text) => text,
        }
    }
}

impl std::fmt::Debug for Piece {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Piece::Read { source, .. } => f
                .debug_struct("Read")
                .field("source", source)
                .finish_non_exhaustive(),
            Piece::Ours(text) => f.debug_tuple("Ours").field(text).finish(),
        }
    }
}

/// What of a chat may have left. Its `Debug` holds none of it.
pub struct Stored {
    /// The words he did not say that the chat's searches have sent, `None` when that cannot be told.
    pub words: Option<Vec<String>>,
    /// How many searches it made in a place other than the only one read, `None` when that cannot be told.
    pub searches: Option<usize>,
    /// Every question of the chat, as he wrote them, those of failed and cancelled answers too. Their
    /// words are his.
    pub questions: Vec<String>,
    /// The accounts that gave text in the chat, `None` when that is not known.
    pub gave: Option<Vec<String>>,
}

impl std::fmt::Debug for Stored {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Stored").finish_non_exhaustive()
    }
}

/// The chat of a request, as it is stored. What cannot be stored before a read is not read.
pub trait Thread: Sync {
    fn mark(&self) -> Result<Mark, String>;

    /// What the chat has sent and asked, both read at one moment.
    fn left(&self) -> Result<Stored, String>;

    /// Counts one more search, and its `new` words as sent, before it is. False when others than `saw` had
    /// left already, or the chat has made all it may.
    fn reserve(&self, saw: &[String], new: &[String]) -> Result<bool, String>;

    /// The chat holds something of `source` from here on, text of a mail or not (R-22). Refused once an
    /// account of the chat was signed in again.
    fn read_from(&self, source: &str, from_mail: bool) -> Result<(), String>;

    /// Text of `source` is about to reach the model (R-19). In a chat where it is not known who gave
    /// some, it stays so.
    fn gave(&self, source: &str) -> Result<(), String>;
}

/// Where a read reads from.
#[derive(Debug, Clone, Copy)]
enum Place<'a> {
    /// The request's own connector, one of HyperMe's: private.
    Own(&'a Connector),
    /// HyperMe's own to-dos: private, and nobody is asked.
    Mac,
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
    /// The to-dos were read.
    todos: bool,
}

impl Held {
    /// What a thread holds, for a follow-up (R-25).
    fn stored(mark: &Mark) -> Self {
        let id = |source: &String| match source.split_once(':') {
            Some((connector, _)) => connector.to_owned(),
            None => source.clone(),
        };
        let of_todos = |source: &&String| source.starts_with('#');
        let todos = mark.sources.iter().flatten().any(|s| of_todos(&s));
        let connectors: Option<Vec<String>> = mark
            .sources
            .as_ref()
            .map(|sources| sources.iter().filter(|s| !of_todos(s)).map(id).collect());
        // Clean, or only the web's, when it is also known that nothing private was read.
        let read_nothing = !todos && connectors.as_ref().is_some_and(Vec::is_empty);
        Held {
            label: match mark.label {
                Label::Clean | Label::Web if !read_nothing => Label::Private,
                label => label,
            },
            connectors,
            todos,
        }
    }

    /// Whether a read of `place` may run now. A private thread whose source is not known may read
    /// nothing more: what it holds could be of any other source (R-19, R-22).
    fn allows(&self, place: Place<'_>) -> bool {
        match (self.label, place) {
            (Label::Clean, _) | (Label::Web, Place::Web) => true,
            (Label::Private, Place::Mac) => self.connectors.is_some(),
            (Label::Private, Place::Own(connector)) | (Label::Both, Place::Added(connector)) => {
                self.connectors.as_ref().is_some_and(|ids| {
                    (self.todos || !ids.is_empty()) && ids.iter().all(|id| *id == connector.id)
                })
            }
            _ => false,
        }
    }

    /// The request reads from `place` from here on.
    fn take(&mut self, place: Place<'_>) {
        let (label, connectors) = match place {
            Place::Mac => {
                self.label = Label::Private;
                self.todos = true;
                return;
            }
            Place::Own(connector) => (Label::Private, vec![connector.id.clone()]),
            Place::Added(connector) => (Label::Both, vec![connector.id.clone()]),
            Place::Web => (Label::Web, Vec::new()),
        };
        self.label = label;
        self.connectors = Some(connectors);
    }
}

/// What HyperMe says of the reads the check did not let go, or not everywhere.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Unsent {
    /// The chat has sent all the words it may.
    pub limit: bool,
    /// The chat has made all the searches it may, though an account may still have been read.
    pub searches: bool,
    /// A search held an address, or a word with a figure, a dot or an `@`, that the user had not written in
    /// one message with its other words.
    pub contact: bool,
    /// The names of the accounts a search after an earlier answer did not go to, for a word the user had
    /// not written in the chat.
    pub not_his: Vec<String>,
    /// A read was not made for any other reason.
    pub refused: bool,
    /// The names of the accounts a read did not go to while it went to others.
    pub left_out: Vec<String>,
}

impl Unsent {
    /// Notes what the check said of one read. `Err` when it goes nowhere: what the model hears.
    fn note(&mut self, checked: &Checked) -> Result<(), &'static str> {
        let refused = |by: Stopped| checked.refused.iter().filter(move |(_, why)| *why == by);
        let stopped = |by: Stopped| refused(by).next().is_some();
        let searches = stopped(Stopped::TooManySearches);
        self.searches |= searches;
        self.contact |= stopped(Stopped::Contact);
        let passed = |name: &String| checked.passed.iter().any(|(id, _)| name_of(id) == name);
        // One left out before and read now, as with fewer words, was not left out; the read it did
        // not get was still not made, which another line may say already.
        let before = self.left_out.len() + self.not_his.len();
        self.left_out.retain(|name| !passed(name));
        self.not_his.retain(|name| !passed(name));
        let fewer = self.left_out.len() + self.not_his.len() < before;
        self.refused |= fewer && !self.contact && !self.searches;
        for (account, _) in refused(Stopped::NotHis) {
            add(&mut self.not_his, name_of(account));
        }
        if checked.passed.is_empty() {
            if searches {
                return Err(SEARCHED);
            }
            if stopped(Stopped::TooManyWords) {
                self.limit = true;
                return Err(LIMIT);
            }
            if stopped(Stopped::NotHis) {
                return Err(NOT_HIS);
            }
            if stopped(Stopped::Contact) {
                return Err(CONTACT);
            }
            self.refused = true;
            return Err(REFUSED);
        }
        for (account, why) in &checked.refused {
            if *why != Stopped::NotHis {
                add(&mut self.left_out, name_of(account));
            }
        }
        Ok(())
    }
}

/// Adds `name` to `names`, once.
fn add(names: &mut Vec<String>, name: &str) {
    if !names.iter().any(|known| known == name) {
        names.push(name.to_owned());
    }
}

/// The name the user gave an account: `work` of `google:work`.
fn name_of(account: &str) -> &str {
    account.split_once(':').map_or(account, |(_, name)| name)
}

/// The reads of one request: what is offered, and the runner that runs nothing else, whatever was
/// offered.
pub struct Access<'a> {
    connector: &'a Connector,
    added: &'a [Added<'a>],
    web: bool,
    held: Mutex<Held>,
    sources: &'a [&'a dyn Source],
    thread: &'a dyn Thread,
    check: Check,
    his: His,
    unsent: Mutex<Unsent>,
}

impl std::fmt::Debug for Access<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Access")
            .field("sources", &self.sources.len())
            .field("held", &self.held)
            .finish_non_exhaustive()
    }
}

impl<'a> Access<'a> {
    /// The reads of `connector` alone, out of `sources`, with what `thread` holds and has sent
    /// (R-25). `his`: the message being answered. `earlier`: the answers the model is given again,
    /// each with the one account its text came from, when that is known.
    pub fn new(
        connector: &'a Connector,
        sources: &'a [&'a dyn Source],
        thread: &'a dyn Thread,
        his: &str,
        earlier: Vec<(Option<String>, String)>,
    ) -> Self {
        // What cannot be read of the chat is taken the strict way: nothing more is read in it, or
        // none but his words leave.
        let held = thread.mark().map_or(
            Held {
                label: Label::Private,
                connectors: None,
                todos: false,
            },
            |mark| Held::stored(&mark),
        );
        let (left, questions) = thread.left().map_or_else(
            |_| (Left::of_chat(None, None, Vec::new()), Vec::new()),
            |stored| {
                let questions = stored.questions.clone();
                let left = Left::of_chat(stored.words, stored.searches, stored.questions);
                (left, questions)
            },
        );
        Access {
            connector,
            added: &[],
            web: false,
            held: Mutex::new(held),
            sources,
            thread,
            check: Check::new(his, earlier, left),
            his: His::new(his, questions),
            unsent: Mutex::default(),
        }
    }

    /// Opens the request to connectors the user added and to the web as well.
    pub fn open_to(self, added: &'a [Added<'a>], web: bool) -> Self {
        Access { added, web, ..self }
    }

    /// The day the request is made on: a follow-up may then ask for days near it that the user did not
    /// write.
    pub fn on(self, today: time::Date) -> Self {
        self.check.set_today(today);
        self
    }

    /// What the user wrote in the chat, for the plan of a change.
    pub fn his(&self) -> &His {
        &self.his
    }

    /// What HyperMe says of the reads that did not go, or not everywhere.
    pub fn unsent(&self) -> Unsent {
        self.notes().clone()
    }

    fn notes(&self) -> MutexGuard<'_, Unsent> {
        self.unsent.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The tools to offer the model.
    pub fn offered(&self) -> Vec<&'a Tool> {
        let held = self.held();
        self.sources
            .iter()
            .map(|source| source.tool())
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
            ToolSource::BuiltIn if tool.name == READ_TODOS => Some(Place::Mac),
            ToolSource::BuiltIn => (self.web && tool.name == WEB_SEARCH).then_some(Place::Web),
        }
    }

    /// The source whose tool the model calls `name`, and its place.
    fn named(&self, name: &str) -> Option<(&'a dyn Source, Place<'a>)> {
        let source = *self.sources.iter().find(|s| s.tool().name == name)?;
        Some((source, self.place(source.tool())?))
    }

    /// Asked again at each call, not taken from what was offered. The label is set before the read
    /// starts, so one that fails counts too.
    fn enter(&self, name: &str) -> Result<(&'a dyn Source, Place<'a>), &'static str> {
        let (source, place) = self
            .named(name)
            .ok_or("it is not a read, so it did not run")?;
        let mut held = self.held();
        if !held.allows(place) {
            return Err(
                "it did not run: this request already reads from somewhere else, and the two \
                 never go together. Say what you found and what is missing",
            );
        }
        held.take(place);
        Ok((source, place))
    }

    /// The accounts a read may go to, each with the arguments to send, stored with the chat before
    /// anything is asked of them. An added connector and the web are not checked: a request reads
    /// one of them and nothing else. Nor are the to-dos: what is asked of them leaves for nowhere.
    async fn clear(
        &self,
        source: &dyn Source,
        place: Place<'_>,
        arguments: &Value,
    ) -> Result<(Vec<Cleared>, bool), &'static str> {
        let accounts = source.goes_to(arguments)?;
        let checked = match place {
            Place::Own(_) => {
                let schema = &source.tool().schema;
                let ask = self.check.ask(self.thread, &accounts, schema, arguments);
                ask.await?
            }
            Place::Mac | Place::Added(_) | Place::Web => Checked {
                passed: accounts
                    .into_iter()
                    .map(|account| (account, arguments.clone()))
                    .collect(),
                refused: Vec::new(),
            },
        };
        self.notes().note(&checked)?;
        let mut places = Vec::new();
        for (account, arguments) in checked.passed {
            let from_mail = source.holds_mail(&account, &arguments);
            let noted = self.thread.read_from(&account, from_mail);
            noted.map_err(|_| NOT_NOTED)?;
            places.push(Cleared {
                source: account,
                arguments,
            });
        }
        Ok((places, !checked.refused.is_empty()))
    }
}

impl ToolRunner for Access<'_> {
    /// A change is only ever weighed: [`run`](Self::run) refuses it.
    fn fit(&self, tool: &str, arguments: &Value) -> Fit {
        change::fit(tool, arguments, &self.his)
    }

    /// Runs a read. What it returns comes from outside: it is cut to [`READ_LIMIT`] and fenced as
    /// data (R-20). A failure is told in a sentence of ours.
    async fn run(&self, tool: &str, arguments: &Value) -> Result<String, String> {
        let (source, place) = self.enter(tool)?;
        let (places, left_out) = self.clear(source, place, arguments).await?;
        let mut pieces = source.read(places).await?;
        if left_out {
            pieces.push(Piece::Ours(LEFT_OUT));
        }
        for source in self.check.gave(&pieces) {
            self.thread.gave(&source).map_err(|_| NOT_NOTED)?;
        }
        let text: String = pieces.iter().map(Piece::text).collect();
        let from = match place {
            Place::Own(connector) | Place::Added(connector) => connector.name.as_str(),
            Place::Mac => "the user's to-do list",
            Place::Web => "the web",
        };
        Ok(fenced(from, &text))
    }

    fn closed(&self, tool: &Tool) -> bool {
        self.place(tool)
            .is_some_and(|place| !self.held().allows(place))
    }

    /// The private reads go before the web, whatever their order in the reply (R-24), and a source
    /// with a label before one without. What the last reads gave counts as read from here on.
    fn together(&self, tools: &[&str]) {
        self.check.next_reply();
        let places = tools.iter().filter_map(|tool| self.named(tool));
        let places: Vec<Place<'_>> = places.map(|(_, place)| place).collect();
        let own = places.iter().find(|p| matches!(p, Place::Own(_)));
        let mac = || places.iter().find(|p| matches!(p, Place::Mac));
        let added = || places.iter().find(|p| matches!(p, Place::Added(_)));
        let first = own.or_else(mac).or_else(added);
        if let Some(place) = first {
            let mut held = self.held();
            if held.allows(*place) {
                held.take(*place);
            }
        }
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
