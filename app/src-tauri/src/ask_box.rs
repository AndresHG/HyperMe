//! The quick sheet's ask box (spec 391, slice 4; R-23, R-24): one line to type to Hyper on every
//! tab. It takes the keyboard only when clicked or opened by the shortcut (R-6): the pill's panel
//! may become key only while the box has the cursor (`sheet_panel::box_may_take_cursor`), and the
//! app in front is never activated. Typed text goes through the voice-command router as if it
//! had been said after the name: a command shows its card from the sheet, with its usual preview;
//! a question, or plain words, opens or continues a thread on the Chat tab. A dictation while the
//! box has the cursor puts its words in the box ([`AskBoxInserter`]). Esc in the box, a command's
//! card or the sheet closing gives the keyboard back to the app that had it.

use std::sync::Arc;

use hyperme_core::traits::{Error, Inserter};
use serde::Serialize;
use tauri::AppHandle;

/// What a typed ask came to, for the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SheetAsked {
    /// A question, answered in this thread (the Chat tab shows it).
    Thread { thread: i64 },
    /// A command: its card took the sheet's place (R-53).
    Card,
}

/// The dictation's inserter, with the ask box in front of it: while the box has the cursor, a
/// dictation's words go into the box (`to_box` returns true once it took them) instead of being
/// pasted into the app in front (R-23). Everything else is the inner inserter's.
pub struct AskBoxInserter<I> {
    inner: I,
    to_box: Arc<dyn Fn(&str) -> bool + Send + Sync>,
}

impl<I> AskBoxInserter<I> {
    pub fn new(inner: I, to_box: Arc<dyn Fn(&str) -> bool + Send + Sync>) -> Self {
        AskBoxInserter { inner, to_box }
    }
}

impl<I: Inserter + Send> Inserter for AskBoxInserter<I> {
    async fn paste(&mut self, text: &str) -> Result<(), Error> {
        if (self.to_box)(text) {
            return Ok(());
        }
        self.inner.paste(text).await
    }

    async fn copy(&mut self, text: &str) -> Result<(), Error> {
        self.inner.copy(text).await
    }

    async fn copy_selection(&mut self, wait: std::time::Duration) -> Option<String> {
        self.inner.copy_selection(wait).await
    }

    fn restore_clipboard(&mut self) {
        self.inner.restore_clipboard();
    }
}

fn preview_on(app: &AppHandle) -> Result<(), String> {
    if hyperme_core::preview::v0_2_or_off(crate::runtime::config(app).ok().as_deref()) {
        Ok(())
    } else {
        Err("The ask box is part of the 0.2 preview".to_owned())
    }
}

/// The box was clicked (R-24): it takes the cursor, the sheet's keys let go (AC-10), and the
/// pill's panel becomes key without activating the app. Refused unless the sheet is open.
#[tauri::command(async)]
#[specta::specta]
pub fn sheet_ask_focus(app: AppHandle) -> Result<(), String> {
    preview_on(&app)?;
    crate::runtime::ask_take_cursor(&app)
}

/// Esc in the box, or the box let go (R-24): the keyboard goes back to the app that had it, and
/// the sheet takes its keys again.
#[tauri::command(async)]
#[specta::specta]
pub fn sheet_ask_release(app: AppHandle) {
    crate::runtime::ask_release(&app);
}

/// Text typed in the box and sent with ↵ (R-23): through the command router as if said after
/// the name. A command shows its card, which closes the sheet and gives the keyboard back; a
/// question or plain words go to Chat, continuing `thread` when the page shows one (R-20), and
/// its answer streams as `chat://progress`.
#[tauri::command(async)]
#[specta::specta]
pub async fn sheet_ask(
    app: AppHandle,
    thread: Option<i64>,
    text: String,
) -> Result<SheetAsked, String> {
    preview_on(&app)?;
    let text = text.trim();
    if text.is_empty() {
        return Err("Type a question or a command".to_owned());
    }
    match crate::voice_commands::typed(&app, text).await {
        crate::voice_commands::Typed::Card(step, card) => {
            crate::runtime::command_from_box(&app, *step, card);
            Ok(SheetAsked::Card)
        }
        crate::voice_commands::Typed::Chat => crate::chats::chat_ask(app, thread, text.to_owned())
            .await
            .map(|thread| SheetAsked::Thread { thread }),
        crate::voice_commands::Typed::Failed(message) => Err(message),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;

    #[derive(Default)]
    struct Pasted(Arc<Mutex<Vec<String>>>);

    impl Inserter for Pasted {
        async fn paste(&mut self, text: &str) -> Result<(), Error> {
            self.0.lock().unwrap().push(text.to_owned());
            Ok(())
        }
        async fn copy(&mut self, _text: &str) -> Result<(), Error> {
            Ok(())
        }
    }

    /// AC-9, R-23: a dictation while the box has the cursor lands in the box and is pasted
    /// nowhere else; without the cursor it is pasted into the app in front as before.
    #[tokio::test]
    async fn a_dictation_lands_in_the_box_only_while_it_has_the_cursor() {
        let pasted = Arc::new(Mutex::new(Vec::new()));
        let boxed = Arc::new(Mutex::new(Vec::<String>::new()));
        let cursor = Arc::new(std::sync::atomic::AtomicBool::new(true));
        let (into, has) = (boxed.clone(), cursor.clone());
        let mut inserter = AskBoxInserter::new(
            Pasted(pasted.clone()),
            Arc::new(move |text: &str| {
                let took = has.load(std::sync::atomic::Ordering::SeqCst);
                if took {
                    into.lock().unwrap().push(text.to_owned());
                }
                took
            }),
        );
        inserter.paste("when is the dentist").await.unwrap();
        assert_eq!(*boxed.lock().unwrap(), ["when is the dentist"]);
        assert!(pasted.lock().unwrap().is_empty());

        cursor.store(false, std::sync::atomic::Ordering::SeqCst);
        inserter.paste("hello there").await.unwrap();
        assert_eq!(*pasted.lock().unwrap(), ["hello there"]);
        assert_eq!(boxed.lock().unwrap().len(), 1);
    }

    /// AC-9: the page learns what an ask came to as a tagged value.
    #[test]
    fn an_ask_reaches_the_page_as_a_thread_or_a_card() {
        assert_eq!(
            serde_json::to_value(SheetAsked::Thread { thread: 7 }).unwrap(),
            serde_json::json!({"kind": "thread", "thread": 7})
        );
        assert_eq!(
            serde_json::to_value(SheetAsked::Card).unwrap(),
            serde_json::json!({"kind": "card"})
        );
    }
}
