//! Learning from the user's questions in the app (spec 12, `intake.md`, R-82 to R-90): its thread, and what
//! `hyperme_platform::questions` asks of the app. Off unless the knowledge base is on and the settings
//! file says all that `Config::learns_from_questions` needs.

use std::sync::{Mutex, PoisonError};

use hyperme_core::config::{self, Config, FromChat, FromQuestions};
use hyperme_core::schedule::Zone;
use hyperme_core::traits::Error;
use hyperme_platform::history::SqliteHistory;
use hyperme_platform::knowledge_page::worth_keeping;
use hyperme_platform::learning::{Home, Outcome};
use hyperme_platform::power::{MacPower, is_low};
use hyperme_platform::presence::MacClock;
use hyperme_platform::questions::{self, App};
use hyperme_providers::llm::AnyModel;
use tauri::AppHandle;
use time::{UtcDateTime, UtcOffset};
use tokio::sync::Notify;

use crate::remember_card::{TURN, on, places};
use crate::runtime;

static ANSWERED: Notify = Notify::const_new();

/// How a read ended, when, and the provider and the model it asked.
type Ended = (Outcome, String, (String, String));

/// Why the last read stopped, while it may still be so (R-117).
static LAST: Mutex<Option<Ended>> = Mutex::new(None);

/// Whom the reads ask. There is one thread that reads, so an answer that comes late is this one's.
static ASKED: Mutex<(String, String)> = Mutex::new((String::new(), String::new()));

/// Why the last read of this provider and model stopped, and when.
pub fn last(provider: &str, model: &str) -> Option<(Outcome, String)> {
    let last = LAST.lock().unwrap_or_else(PoisonError::into_inner).clone();
    told_of(last?, provider, model)
}

/// An answer that comes after the user chose another is not told of that other.
fn told_of((outcome, at, asked): Ended, provider: &str, model: &str) -> Option<(Outcome, String)> {
    (asked.0 == provider && asked.1 == model).then_some((outcome, at))
}

/// The user changed what learning may do: what stopped it may be over, so it looks again.
pub fn changed() {
    *LAST.lock().unwrap_or_else(PoisonError::into_inner) = None;
    answered();
}

/// A yes that nothing stands behind any more, as after an edit by hand, is taken out of the file, so
/// that it does not come on again by itself (R-116).
pub fn drop_old_yes(app: &AppHandle) {
    let old = |config: &Config| {
        config.learning.questions.since.is_some() && config.from_chat() != FromChat::On
    };
    if !runtime::config(app).is_ok_and(|config| old(&config)) {
        return;
    }
    let drop = |text: &str| {
        let without = config::drop_old_yes(text)?;
        Ok(without.unwrap_or_else(|| text.to_owned()))
    };
    // Without the error, which names the file and may quote a line of it.
    if runtime::config_file(app).rewrite(drop).is_err() {
        tracing::warn!("learning's old yes is still in the settings");
    }
}

/// An answer is in its chat.
pub fn answered() {
    if on() {
        ANSWERED.notify_one();
    }
}

/// The user deleted chats: what waits from them goes too. Not on the thread that asked, since the folder
/// may be slow.
pub fn deleted(app: &AppHandle) {
    if !on() {
        return;
    }
    let here = Here(app.clone());
    std::thread::spawn(move || {
        if let Err(error) = questions::drop_gone(&here) {
            tracing::warn!("what waits from deleted chats: {error}");
        }
        crate::knowledge_page::changed(&here.0);
    });
}

/// On a thread of its own: it reads files, and waits for whatever else is at the folder.
pub fn start(app: &AppHandle) {
    if !on() {
        return;
    }
    let here = Here(app.clone());
    std::thread::spawn(move || {
        drop_old_yes(&here.0);
        tauri::async_runtime::block_on(questions::run(&here, &ANSWERED));
    });
}

pub struct Here(pub AppHandle);

impl Zone for Here {
    fn offset_at(&self, at: UtcDateTime) -> UtcOffset {
        MacClock.offset_at(at)
    }
}

impl App for Here {
    type Model = AnyModel;

    fn on(&self) -> Option<FromQuestions> {
        runtime::config(&self.0).ok()?.learns_from_questions()
    }

    fn model(&self, on: &FromQuestions) -> Option<AnyModel> {
        let config = runtime::config(&self.0).ok()?;
        let live = runtime::live_providers(&self.0)?;
        *ASKED.lock().unwrap_or_else(PoisonError::into_inner) =
            (on.task.provider.clone(), on.task.model.clone());
        let keys = crate::settings::provider_keychain();
        match hyperme_providers::any::task_model(&config, &on.task, &keys, &live.cleanup) {
            Ok(model) => Some(model.into_inner()),
            Err(error) => {
                tracing::warn!("learning has no model: {error}");
                None
            }
        }
    }

    fn home(&self) -> Option<Home<'_>> {
        let (folder, writer) = places(&self.0).ok()?;
        let mac = std::fs::read_to_string(writer).ok()?.trim().to_owned();
        Some(Home {
            turn: &TURN,
            folder,
            mac,
            waiting: runtime::data_dir(&self.0).join("knowledge.sqlite3"),
        })
    }

    fn history<T>(
        &self,
        read: impl FnOnce(&SqliteHistory) -> Result<T, Error>,
    ) -> Result<T, String> {
        runtime::with_history(&self.0, read)
    }

    fn busy(&self) -> bool {
        runtime::dictation_busy(&self.0) || runtime::command_on_screen(&self.0) || is_low(&MacPower)
    }

    fn now(&self) -> UtcDateTime {
        UtcDateTime::now()
    }

    fn ended(&self, outcome: Outcome) {
        if let Some(last) = worth_keeping(outcome) {
            let at = questions::rfc3339(self);
            let asked = ASKED.lock().unwrap_or_else(PoisonError::into_inner);
            *LAST.lock().unwrap_or_else(PoisonError::into_inner) =
                last.map(|last| (last, at, asked.clone()));
        }
        if matches!(outcome, Outcome::Read { .. }) {
            crate::knowledge_page::changed(&self.0);
        }
    }

    #[cfg(feature = "rig")]
    fn quiet(&self) -> std::time::Duration {
        let seconds = crate::rig::scenario().and_then(|rig| rig.learn_quiet_s);
        seconds.map_or(questions::QUIET, std::time::Duration::from_secs)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_late_refusal_is_of_its_own_provider() {
        let refused = Outcome::Refused(hyperme_core::traits::ErrorKind::Auth);
        let last = || (refused, String::new(), ("one".to_owned(), "m".to_owned()));
        assert!(told_of(last(), "one", "m").is_some());
        assert!(told_of(last(), "two", "m").is_none());
        assert!(told_of(last(), "one", "n").is_none());
    }
}
