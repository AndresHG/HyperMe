//! What the agent's tests read from: a source for any tool, and a chat that keeps no more than a
//! list (spec 922, slice 6).

#![allow(dead_code)]

use std::sync::Mutex;

use futures_util::future::BoxFuture;
use hyperme_core::agent::access::{Cleared, Piece, Source, Stored, Thread};
use hyperme_core::agent::label::{Label, Mark};
use hyperme_core::commands::tools::Tool;
use hyperme_core::outgoing::OTHERS;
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
    pub left: Mutex<Option<Vec<String>>>,
    pub questions: Mutex<Vec<String>>,
    pub full: bool,
}

impl Default for Chat {
    fn default() -> Self {
        Chat {
            label: Label::Clean,
            sources: Some(Vec::new()),
            read: Mutex::default(),
            left: Mutex::new(Some(Vec::new())),
            questions: Mutex::default(),
            full: false,
        }
    }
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
            questions: self.questions.lock().unwrap().clone(),
        })
    }

    fn reserve(&self, saw: &[String], new: &[String]) -> Result<bool, String> {
        if self.full {
            return Err("disk full".to_owned());
        }
        let mut left = self.left.lock().unwrap();
        let fits = left.as_deref() == Some(saw) && saw.len() + new.len() <= OTHERS;
        if fits {
            *left = Some([saw, new].concat());
        }
        Ok(fits)
    }

    fn read_from(&self, source: &str) -> Result<(), String> {
        self.read.lock().unwrap().push(source.to_owned());
        (!self.full)
            .then_some(())
            .ok_or_else(|| "disk full".to_owned())
    }
}
