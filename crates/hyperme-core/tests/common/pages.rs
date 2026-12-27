//! A fake `list_events` that answers in pages, as Google's does (issue #554): page `n` is
//! asked for with `pageToken = "p{n}"`, and an answer carries `nextPageToken` only while a page
//! follows (Google's `list_events` reference, read 6 December 2026).

#![allow(dead_code)]

use std::sync::Mutex;

use hyperme_core::sync::{SyncError, ToolCaller};
use serde_json::{Value, json};

#[derive(Default)]
pub struct PagedCalendar {
    /// The events of each page, in order.
    pub pages: Vec<Vec<Value>>,
    /// Each page's `defaultReminders`, beside its events; none for a page past the end.
    pub defaults: Vec<Value>,
    /// The page that fails, by index.
    pub fail_at: Option<usize>,
    /// Every answer says another page follows (past any cap).
    pub endless: bool,
    /// Every answer gives the same next token.
    pub repeat: bool,
    /// The first answer's next token is a number, not text.
    pub numeric_token: bool,
    /// How many calls fail before the first that answers.
    pub fail_first: Mutex<u32>,
    /// No call is ever answered.
    pub hangs: bool,
    /// The arguments of each call.
    pub calls: Mutex<Vec<Value>>,
}

impl PagedCalendar {
    pub fn new(pages: Vec<Vec<Value>>) -> Self {
        PagedCalendar {
            pages,
            ..PagedCalendar::default()
        }
    }

    pub fn calls(&self) -> Vec<Value> {
        self.calls.lock().unwrap().clone()
    }
}

impl ToolCaller for PagedCalendar {
    async fn call(&self, _server: &str, _tool: &str, args: Value) -> Result<Value, SyncError> {
        self.calls.lock().unwrap().push(args.clone());
        if self.hangs {
            return std::future::pending().await;
        }
        let failing = {
            let mut left = self.fail_first.lock().unwrap();
            let failing = *left > 0;
            *left = left.saturating_sub(1);
            failing
        };
        if failing {
            return Err(SyncError::Failed("could not reach the server".to_owned()));
        }
        let index = args["pageToken"]
            .as_str()
            .and_then(|t| t.strip_prefix('p'))
            .and_then(|n| n.parse::<usize>().ok())
            .unwrap_or(0);
        if self.fail_at == Some(index) {
            return Err(SyncError::Failed("could not reach the server".to_owned()));
        }
        let events = self.pages.get(index).cloned().unwrap_or_default();
        let mut answer =
            json!({ "accessRole": "owner", "timeZone": "Europe/Madrid", "events": events });
        if let Some(defaults) = self.defaults.get(index) {
            answer["defaultReminders"] = defaults.clone();
        }
        let next = if self.repeat {
            Some(1)
        } else if self.endless || index + 1 < self.pages.len() {
            Some(index + 1)
        } else {
            None
        };
        if let Some(next) = next {
            answer["nextPageToken"] = if self.numeric_token {
                json!(next)
            } else {
                json!(format!("p{next}"))
            };
        }
        Ok(answer)
    }
}
