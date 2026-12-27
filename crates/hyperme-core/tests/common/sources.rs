//! What the agent's tests read from: a source for any tool, and a chat that keeps no more than a
//! list (spec 922, slice 6).

#![allow(dead_code)]

use std::sync::Mutex;

use futures_util::future::BoxFuture;
use hyperme_core::agent::access::{Access, Cleared, Piece, Source, Stored, Thread};
use hyperme_core::agent::label::{Label, Mark};
use hyperme_core::commands::tools::Tool;
use hyperme_core::outgoing::{OTHERS, SEARCHES};
use hyperme_core::registry::Connector;
use serde_json::Value;

/// Reads with `tool`, writes its name in `ran`, and gives `text` or fails.
pub struct Reads<'a> {
    pub tool: &'a Tool,
    pub ran: &'a Mutex<Vec<String>>,
    pub text: Result<String, &'static str>,
}

impl Source for Reads<'_> {
    fn tool(&self) -> &Tool {
        self.tool
    }

    /// The main account of the tool's connector.
    fn goes_to(&self, _: &Value) -> Result<Vec<String>, &'static str> {
        let connector = self.tool.name.split("__").next().unwrap_or_default();
        Ok(vec![format!("{connector}:main")])
    }

    fn read(&self, places: Vec<Cleared>) -> BoxFuture<'_, Result<Vec<Piece>, &'static str>> {
        self.ran.lock().unwrap().push(self.tool.name.clone());
        let pieces = self.text.clone().map(|text| {
            let read = |place: &Cleared| Piece::Read {
                source: place.source().to_owned(),
                text: text.clone(),
                ids: Vec::new(),
            };
            places.iter().map(read).collect()
        });
        Box::pin(std::future::ready(pieces))
    }
}

/// A chat as it is stored; as it comes, a new one of the agent's. With `full`, nothing can be stored.
pub struct Chat {
    pub label: Label,
    pub sources: Option<Vec<String>>,
    /// The accounts stored by the reads of this request.
    pub read: Mutex<Vec<String>>,
    /// Those of them that gave text of a mail.
    pub mail: Mutex<Vec<String>>,
    pub left: Mutex<Option<Vec<String>>>,
    /// The searches counted, `None` when that is not known.
    pub searches: Mutex<Option<usize>>,
    pub questions: Mutex<Vec<String>>,
    /// The accounts that gave text, `None` when that is not known.
    pub gave: Mutex<Option<Vec<String>>>,
    pub full: bool,
    /// Nothing more can be stored once a read has begun.
    pub full_after: bool,
}

impl Default for Chat {
    fn default() -> Self {
        Chat {
            label: Label::Clean,
            sources: Some(Vec::new()),
            read: Mutex::default(),
            mail: Mutex::default(),
            left: Mutex::new(Some(Vec::new())),
            searches: Mutex::new(Some(0)),
            questions: Mutex::default(),
            gave: Mutex::new(Some(Vec::new())),
            full: false,
            full_after: false,
        }
    }
}

/// The reads of a request in `chat`, which holds the message being answered, `his`, as every chat does.
pub fn access_over<'a>(
    connector: &'a Connector,
    sources: &'a [&'a dyn Source],
    chat: &'a Chat,
    his: &str,
    earlier: Vec<(Option<String>, String)>,
) -> Access<'a> {
    let mut questions = chat.questions.lock().unwrap();
    if !questions.iter().any(|question| question == his) {
        questions.push(his.to_owned());
    }
    drop(questions);
    Access::new(connector, sources, chat, his, earlier)
}

impl Thread for Chat {
    fn mark(&self) -> Result<Mark, String> {
        let mut sources = self.sources.clone();
        for read in self.read.lock().unwrap().iter() {
            if let Some(known) = sources.as_mut().filter(|known| !known.contains(read)) {
                known.push(read.clone());
            }
        }
        Ok(Mark {
            agent: true,
            label: self.label,
            sources,
        })
    }

    fn left(&self) -> Result<Stored, String> {
        Ok(Stored {
            words: self.left.lock().unwrap().clone(),
            searches: *self.searches.lock().unwrap(),
            questions: self.questions.lock().unwrap().clone(),
            gave: self.gave.lock().unwrap().clone(),
        })
    }

    fn reserve(&self, saw: &[String], new: &[String]) -> Result<bool, String> {
        if self.full {
            return Err("disk full".to_owned());
        }
        let mut left = self.left.lock().unwrap();
        let mut searches = self.searches.lock().unwrap();
        let fits = left.as_deref() == Some(saw) && saw.len() + new.len() <= OTHERS;
        let Some(made) = searches.filter(|made| *made < SEARCHES) else {
            return Ok(false);
        };
        if new.is_empty() || fits {
            *searches = Some(made + 1);
        }
        if !new.is_empty() && fits {
            *left = Some([saw, new].concat());
        }
        Ok(new.is_empty() || fits)
    }

    fn read_from(&self, source: &str, from_mail: bool) -> Result<(), String> {
        let mut read = self.read.lock().unwrap();
        let known = self.sources.iter().flatten().chain(read.iter());
        if known.clone().any(|known| known.ends_with("#earlier")) {
            return Err("signed in again".to_owned());
        }
        read.push(source.to_owned());
        if from_mail {
            self.mail.lock().unwrap().push(source.to_owned());
        }
        (!self.full)
            .then_some(())
            .ok_or_else(|| "disk full".to_owned())
    }

    fn gave(&self, source: &str) -> Result<(), String> {
        if self.full_after {
            return Err("disk full".to_owned());
        }
        if let Some(gave) = self.gave.lock().unwrap().as_mut()
            && !gave.iter().any(|s| s == source)
        {
            gave.push(source.to_owned());
        }
        Ok(())
    }
}
