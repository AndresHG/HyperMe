//! The quick sheet's ask box (spec 391, slice 4; R-23, R-24): one line to type to Hyper on every
//! tab. It takes the keyboard only when clicked or opened by the shortcut (R-6): the pill's panel
//! may become key only while the box has the cursor (`sheet_panel::box_may_take_cursor`), and the
//! app in front is never activated. Typed text is a question for Chat, and the router is not
//! called; only text that starts with the name ("Hyper, …"), checked as dictation checks it, goes
//! through the voice-command router (#617). A command shows its card from the sheet, with its
//! usual preview; a request for the agent (spec 922, R-6) opens a new thread there; a question, or
//! words after the name that come to no card, opens or continues
//! a thread on the Chat tab, without the name (issue 722). A dictation while the
//! box has the cursor puts its words in the box, and one while a draft's Edit form has it puts them
//! in the form ([`FieldInserter`], issue 561). Esc in the box, a command's
//! card or the sheet closing gives the keyboard back to the app that had it.

use std::sync::Arc;

use hyperme_core::traits::{Error, Inserter};

use crate::sheet_panel::Words;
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

/// The dictation's inserter, with the fields of the pill's panel in front of it: `to_field` says
/// where the words go (`sheet_panel::words_go`). Into the ask box or a draft's Edit form, they are
/// pasted nowhere; meant for a field that has gone, or for the app while a field holds the
/// keyboard, they are only copied; otherwise pasted as always (R-23, issue 561). `pasting` is on
/// from before that decision until the paste is over, so the panel cannot become key in between
/// and catch the ⌘V.
pub struct FieldInserter<I> {
    inner: I,
    to_field: ToField,
    field_has_keyboard: fn() -> bool,
    pasting: Arc<dyn Fn(bool) + Send + Sync>,
    panel_key: PanelKey,
    /// The last paste only copied ([`Inserter::only_copied`]).
    copied: bool,
}

/// Where a dictation's words go, given whether the pill's panel is key now
/// (`runtime::to_field`).
pub type ToField = Arc<dyn Fn(&str, bool) -> Words + Send + Sync>;

/// Asks whether a panel of HyperMe's is the key window now: `false` at once when no field of its
/// own can have made one key, otherwise the main thread's answer (a timeout counts as key).
pub type PanelKey = Arc<
    dyn Fn() -> std::pin::Pin<Box<dyn std::future::Future<Output = bool> + Send>> + Send + Sync,
>;

impl<I> FieldInserter<I> {
    pub fn new(
        inner: I,
        to_field: ToField,
        field_has_keyboard: fn() -> bool,
        pasting: Arc<dyn Fn(bool) + Send + Sync>,
        panel_key: PanelKey,
    ) -> Self {
        FieldInserter {
            inner,
            to_field,
            field_has_keyboard,
            pasting,
            panel_key,
            copied: false,
        }
    }
}

impl<I: Inserter + Send> Inserter for FieldInserter<I> {
    async fn paste(&mut self, text: &str) -> Result<(), Error> {
        (self.pasting)(true);
        let panel_key = (self.panel_key)().await;
        let words = (self.to_field)(text, panel_key);
        self.copied = words == Words::Clipboard;
        let result = match words {
            Words::Box | Words::Form => Ok(()),
            Words::Clipboard => self.inner.copy(text).await,
            Words::Paste => self.inner.paste(text).await,
        };
        (self.pasting)(false);
        result
    }

    async fn copy(&mut self, text: &str) -> Result<(), Error> {
        self.inner.copy(text).await
    }

    async fn copy_selection(&mut self, wait: std::time::Duration) -> Result<Option<String>, Error> {
        // While a field of the panel holds the keyboard the panel is key, so a copy would read
        // HyperMe's own page, not the app in front (review of PR 461, issue 561): there is no
        // selection to edit.
        if (self.field_has_keyboard)() {
            return Ok(None);
        }
        self.inner.copy_selection(wait).await
    }

    fn restore_clipboard(&mut self) {
        self.inner.restore_clipboard();
    }

    fn only_copied(&mut self) -> bool {
        std::mem::take(&mut self.copied)
    }
}

/// The box was clicked (R-24): it takes the cursor, the sheet's keys let go (AC-10), and the
/// pill's panel becomes key without activating the app. Refused unless the sheet is open.
#[tauri::command(async)]
#[specta::specta]
pub fn sheet_ask_focus(app: AppHandle) -> Result<(), String> {
    crate::runtime::ask_take_cursor(&app)
}

/// Esc in the box (`escape`), or the box let go (R-24): the keyboard goes back to the app that
/// had it, and the sheet takes its keys again.
#[tauri::command(async)]
#[specta::specta]
pub fn sheet_ask_release(app: AppHandle, escape: bool) {
    crate::runtime::ask_release(&app, escape);
}

/// A click on the box's microphone (R-16, R-23): starts a dictation into the box, the box taking
/// the cursor, or ends the one it started; `cancel` (Esc in the box) cancels a dictation into
/// the box. Returns whether a dictation started, so the page puts the cursor in the box only
/// then. Its words arrive as `ask-text` and are sent only on ↵.
#[tauri::command(async)]
#[specta::specta]
pub fn sheet_ask_dictate(app: AppHandle, cancel: bool) -> Result<bool, String> {
    crate::runtime::ask_mic(&app, cancel)
}

/// Text typed in the box and sent with ↵ (R-23). Plain text goes straight to Chat (#617, AC-4),
/// continuing `thread` when the page shows one (R-20), and its answer streams as
/// `chat://progress`. Text that starts with the name goes through the command router with the
/// name taken off (AC-5): a command shows its card, which closes the sheet and gives the keyboard
/// back. Words that come to no card (a question, no command, a router that failed or ran past
/// the deadline on words that name no action) are asked in Chat without the name, never shown as
/// an error (issue 722). A router that failed on words that name an action ("add …") shows a
/// card that says it was not done and why, and Chat never gets them: it cannot do it and might
/// say it did (issue 868, `voice_commands::typed`).
#[tauri::command(async)]
#[specta::specta]
pub async fn sheet_ask(
    app: AppHandle,
    thread: Option<i64>,
    text: String,
) -> Result<SheetAsked, String> {
    crate::runtime::asked_now(&app);
    sheet_ask_in(&app, &app, thread, &text).await
}

/// What [`sheet_ask`] does in the app besides the router: the day card, a command's card, a
/// question in Chat. Behind a trait so a test drives `sheet_ask`'s own wiring (verifier of
/// PR 913: three mutations of it passed every test).
pub(crate) trait BoxApp {
    /// Its ↵ was typed into the box, not the app in front: a card's keys start held
    /// (`hyperme_platform::card_keys::forget_typing`, review of PR 461).
    fn forget_typing(&self);
    /// Shows the day card in the sheet's place and keeps it in Chat (spec 271, R-6).
    async fn answer_day(&self, words: &str) -> Result<(), String>;
    /// A command's card takes the sheet's place (R-53).
    fn command(
        &self,
        step: Box<crate::voice_commands::Step>,
        card: Option<crate::pill::CommandView>,
    );
    /// Asks `words` in Chat, continuing `thread` when given.
    async fn chat(&self, thread: Option<i64>, words: &str) -> Result<SheetAsked, String>;
    /// Gives `words` to the agent (spec 922, R-2, R-6), continuing `thread` when it is the
    /// agent's, else in a new one of its own.
    async fn work_it_out(&self, thread: Option<i64>, words: &str) -> Result<SheetAsked, String>;
}

impl BoxApp for AppHandle {
    fn forget_typing(&self) {
        hyperme_platform::card_keys::forget_typing();
    }
    async fn answer_day(&self, words: &str) -> Result<(), String> {
        let door = crate::door::DOOR.enter().await;
        crate::chats::answer_day(self, &door, words, None)
            .await
            .map(|_| ())
    }
    fn command(
        &self,
        step: Box<crate::voice_commands::Step>,
        card: Option<crate::pill::CommandView>,
    ) {
        crate::runtime::command_from_box(self, *step, card);
    }
    async fn chat(&self, thread: Option<i64>, words: &str) -> Result<SheetAsked, String> {
        crate::chats::ask(self, thread, words)
            .await
            .map(|thread| SheetAsked::Thread { thread })
    }
    async fn work_it_out(&self, thread: Option<i64>, words: &str) -> Result<SheetAsked, String> {
        crate::chats::work_it_out(self, thread, words)
            .await
            .map(|thread| SheetAsked::Thread { thread })
    }
}

/// [`sheet_ask`] with the router reached through `host` and the app through `app`: a day
/// question (by `host`'s config) gets the day card, anything else goes [`box_ask`]'s way.
async fn sheet_ask_in<H: crate::voice_commands::CommandHost, A: BoxApp>(
    host: &H,
    app: &A,
    thread: Option<i64>,
    text: &str,
) -> Result<SheetAsked, String> {
    let text = text.trim();
    if text.is_empty() {
        return Err("Type a question or a command".to_owned());
    }
    let rows = host
        .config()
        .ok()
        .map(|config| hyperme_core::commands::day::DayRows::new(&config.commands.day));
    box_ask(
        host,
        text,
        |words| {
            rows.as_ref()
                .is_some_and(|rows| day_answer_for(rows, words))
        },
        async |words: String| {
            // The day card takes the sheet's place, as a command's card does.
            app.forget_typing();
            app.answer_day(&words).await.map(|()| SheetAsked::Card)
        },
        |step, card| app.command(step, card),
        async |words: String| app.work_it_out(thread, &words).await,
        async |words: String| app.chat(thread, &words).await,
    )
    .await
}

/// Whether typed `words` (the name taken off) get the day answer (issue 902; spec 271, R-6): a
/// day question, whatever thread the Chat tab shows. The box sends that thread whenever the
/// sheet is on the Chat tab, and it reopens there after any ask, so a thread there is no sign of
/// a conversation (second review of PR 913). A day question is a whole fixed question, never a
/// follow-up's words ("and tomorrow?" is not one).
fn day_answer_for(rows: &hyperme_core::commands::day::DayRows, words: &str) -> bool {
    rows.is_day_question(words)
}

/// [`sheet_ask`]'s way for `text`, the router reached through `host` (verifier of PR 872: a test
/// drives it): a card the router's answer comes to is shown by `show`, and the words that come
/// to none are asked by `chat` ([`ask_with`]), or by `agent` when the router gave them to it.
async fn box_ask<H: crate::voice_commands::CommandHost>(
    host: &H,
    text: &str,
    is_day: impl FnOnce(&str) -> bool,
    day: impl AsyncFnOnce(String) -> Result<SheetAsked, String>,
    show: impl FnOnce(Box<crate::voice_commands::Step>, Option<crate::pill::CommandView>),
    agent: impl AsyncFnOnce(String) -> Result<SheetAsked, String>,
    chat: impl AsyncFnOnce(String) -> Result<SheetAsked, String>,
) -> Result<SheetAsked, String> {
    let command = async move |words: String| {
        let typed = crate::voice_commands::typed(host, &words).await;
        if matches!(typed, crate::voice_commands::Typed::WorkItOut) {
            return Some(agent(words).await);
        }
        let (step, card) = card_of(typed)?;
        show(step, card);
        Some(Ok(SheetAsked::Card))
    };
    ask_with(text, is_day, day, command, chat).await
}

/// The card the router's answer for the box shows, if any: words it reads as a question, and a
/// router that failed or ran past the deadline on words that name no action, show none, and Chat
/// answers them (issue 722, AC-1). The failure is in the command's trace
/// (`voice_commands::typed_end`). One on words that name an action comes as its "Not done"
/// card (issue 868).
fn card_of(
    typed: crate::voice_commands::Typed,
) -> Option<(
    Box<crate::voice_commands::Step>,
    Option<crate::pill::CommandView>,
)> {
    use crate::voice_commands::Typed;
    match typed {
        Typed::Card(step, card) => Some((step, card.map(|view| *view))),
        Typed::Chat | Typed::WorkItOut | Typed::Failed(_) => None,
    }
}

/// Where typed text goes (#617): to `command` with the words after the name when it starts with
/// the name ("Hyper" or "HyperMe", issue 722), by the router's own name check (greetings, any
/// case, the separators after it), else to `chat` as typed, and the router is not called (AC-4,
/// AC-5). When `command` takes them nowhere (`None`), the words after the name go to `chat`, once
/// (issue 722, AC-1, AC-3). The dictionary's misheard forms are not looked for: they come from
/// speech, and a dictation into the box has had them turned into the name already. The router's
/// near forms ("Kyper, …", issue 1021) do count, only before a pause mark or after a greeting, as
/// in a dictation. The name alone, with
/// nothing after it, is a question for Chat. Before either, words that `is_day` reads as a day
/// question go to `day`, with the name taken off (issue 902).
async fn ask_with(
    text: &str,
    is_day: impl FnOnce(&str) -> bool,
    day: impl AsyncFnOnce(String) -> Result<SheetAsked, String>,
    command: impl AsyncFnOnce(String) -> Option<Result<SheetAsked, String>>,
    chat: impl AsyncFnOnce(String) -> Result<SheetAsked, String>,
) -> Result<SheetAsked, String> {
    use hyperme_core::commands::route::{Route, route};
    let (words, named) = match route(text, false, false) {
        Route::Command { text: words } => (words, true),
        Route::Dictation | Route::Edit { .. } => (text.to_owned(), false),
    };
    // A day question gets the day answer before the router or Chat is asked (issue 902).
    if is_day(&words) {
        return day(words).await;
    }
    if !named {
        return chat(words).await;
    }
    match command(words.clone()).await {
        Some(asked) => asked,
        None => chat(words).await,
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;

    /// Issue 868, AC-1 to AC-3 (verifier of PR 872), through the box's own way: with the
    /// Commands model's key missing, action words typed after the name show the card that says
    /// so, and Chat never gets them; a question typed after the name still goes to Chat
    /// (issue 722).
    #[tokio::test]
    async fn issue868_typed_action_words_with_a_failed_router_show_a_card_and_no_chat() {
        use crate::voice_commands::{no_commands_model, stand_in};
        let host = stand_in::Host::new(Err(no_commands_model(
            hyperme_core::traits::ErrorKind::Auth,
        )));
        let shown = Mutex::new(Vec::new());
        let asked = Mutex::new(Vec::new());
        let ask = async |text: &str| {
            box_ask(
                &host,
                text,
                |_| false,
                async |_| unreachable!("not a day question"),
                |_, card| shown.lock().unwrap().push(card.map(|c| (c.title, c.lines))),
                async |_| unreachable!("the door is closed"),
                async |words: String| {
                    asked.lock().unwrap().push(words);
                    Ok(SheetAsked::Thread { thread: 1 })
                },
            )
            .await
        };
        assert_eq!(
            ask("Hyper, add buy oat milk to my list").await,
            Ok(SheetAsked::Card)
        );
        assert!(asked.lock().unwrap().is_empty());
        let shown_now = shown.lock().unwrap().clone();
        let [Some((title, lines))] = shown_now.as_slice() else {
            panic!("{shown_now:?}");
        };
        assert_eq!(title, "Commands have no key");
        // Its row: the command ended failed (review J).
        let ended: Vec<_> = host.ended.lock().unwrap().iter().map(|e| e.0).collect();
        assert_eq!(ended, [crate::voice_commands::End::Failed]);
        assert!(lines.contains(&"Add one in Settings → AI models → Voice commands".to_owned()));
        assert_eq!(
            ask("Hyper, what is due today?").await,
            Ok(SheetAsked::Thread { thread: 1 })
        );
        assert_eq!(*asked.lock().unwrap(), ["what is due today?"]);
        assert_eq!(shown.lock().unwrap().len(), 1);
        // A question goes to Chat with no row (issue 722).
        assert_eq!(host.ended.lock().unwrap().len(), 1);
    }

    fn not_key() -> PanelKey {
        Arc::new(|| Box::pin(async { false }))
    }

    #[derive(Default)]
    struct Pasted(Arc<Mutex<Vec<String>>>);

    impl Inserter for Pasted {
        async fn paste(&mut self, text: &str) -> Result<(), Error> {
            self.0.lock().unwrap().push(format!("pasted {text}"));
            Ok(())
        }
        async fn copy(&mut self, text: &str) -> Result<(), Error> {
            self.0.lock().unwrap().push(format!("copied {text}"));
            Ok(())
        }
    }

    /// AC-9, R-23 (review of PR 461): words for the box are pasted nowhere; meant for a box
    /// that has gone they are only copied; otherwise pasted as before.
    #[tokio::test]
    async fn a_dictation_lands_in_the_box_and_never_in_another_app() {
        let done = Arc::new(Mutex::new(Vec::new()));
        let go = Arc::new(Mutex::new(Words::Box));
        let next = go.clone();
        let mut inserter = FieldInserter::new(
            Pasted(done.clone()),
            Arc::new(move |_: &str, _| *next.lock().unwrap()),
            || false,
            Arc::new(|_| {}),
            not_key(),
        );
        inserter.paste("when is the dentist").await.unwrap();
        assert!(done.lock().unwrap().is_empty());
        // Issue 561, AC-2: words for the draft's Edit form are pasted nowhere either.
        *go.lock().unwrap() = Words::Form;
        inserter.paste("see you at noon").await.unwrap();
        assert!(done.lock().unwrap().is_empty());
        *go.lock().unwrap() = Words::Clipboard;
        inserter.paste("call the bank").await.unwrap();
        // Issue 561, AC-12: only copied, so the dictation ends as copied, once.
        assert!(inserter.only_copied());
        assert!(!inserter.only_copied());
        *go.lock().unwrap() = Words::Paste;
        inserter.paste("hello there").await.unwrap();
        assert_eq!(
            *done.lock().unwrap(),
            ["copied call the bank", "pasted hello there"]
        );
    }

    /// Issue 561, AC-12: the paste guard is on from before the decision until the paste is over,
    /// so the panel cannot become key between the check and the ⌘V.
    #[tokio::test]
    async fn the_paste_guard_spans_the_decision_and_the_paste() {
        let log = Arc::new(Mutex::new(Vec::new()));
        let (decide, guard) = (log.clone(), log.clone());
        let mut inserter = FieldInserter::new(
            Pasted(log.clone()),
            Arc::new(move |_: &str, _| {
                decide.lock().unwrap().push("decide".to_owned());
                Words::Paste
            }),
            || false,
            Arc::new(move |on| guard.lock().unwrap().push(format!("guard {on}"))),
            not_key(),
        );
        inserter.paste("hello").await.unwrap();
        assert_eq!(
            *log.lock().unwrap(),
            ["guard true", "decide", "pasted hello", "guard false"]
        );
    }

    struct Selected;

    impl Inserter for Selected {
        async fn paste(&mut self, _text: &str) -> Result<(), Error> {
            Ok(())
        }
        async fn copy(&mut self, _text: &str) -> Result<(), Error> {
            Ok(())
        }
        async fn copy_selection(
            &mut self,
            _wait: std::time::Duration,
        ) -> Result<Option<String>, Error> {
            Ok(Some("the selection".to_owned()))
        }
    }

    /// Review of PR 461, issue 561 AC-10: while a field of the panel (the box, a draft's Edit form)
    /// holds the keyboard HyperMe's panel is key, so no selection is copied (it would be the
    /// page's own); without one the app in front's selection is read.
    #[tokio::test]
    async fn no_selection_is_copied_while_the_box_has_the_cursor() {
        let wait = std::time::Duration::from_millis(1);
        let mut boxed = FieldInserter::new(
            Selected,
            Arc::new(|_: &str, _| Words::Paste),
            || true,
            Arc::new(|_| {}),
            not_key(),
        );
        assert_eq!(boxed.copy_selection(wait).await.unwrap(), None);
        let mut free = FieldInserter::new(
            Selected,
            Arc::new(|_: &str, _| Words::Paste),
            || false,
            Arc::new(|_| {}),
            not_key(),
        );
        assert_eq!(
            free.copy_selection(wait).await.unwrap().as_deref(),
            Some("the selection")
        );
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

    /// Where a typed ask went in a test: Chat with these words, or the router with these.
    #[derive(Debug, PartialEq)]
    enum Went {
        Chat(String),
        Router(String),
        /// The day answer (issue 902).
        Day(String),
    }

    /// Sends `text` with a fake router that gives `routed` (a card, or `None`: no command, a
    /// question, a failure or the deadline), and returns where it went and what the page got.
    async fn sent_to(text: &str, routed: Option<SheetAsked>) -> (Vec<Went>, SheetAsked) {
        let went = Mutex::new(Vec::new());
        let asked = ask_with(
            text,
            |_| false,
            async |_| unreachable!("not a day question"),
            async |words| {
                went.lock().unwrap().push(Went::Router(words));
                routed.map(Ok)
            },
            async |words| {
                went.lock().unwrap().push(Went::Chat(words));
                Ok(SheetAsked::Thread { thread: 1 })
            },
        )
        .await;
        (went.into_inner().unwrap(), asked.expect(text))
    }

    async fn sent(text: &str) -> Vec<Went> {
        sent_to(text, Some(SheetAsked::Card)).await.0
    }

    /// #617, AC-4: text that does not start with the name goes straight to Chat as typed, and
    /// the router is never called, however much it reads like a command.
    #[tokio::test]
    async fn plain_typed_text_goes_to_chat_without_the_router() {
        for text in [
            "what is due today?",
            "remind me to call the bank tomorrow",
            "create a ticket for this in GitHub",
            "¿Qué tengo pendiente?",
            "I told them Hyper is our app",
            "Hyper's settings are open",
            "hyperlink this to the doc",
            "Hyper",
            "Hey Hyper.",
            "HyperMe",
        ] {
            assert_eq!(sent(text).await, [Went::Chat(text.to_owned())], "{text:?}");
        }
    }

    /// #617, AC-5; issue 722, AC-2: text that starts with the name, as dictation accepts it (a
    /// greeting before it, any case, a comma or none, "Hyper" or "HyperMe"), goes to the router
    /// with the name taken off, and a command's card is all that happens.
    #[tokio::test]
    async fn typed_text_after_the_name_goes_to_the_router_without_it() {
        for (text, words) in [
            (
                "Hyper, remind me to call the bank",
                "remind me to call the bank",
            ),
            ("hyper add milk", "add milk"),
            (
                "HYPER: create a ticket for this",
                "create a ticket for this",
            ),
            ("hey hyper, add milk", "add milk"),
            ("Hey Hyper add milk", "add milk"),
            ("Oye Hyper, apunta leche", "apunta leche"),
            ("Hyper, please add milk", "add milk"),
            ("Hyper, what is due today?", "what is due today?"),
            ("HyperMe, add milk", "add milk"),
            ("Hey HyperMe, add milk", "add milk"),
        ] {
            assert_eq!(
                sent(text).await,
                [Went::Router(words.to_owned())],
                "{text:?}"
            );
        }
    }

    /// Issue 722, AC-1 and AC-3: after the name, words that come to no card (no command, a
    /// question, a router that failed or ran past the deadline) are asked in Chat once, with the
    /// name taken off, and the page gets the thread, never an error.
    #[tokio::test]
    async fn issue722_words_after_the_name_with_no_card_are_asked_in_chat_without_the_name() {
        for (text, words) in [
            ("Hi Hyper, can you explain X?", "can you explain X?"),
            ("HyperMe, what is due today?", "what is due today?"),
            ("Hyper: ¿qué tengo pendiente?", "¿qué tengo pendiente?"),
        ] {
            let (went, asked) = sent_to(text, None).await;
            assert_eq!(
                went,
                [Went::Router(words.to_owned()), Went::Chat(words.to_owned())],
                "{text:?}"
            );
            assert_eq!(asked, SheetAsked::Thread { thread: 1 }, "{text:?}");
        }
    }

    /// Issue 722, AC-1: a router that failed or ran past the deadline shows no card and no
    /// error in the box, as words it reads as a question do: Chat answers them.
    #[test]
    fn issue722_a_failed_or_late_router_shows_no_card() {
        use crate::voice_commands::Typed;
        assert!(card_of(Typed::Failed("Took too long".into())).is_none());
        assert!(card_of(Typed::Failed("Groq: offline".into())).is_none());
        assert!(card_of(Typed::Chat).is_none());
    }

    /// Where typed text went with the default config's day rows: the
    /// day answer, the router or Chat, each with the words it got.
    async fn sent_with_day(text: &str) -> Vec<Went> {
        let config = hyperme_core::config::Config::parse(
            hyperme_core::config::DEFAULT_CONFIG,
            std::path::Path::new("config.toml"),
        )
        .unwrap();
        let rows = hyperme_core::commands::day::DayRows::new(&config.commands.day);
        let went = Mutex::new(Vec::new());
        ask_with(
            text,
            |words| day_answer_for(&rows, words),
            async |words| {
                went.lock().unwrap().push(Went::Day(words));
                Ok(SheetAsked::Card)
            },
            async |words| {
                went.lock().unwrap().push(Went::Router(words));
                None
            },
            async |words| {
                went.lock().unwrap().push(Went::Chat(words));
                Ok(SheetAsked::Thread { thread: 1 })
            },
        )
        .await
        .expect(text);
        went.into_inner().unwrap()
    }

    /// Issue 902, AC-1 (spec 271 R-6): a day question typed in the box, with the name or
    /// without, in English or Spanish, with a straight or a typographic apostrophe, gets the
    /// day answer, as a spoken one does, and neither the router nor Chat is asked.
    #[tokio::test]
    async fn issue902_a_typed_day_question_gets_the_day_answer() {
        for (text, words) in [
            ("Hyper, what's on today?", "what's on today?"),
            ("what's on today?", "what's on today?"),
            ("what is on today?", "what is on today?"),
            ("Hyper, what is on today?", "what is on today?"),
            ("What’s on today?", "What’s on today?"),
            ("HyperMe: what's my day?", "what's my day?"),
            ("¿Qué tengo hoy?", "¿Qué tengo hoy?"),
            ("Hyper, qué hay hoy", "qué hay hoy"),
        ] {
            assert_eq!(
                sent_with_day(text).await,
                [Went::Day(words.to_owned())],
                "{text:?}"
            );
        }
    }

    /// Issue 902, AC-1: other words keep their way. Whatever thread the Chat tab shows, the day
    /// question still gets the day answer: `sheet_ask` decides with `day_answer_for`, which
    /// takes no thread (second review of PR 913: the sheet reopens on Chat after any ask).
    #[tokio::test]
    async fn issue902_other_words_keep_their_way() {
        assert_eq!(
            sent_with_day("what is due today?").await,
            [Went::Chat("what is due today?".to_owned())]
        );
        assert_eq!(
            sent_with_day("Hyper, what's on tomorrow?").await,
            [
                Went::Router("what's on tomorrow?".to_owned()),
                Went::Chat("what's on tomorrow?".to_owned())
            ]
        );
        assert_eq!(
            sent_with_day("remind me what's on today").await,
            [Went::Chat("remind me what's on today".to_owned())]
        );
    }

    /// The app behind the box in a test: what `sheet_ask` did, in order.
    #[derive(Default)]
    struct FakeApp(Mutex<Vec<String>>);

    impl BoxApp for FakeApp {
        fn forget_typing(&self) {
            self.0.lock().unwrap().push("forget typing".to_owned());
        }
        async fn answer_day(&self, words: &str) -> Result<(), String> {
            self.0.lock().unwrap().push(format!("day: {words}"));
            Ok(())
        }
        fn command(
            &self,
            _step: Box<crate::voice_commands::Step>,
            card: Option<crate::pill::CommandView>,
        ) {
            let title = card.map(|c| c.title).unwrap_or_default();
            self.0.lock().unwrap().push(format!("card: {title}"));
        }
        async fn chat(&self, thread: Option<i64>, words: &str) -> Result<SheetAsked, String> {
            self.0
                .lock()
                .unwrap()
                .push(format!("chat {thread:?}: {words}"));
            Ok(SheetAsked::Thread { thread: 1 })
        }
        async fn work_it_out(
            &self,
            thread: Option<i64>,
            words: &str,
        ) -> Result<SheetAsked, String> {
            self.0
                .lock()
                .unwrap()
                .push(format!("agent {thread:?}: {words}"));
            Ok(SheetAsked::Thread { thread: 2 })
        }
    }

    /// Issue 902, AC-1, through `sheet_ask`'s own wiring (verifier of PR 913): with the day
    /// rows of the host's config, a typed day question, whatever thread the Chat tab shows,
    /// lets the card keys forget the typing and then shows the day card, and neither the router
    /// nor Chat is asked; other words still go to Chat with the thread, or to the router.
    #[tokio::test]
    async fn issue902_sheet_ask_wires_the_day_answer() {
        use crate::voice_commands::{no_commands_model, stand_in};
        let host = stand_in::Host::new(Err(no_commands_model(
            hyperme_core::traits::ErrorKind::Auth,
        )));
        let asked = async |thread: Option<i64>, text: &str| {
            let app = FakeApp::default();
            let asked = sheet_ask_in(&host, &app, thread, text).await;
            (asked, app.0.into_inner().unwrap())
        };
        for thread in [None, Some(3)] {
            assert_eq!(
                asked(thread, "  Hyper, what's on today?  ").await,
                (
                    Ok(SheetAsked::Card),
                    vec![
                        "forget typing".to_owned(),
                        "day: what's on today?".to_owned()
                    ]
                ),
                "{thread:?}"
            );
        }
        assert_eq!(
            asked(Some(3), "what is due today?").await,
            (
                Ok(SheetAsked::Thread { thread: 1 }),
                vec!["chat Some(3): what is due today?".to_owned()]
            )
        );
        // Action words with no key for commands: the router's card, never the day answer.
        let (result, did) = asked(None, "Hyper, add buy oat milk to my list").await;
        assert_eq!(result, Ok(SheetAsked::Card));
        assert_eq!(did, ["card: Commands have no key"]);
        assert_eq!(
            asked(None, "   ").await,
            (Err("Type a question or a command".to_owned()), Vec::new())
        );
    }

    /// Spec 922 R-2 (review of PR 1413): a request typed after the name that the router gives to
    /// the agent goes to it with the thread the Chat tab shows, and never to Chat; with the
    /// switch off, the same words and the same model never reach it.
    #[tokio::test]
    async fn spec922_a_typed_request_goes_to_the_agent_with_its_thread() {
        use crate::voice_commands::stand_in;
        const ASKED: &str = "Hyper, find my last lunch with Alex";
        let mut host = stand_in::Host::giving_to_the_agent();
        let app = FakeApp::default();
        assert_eq!(
            sheet_ask_in(&host, &app, Some(3), ASKED).await,
            Ok(SheetAsked::Thread { thread: 2 })
        );
        assert_eq!(
            app.0.into_inner().unwrap(),
            ["agent Some(3): find my last lunch with Alex"]
        );

        host.config = std::sync::Arc::new(stand_in::with_agent(false));
        let app = FakeApp::default();
        let _ = sheet_ask_in(&host, &app, Some(3), ASKED).await;
        let did = app.0.into_inner().unwrap();
        assert!(!did.iter().any(|d| d.starts_with("agent")), "{did:?}");
    }
}
