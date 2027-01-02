//! What a Chat thread holds, for the agent (specs/922-hyper-agent, R-19, R-22, R-25): whose
//! thread it is, whether anything private was read in it, and from where. Stored with the thread
//! before each read, so a follow-up after a restart knows it too.

use serde::{Deserialize, Serialize};

/// What a thread holds (R-24, R-26).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Label {
    /// Only his words so far: nothing was read.
    Clean,
    Private,
    /// What a web search returned.
    Web,
    /// Text of a connector the user added, which has no label: it may be private, and the
    /// connector may reach the web.
    Both,
}

impl Label {
    /// The word stored.
    pub fn as_str(self) -> &'static str {
        match self {
            Label::Clean => "clean",
            Label::Private => "private",
            Label::Web => "web",
            Label::Both => "both",
        }
    }

    /// The label of a stored word. A thread from before labels has none, and that, like a word
    /// this build does not know, counts as private (R-22).
    pub fn stored(word: Option<&str>) -> Label {
        match word {
            Some("clean") => Label::Clean,
            Some("web") => Label::Web,
            Some("both") => Label::Both,
            _ => Label::Private,
        }
    }
}

/// What is stored with a thread.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mark {
    /// The agent's thread: its follow-ups go to the agent's model and to no other (R-22).
    pub agent: bool,
    pub label: Label,
    /// The accounts read, such as `google:personal`; `None` when it is not known, as in a thread
    /// from before. An entry that begins with `#` is of the to-dos, which no account in use answers for.
    pub sources: Option<Vec<String>>,
}

impl Mark {
    /// Whether all that was read in the thread is known to come from `accounts` (R-19). An account
    /// is told by the name the user gave it. Signing in again under that name adds `<account>#earlier`
    /// to the thread's sources, which is never one of `accounts`.
    pub fn read_only_from<'a>(&self, accounts: impl IntoIterator<Item = &'a str>) -> bool {
        let accounts: Vec<&str> = accounts.into_iter().collect();
        let known = |id: &String| id.starts_with('#') || accounts.contains(&id.as_str());
        self.sources
            .as_ref()
            .is_some_and(|read| read.iter().all(known))
    }
}

/// An item an answer used (R-21), kept with the answer so its link lives as long.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Used {
    /// The account it was read from, `google:personal`, or `#todos`.
    pub source: String,
    pub id: String,
    pub title: String,
    /// When it is, as people write it: "Tue 8 Dec, 13:00–14:00". A model gets another text.
    pub when: String,
    /// When it starts, for the card, which has no room for more: "Tue 8 Dec, 13:00".
    pub starts: String,
    /// The page that shows it, from the service and checked to be its own; never one the model
    /// wrote (R-30).
    pub page: Option<String>,
}
