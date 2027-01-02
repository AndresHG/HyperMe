//! The check of what a read carries, in use (specs/922-hyper-agent, R-19): the rules are
//! [`outgoing::Request`]'s; here is when each text counts as read, that the words of a read are
//! counted with its chat before it is sent, and that the work, which can take long after many
//! reads, runs off the async worker, one call at a time and in the order of the calls.

use std::sync::{Arc, Mutex, PoisonError};

use serde_json::Value;
use time::Date;

use super::access::{Piece, Stored, Thread};
use crate::outgoing::{Id, Left, ReadCall, Request, Stopped};

/// What the model hears when a read could not be noted with its chat.
pub(super) const NOT_NOTED: &str = "the read could not be noted, so it did not run";

/// A text the model has. `source`: the account it came from, `None` when it is not known.
struct Text {
    source: Option<String>,
    text: String,
    ids: Vec<Id>,
}

/// What the check said of one call, for each account it would go to.
#[derive(Default)]
pub(super) struct Checked {
    /// The accounts it may go to, with the arguments to send.
    pub passed: Vec<(String, Value)>,
    pub refused: Vec<(String, Stopped)>,
}

pub(super) struct Check {
    /// The message being answered.
    his: String,
    request: Arc<Mutex<Request>>,
    /// What the model had when it wrote its last reply, not worked out yet. It is taken with
    /// `request` held, so no check runs between a text leaving here and counting as read.
    had: Arc<Mutex<Vec<Text>>>,
    /// What the reads of that reply return: the model gets it with its next request.
    fresh: Mutex<Vec<Text>>,
    /// Held over a whole call, so that they are checked in order.
    turn: tokio::sync::Mutex<()>,
}

impl Check {
    /// `his`: the message being answered. `earlier`: the answers the model is given again, each
    /// with the one account its text came from, when that is known. `left`: what the chat has sent.
    pub(super) fn new(his: &str, earlier: Vec<(Option<String>, String)>, left: Left) -> Self {
        let mut request = Request::new(his);
        request.set_left(left);
        request.follow(earlier.iter().map(|(source, _)| source.clone()).collect());
        let earlier = earlier.into_iter().map(|(source, text)| Text {
            source,
            text,
            ids: Vec::new(),
        });
        Check {
            his: his.to_owned(),
            request: Arc::new(Mutex::new(request)),
            had: Arc::new(Mutex::new(earlier.collect())),
            fresh: Mutex::default(),
            turn: tokio::sync::Mutex::default(),
        }
    }

    /// The day the request is made on.
    pub(super) fn set_today(&self, today: Date) {
        let mut request = self.request.lock().unwrap_or_else(PoisonError::into_inner);
        request.set_today(today);
    }

    /// A read gave `pieces`. Those of one account count as one text, and ours as none. The accounts, each
    /// once.
    pub(super) fn gave(&self, pieces: &[Piece]) -> Vec<String> {
        let mut texts: Vec<Text> = Vec::new();
        for piece in pieces {
            let Piece::Read { source, text, ids } = piece else {
                continue;
            };
            let known = texts
                .iter()
                .position(|t| t.source.as_deref() == Some(source.as_str()));
            let at = known.unwrap_or_else(|| {
                texts.push(Text {
                    source: Some(source.clone()),
                    text: String::new(),
                    ids: Vec::new(),
                });
                texts.len() - 1
            });
            texts[at].text.push_str(text);
            texts[at].ids.extend(ids.iter().cloned());
        }
        let sources = texts.iter().filter_map(|text| text.source.clone());
        let sources = sources.collect();
        list(&self.fresh).extend(texts);
        sources
    }

    /// The model wrote another reply: it has what its last reads gave. The reads of one reply do
    /// not count for each other, whichever ends first.
    pub(super) fn next_reply(&self) {
        let fresh = std::mem::take(&mut *list(&self.fresh));
        list(&self.had).extend(fresh);
    }

    /// Asks for each of `accounts` whether `written` may go there, and counts the search and the words of
    /// all that passed with `thread`, once, before any is sent. `Err`: they could not be counted, so none
    /// may go.
    pub(super) async fn ask(
        &self,
        thread: &dyn Thread,
        accounts: &[String],
        schema: &Value,
        written: &Value,
    ) -> Result<Checked, &'static str> {
        let _turn = self.turn.lock().await;
        // Once more when another answer of the chat has sent words in between.
        for _ in 0..2 {
            // Read each time: another answer may be on its way, and he may have asked something since.
            let stored = thread.left().map_err(|_| NOT_NOTED)?;
            // Another chat, which got the id of the one deleted.
            if !stored.questions.contains(&self.his) {
                return Err(NOT_NOTED);
            }
            let (request, had) = (self.request.clone(), self.had.clone());
            let (accounts, schema) = (accounts.to_vec(), schema.clone());
            let written = written.clone();
            let work = move || work_out(&request, &had, stored, accounts, &schema, &written);
            let worked = tokio::task::spawn_blocking(work).await;
            let (checked, before, after) = worked.ok().flatten().ok_or(NOT_NOTED)?;
            let new = &after.others()[before.others().len()..];
            // One search, however many accounts it goes to. New words are always in one.
            let noted = !after.searched()
                || thread
                    .reserve(before.others(), new)
                    .map_err(|_| NOT_NOTED)?;
            if noted {
                self.request.lock().map_err(|_| NOT_NOTED)?.set_left(after);
                return Ok(checked);
            }
        }
        Err(NOT_NOTED)
    }
}

/// The check itself, with what had left before it and after it. It leaves the request as if nothing
/// had: a call dropped here was not counted with its chat. `None` after a panic, when it is not
/// known what was compared, and when `stored` is of another chat, which got the id of a deleted one.
fn work_out(
    request: &Mutex<Request>,
    had: &Mutex<Vec<Text>>,
    stored: Stored,
    accounts: Vec<String>,
    schema: &Value,
    written: &Value,
) -> Option<(Checked, Left, Left)> {
    let mut request = request.lock().ok()?;
    let had = std::mem::take(&mut *list(had));
    for text in had {
        request.read(text.source.as_deref(), &text.text, &text.ids);
    }
    let mut before = request.left().clone();
    if !before.reload(stored.words, stored.searches, stored.questions) {
        return None;
    }
    request.set_left(before.clone());
    let mut checked = Checked::default();
    for account in accounts {
        let call = ReadCall {
            source: &account,
            added: false,
            schema,
            written,
        };
        match request.check(&call) {
            Ok(allowed) => checked.passed.push((account, allowed.into_arguments())),
            Err(why) => checked.refused.push((account, why)),
        }
    }
    let after = request.left().clone();
    request.set_left(before.clone());
    Some((checked, before, after))
}

fn list<T>(list: &Mutex<Vec<T>>) -> std::sync::MutexGuard<'_, Vec<T>> {
    list.lock().unwrap_or_else(PoisonError::into_inner)
}
