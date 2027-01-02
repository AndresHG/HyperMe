//! The scripted model of a request to the agent (spec 922).

#![allow(dead_code)]

use std::sync::Mutex;

use hyperme_core::chat::{AnswerEvent, AnswerModel, Message};
use hyperme_core::commands::tools::Tool;
use hyperme_core::traits::Error;
use serde_json::Value;
use tokio::sync::mpsc::UnboundedSender;

/// A model that plays its rounds in order and records each request, tools and all.
pub struct Scripted {
    rounds: Mutex<Vec<Vec<AnswerEvent>>>,
    sent: Mutex<Vec<String>>,
}

impl Scripted {
    pub fn new(mut rounds: Vec<Vec<AnswerEvent>>) -> Self {
        rounds.reverse();
        Scripted {
            rounds: Mutex::new(rounds),
            sent: Mutex::default(),
        }
    }

    pub fn sent(&self) -> Vec<String> {
        self.sent.lock().unwrap().clone()
    }
}

impl AnswerModel for Scripted {
    fn model(&self) -> &str {
        "scripted"
    }

    async fn stream(
        &self,
        messages: &[Message],
        tools: &[&Tool],
        events: UnboundedSender<AnswerEvent>,
    ) -> Result<(), Error> {
        let names: Vec<&str> = tools.iter().map(|t| t.name.as_str()).collect();
        self.sent
            .lock()
            .unwrap()
            .push(format!("{names:?} {messages:?}"));
        for event in self.rounds.lock().unwrap().pop().expect("a round left") {
            let _ = events.send(event);
        }
        Ok(())
    }
}

pub fn say(text: &str) -> Vec<AnswerEvent> {
    vec![AnswerEvent::Text(text.to_owned())]
}

pub fn call(name: &str, arguments: Value) -> Vec<AnswerEvent> {
    vec![AnswerEvent::ToolCall {
        id: "c1".to_owned(),
        name: name.to_owned(),
        arguments,
    }]
}
