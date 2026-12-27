//! The approval card (specs/166-gmail-approvals, slice 3): when a connector server asks the user
//! to approve a call, the card shows its question, its message as safe text and one key per
//! choice, in the Settings window (the setup sheet's check and Review on the account page). The
//! user's choice goes back to the waiting call; Esc, closing it or 5 minutes send nothing
//! (R-9, R-10, R-11, R-13).
//!
//! The ask lives only in memory, for as long as the card is open (R-20).

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{LazyLock, Mutex};
use std::time::Duration;

use hyperme_core::approval::{
    Approval, ApprovalAsk, ApprovalFuture, Approver, Span, default_choice, spans,
};
use serde::Serialize;
use tauri::AppHandle;
use tauri_specta::Event as _;

use crate::events::{ConnectorApproval, ConnectorApprovalClosed};
use tokio::sync::oneshot;

/// How long a card waits for the user (R-9).
pub const WAIT: Duration = Duration::from_secs(5 * 60);

/// One choice as the card draws it.
#[derive(Debug, Clone, Serialize, PartialEq, Eq, specta::Type)]
pub struct ChoiceView {
    pub value: String,
    pub label: String,
    pub deny: bool,
}

/// What the card shows (R-10). Its `Debug` leaves out the title and message (R-20).
#[derive(Clone, Serialize, PartialEq, Eq, specta::Type)]
#[serde(rename = "ApprovalCard")]
pub struct CardView {
    pub id: u64,
    /// "Google · personal · Mail"
    pub who: String,
    pub title: String,
    pub message: Vec<Span>,
    pub choices: Vec<ChoiceView>,
    /// The choice ↵ picks (A-1).
    pub default: Option<usize>,
    /// "Background updates need an Always allow choice." for a read pull (R-14).
    pub note: Option<String>,
}

impl std::fmt::Debug for CardView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CardView")
            .field("id", &self.id)
            .field("who", &self.who)
            .field("choices", &self.choices)
            .finish_non_exhaustive()
    }
}

/// The card for `ask`. `read` is true for a read pull, which picks the broadest "Always
/// allow" for ↵ and says background updates need one (A-1, R-14).
pub fn card_view(id: u64, ask: &ApprovalAsk, who: &str, read: bool) -> CardView {
    CardView {
        id,
        who: who.to_owned(),
        title: ask.title.clone(),
        message: spans(&ask.message),
        choices: ask
            .choices
            .iter()
            .map(|c| ChoiceView {
                value: c.value.clone(),
                label: c.label.clone(),
                deny: c.is_deny(),
            })
            .collect(),
        default: default_choice(&ask.choices, read),
        note: read.then(|| "Background updates need an Always allow choice.".to_owned()),
    }
}

/// The cards waiting for an answer. Kept apart from Tauri so it can be tested.
#[derive(Default)]
pub struct Pending {
    next: AtomicU64,
    waiting: Mutex<HashMap<u64, oneshot::Sender<Option<String>>>>,
    /// The card waiting for an answer, for a page that starts listening after it was shown
    /// (issue 978). Kept only while it waits (R-20).
    shown: Mutex<Option<CardView>>,
    /// One card at a time: a second ask waits until the first is answered, so no card is ever
    /// replaced on screen and left waiting unseen.
    one: tokio::sync::Mutex<()>,
}

impl Pending {
    /// Shows a card through `show` and waits up to `wait` for [`Pending::answer`]; on timeout
    /// it calls `close` and answers nothing.
    pub async fn ask(
        &self,
        view: impl FnOnce(u64) -> CardView,
        wait: Duration,
        show: impl FnOnce(&CardView),
        close: impl FnOnce(u64),
    ) -> Approval {
        let _one = self.one.lock().await;
        let id = self.next.fetch_add(1, Ordering::Relaxed) + 1;
        let (sender, receiver) = oneshot::channel();
        self.lock().insert(id, sender);
        // However the ask ends, its answer, a timeout or its task dropped, the card waits no
        // more (R-20; review of PR 1003).
        let _asked = Asked { pending: self, id };
        let view = view(id);
        *self.shown() = Some(view.clone());
        show(&view);
        match tokio::time::timeout(wait, receiver).await {
            Ok(Ok(Some(value))) => Approval::Choice(value),
            Ok(_) => Approval::NoAnswer,
            Err(_) => {
                // Gone before the page is told, so a page that loads now does not find it.
                self.lock().remove(&id);
                self.forget(id);
                close(id);
                Approval::NoAnswer
            }
        }
    }

    /// The card waiting for an answer, if one is: what a page that loaded after it was shown
    /// draws (issue 978).
    pub fn waiting(&self) -> Option<CardView> {
        self.shown().clone()
    }

    /// Card `id` waits no more.
    fn forget(&self, id: u64) {
        let mut shown = self.shown();
        if shown.as_ref().is_some_and(|view| view.id == id) {
            *shown = None;
        }
    }

    /// The user's answer to card `id`: a choice's value, or nothing (Esc). False when the card
    /// is no longer waiting.
    pub fn answer(&self, id: u64, value: Option<String>) -> bool {
        self.forget(id);
        match self.lock().remove(&id) {
            Some(sender) => sender.send(value).is_ok(),
            None => false,
        }
    }

    /// Answers nothing to every waiting card, as when the window that shows them closes.
    pub fn cancel_all(&self) {
        *self.shown() = None;
        for (_, sender) in self.lock().drain() {
            let _ = sender.send(None);
        }
    }

    fn shown(&self) -> std::sync::MutexGuard<'_, Option<CardView>> {
        self.shown.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<u64, oneshot::Sender<Option<String>>>> {
        self.waiting.lock().unwrap_or_else(|p| p.into_inner())
    }
}

/// One ask's card in [`Pending`]: dropped, it takes the card and its waiting answer with it.
struct Asked<'a> {
    pending: &'a Pending,
    id: u64,
}

impl Drop for Asked<'_> {
    fn drop(&mut self) {
        self.pending.lock().remove(&self.id);
        self.pending.forget(self.id);
    }
}

static PENDING: LazyLock<Pending> = LazyLock::new(Pending::default);

/// The Settings window closed: its cards can no longer be answered, so they answer nothing.
pub fn window_closed() {
    PENDING.cancel_all();
}

/// The interactive approver: the card in the Settings window (R-6).
pub struct UiApprover {
    pub app: AppHandle,
    /// "Google · personal"
    pub who: String,
    /// The server's words, "Mail".
    pub what: String,
    /// A read pull (A-1, R-14).
    pub read: bool,
}

impl Approver for UiApprover {
    fn answer(&self, ask: ApprovalAsk) -> ApprovalFuture<'_> {
        Box::pin(async move {
            // Nobody can see a card without the Settings sheet: answer nothing at once.
            if !crate::settings::is_open() {
                return Approval::NoAnswer;
            }
            let who = format!("{} · {}", self.who, self.what);
            PENDING
                .ask(
                    |id| card_view(id, &ask, &who, self.read),
                    WAIT,
                    |view| {
                        // Reaches the page only if it listens now; one loading picks the card up
                        // from `connectors_approval_waiting` (issue 978).
                        let _ =
                            ConnectorApproval(view.clone()).emit_to(&self.app, crate::home::HOME);
                    },
                    |id| {
                        let _ = ConnectorApprovalClosed(id).emit_to(&self.app, crate::home::HOME);
                    },
                )
                .await
        })
    }
}

/// The card waiting for an answer, for the Connectors page as it loads (issue 978): the Settings
/// sheet says it is open before its code has loaded, so a card shown then reached no page.
#[tauri::command(async)]
#[specta::specta]
pub fn connectors_approval_waiting() -> Option<CardView> {
    PENDING.waiting()
}

/// The card's answer: a choice's value, or nothing for Esc (R-13).
#[tauri::command]
#[specta::specta]
pub fn connectors_answer(id: u64, value: Option<String>) -> bool {
    PENDING.answer(id, value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use hyperme_core::approval::Choice;

    fn ask() -> ApprovalAsk {
        ApprovalAsk {
            account: "google:personal".into(),
            server: "gmail".into(),
            tool: "search_threads".into(),
            title: "Allow HyperMe to use search_threads?".into(),
            message: "Read **3 threads**.".into(),
            choices: ["ALLOW_ONCE", "ALLOW_TOOL_ALWAYS", "DENY_ONCE"]
                .iter()
                .zip(["Allow once", "Always allow this tool", "Don't allow"])
                .map(|(v, l)| Choice {
                    value: (*v).into(),
                    label: l.into(),
                })
                .collect(),
        }
    }

    /// AC-16, R-10, R-14: the card lists the server's choices in order with their labels,
    /// marks the deny, and ↵ picks "Always allow this tool" for a read pull.
    #[test]
    fn the_card_shows_the_choices_and_the_default() {
        let view = card_view(7, &ask(), "Google · personal · Mail", true);
        let labels: Vec<&str> = view.choices.iter().map(|c| c.label.as_str()).collect();
        assert_eq!(
            labels,
            ["Allow once", "Always allow this tool", "Don't allow"]
        );
        assert_eq!(view.default, Some(1));
        assert!(view.choices[2].deny);
        assert_eq!(view.message[1], Span::Bold("3 threads".into()));
        assert!(view.note.is_some());
        assert_eq!(card_view(7, &ask(), "x", false).default, Some(0));
    }

    /// AC-2 (app part): a choice made on the card reaches the waiting call.
    #[tokio::test]
    async fn an_answer_reaches_the_waiting_call() {
        let pending = Arc::new(Pending::default());
        let shown = Arc::new(Mutex::new(None));
        let call = {
            let (pending, shown) = (pending.clone(), shown.clone());
            tokio::spawn(async move {
                pending
                    .ask(
                        |id| card_view(id, &ask(), "w", true),
                        WAIT,
                        |view| *shown.lock().unwrap() = Some(view.id),
                        |_| {},
                    )
                    .await
            })
        };
        let id = loop {
            if let Some(id) = *shown.lock().unwrap() {
                break id;
            }
            tokio::task::yield_now().await;
        };
        assert!(pending.answer(id, Some("ALLOW_TOOL_ALWAYS".into())));
        assert_eq!(
            call.await.unwrap(),
            Approval::Choice("ALLOW_TOOL_ALWAYS".into())
        );
        assert!(!pending.answer(id, None), "answered once");
    }

    /// Issue 978 AC-1: a card shown before the Settings page listened (the sheet reports itself
    /// open before its code has loaded) is still there for the page to ask for once it does, and
    /// its choice reaches the waiting call; once answered, nothing waits. Before the fix the
    /// emit was the only way to the page, so Save on a Draft showed no Gmail card.
    #[tokio::test]
    async fn issue978_ac1_a_card_shown_before_the_page_listened_is_still_there() {
        let pending = Arc::new(Pending::default());
        assert!(pending.waiting().is_none(), "nothing waits yet");
        let call = {
            let pending = pending.clone();
            tokio::spawn(async move {
                pending
                    // Nobody listens: the event is lost.
                    .ask(|id| card_view(id, &ask(), "w", false), WAIT, |_| {}, |_| {})
                    .await
            })
        };
        let mut tries = 0;
        let view = loop {
            if let Some(view) = pending.waiting() {
                break view;
            }
            tries += 1;
            assert!(tries < 10_000, "no card waits");
            tokio::task::yield_now().await;
        };
        assert_eq!(view.who, "w");
        assert_eq!(view.choices.len(), 3, "with the server's choices");
        assert!(pending.answer(view.id, Some("ALLOW_ONCE".into())));
        assert_eq!(call.await.unwrap(), Approval::Choice("ALLOW_ONCE".into()));
        assert!(
            pending.waiting().is_none(),
            "an answered card is gone (R-20)"
        );
    }

    /// Issue 978 AC-2 (R-9, R-20): a card closed by a timeout or by the window closing is not
    /// handed to a page that asks later.
    #[tokio::test(start_paused = true)]
    async fn issue978_ac2_a_closed_card_is_not_shown_again() {
        let pending = Arc::new(Pending::default());
        let timed_out = {
            let pending = pending.clone();
            tokio::spawn(async move {
                pending
                    .ask(|id| card_view(id, &ask(), "w", false), WAIT, |_| {}, |_| {})
                    .await
            })
        };
        tokio::time::sleep(WAIT + Duration::from_secs(1)).await;
        assert_eq!(timed_out.await.unwrap(), Approval::NoAnswer);
        assert!(pending.waiting().is_none(), "timed out");

        let cancelled = {
            let pending = pending.clone();
            tokio::spawn(async move {
                pending
                    .ask(|id| card_view(id, &ask(), "w", false), WAIT, |_| {}, |_| {})
                    .await
            })
        };
        for tries in 0.. {
            if pending.waiting().is_some() {
                break;
            }
            assert!(tries < 10_000, "no card waits");
            tokio::task::yield_now().await;
        }
        pending.cancel_all();
        assert_eq!(cancelled.await.unwrap(), Approval::NoAnswer);
        assert!(pending.waiting().is_none(), "the window closed");
    }

    /// Issue 978 AC-3, against the stand-in Gmail server (spec 975): Save on a Draft whose
    /// `create_draft` Gmail asks about. The card is shown while no page listens (the event is
    /// lost, as when the Settings sheet had not loaded); the page that loads then finds it in
    /// `waiting`, with the server's choices, and Allow once saves the draft once.
    #[tokio::test]
    async fn issue978_ac3_save_asks_gmail_and_a_late_page_answers() {
        use hyperme_providers::actions::DraftEnd;
        let gmail = crate::mail_privacy_tests::gmail_server().await;
        gmail.mcp.add_script(hyperme_standin::Script::Approval {
            tool: "create_draft".to_owned(),
            count: 1,
        });
        let pending = Arc::new(Pending::default());

        /// The Settings card's approver over a test's `Pending`, whose page is not listening.
        struct LatePage(Arc<Pending>);
        impl Approver for LatePage {
            fn answer(&self, ask: ApprovalAsk) -> ApprovalFuture<'_> {
                Box::pin(async move {
                    // A short wait, so a card the page never finds fails the test, not hangs it.
                    let wait = Duration::from_secs(5);
                    self.0
                        .ask(|id| card_view(id, &ask, "w", false), wait, |_| {}, |_| {})
                        .await
                })
            }
        }
        let page = {
            let pending = pending.clone();
            tokio::spawn(async move {
                let view = tokio::time::timeout(Duration::from_secs(5), async {
                    loop {
                        if let Some(view) = pending.waiting() {
                            break view;
                        }
                        tokio::time::sleep(Duration::from_millis(5)).await;
                    }
                })
                .await
                .expect("the page finds the card waiting");
                let values: Vec<_> = view.choices.iter().map(|c| c.value.clone()).collect();
                assert!(values.contains(&"ALLOW_ONCE".to_owned()), "{values:?}");
                assert!(pending.answer(view.id, Some("ALLOW_ONCE".to_owned())));
            })
        };
        let card = crate::mail_draft::DraftCard {
            target: crate::mail_draft::Target {
                account: "google:personal".to_owned(),
                thread: "t-1042".to_owned(),
                chat: None,
            },
            connector: "google".to_owned(),
            fields: hyperme_core::mail::draft::ReplyFields {
                to: vec!["alex@example.test".to_owned()],
                subject: "Re: Lunch".to_owned(),
                reply_to_message_id: None,
                reply_to_differs: false,
            },
            body: "Hi Alex".to_owned(),
            original: "Hi Alex".to_owned(),
            thread: Vec::new(),
            deep: None,
        };
        let end = crate::mail_draft::write_draft(
            &gmail.server,
            gmail.registry.get("google").unwrap(),
            &gmail.account,
            &card,
            &hyperme_providers::actions::Pressed,
            Arc::new(LatePage(pending.clone())),
            Duration::from_secs(10),
            Arc::new(|| Ok(())),
        )
        .await;
        page.await.unwrap();
        assert!(matches!(end, Ok(DraftEnd::Saved { .. })), "{end:?}");
        let calls = gmail.mcp.calls();
        assert_eq!(
            calls.iter().filter(|c| *c == "create_draft").count(),
            2,
            "asked once, then sent again with the choice: {calls:?}"
        );
        assert!(pending.waiting().is_none());
    }

    /// Issue 978 AC-2 (review of PR 1003, R-20): an ask dropped while it waits (its task stopped,
    /// as a cancelled sign-in's check is) leaves no card for a page to find, and no waiting
    /// answer to send.
    #[tokio::test]
    async fn issue978_ac2_a_dropped_ask_leaves_no_card() {
        let pending = Arc::new(Pending::default());
        let call = {
            let pending = pending.clone();
            tokio::spawn(async move {
                pending
                    .ask(|id| card_view(id, &ask(), "w", false), WAIT, |_| {}, |_| {})
                    .await
            })
        };
        let mut tries = 0;
        let id = loop {
            if let Some(view) = pending.waiting() {
                break view.id;
            }
            tries += 1;
            assert!(tries < 10_000, "no card waits");
            tokio::task::yield_now().await;
        };
        call.abort();
        let _ = call.await;
        assert!(pending.waiting().is_none(), "the card went with its ask");
        assert!(
            !pending.answer(id, Some("ALLOW_ONCE".into())),
            "nothing waits for it"
        );
    }

    /// AC-6: Esc answers nothing; 5 minutes with no answer closes the card and answers nothing.
    #[tokio::test(start_paused = true)]
    async fn esc_and_timeouts_answer_nothing() {
        let pending = Arc::new(Pending::default());
        let closed = Arc::new(Mutex::new(Vec::new()));
        let call = {
            let (pending, closed) = (pending.clone(), closed.clone());
            tokio::spawn(async move {
                pending
                    .ask(
                        |id| card_view(id, &ask(), "w", true),
                        WAIT,
                        |_| {},
                        |id| closed.lock().unwrap().push(id),
                    )
                    .await
            })
        };
        tokio::time::sleep(WAIT + Duration::from_secs(1)).await;
        assert_eq!(call.await.unwrap(), Approval::NoAnswer);
        assert_eq!(closed.lock().unwrap().len(), 1);

        let esc = {
            let pending = pending.clone();
            tokio::spawn(async move {
                pending
                    .ask(|id| card_view(id, &ask(), "w", true), WAIT, |_| {}, |_| {})
                    .await
            })
        };
        while pending.lock().is_empty() {
            tokio::task::yield_now().await;
        }
        let id = *pending.lock().keys().next().unwrap();
        assert!(pending.answer(id, None));
        assert_eq!(esc.await.unwrap(), Approval::NoAnswer);
        assert_eq!(
            closed.lock().unwrap().len(),
            1,
            "Esc does not close as a timeout"
        );
    }

    /// R-9: closing the window answers nothing to the waiting card; a second ask waits for the
    /// first instead of replacing it.
    #[tokio::test]
    async fn closing_answers_nothing_and_cards_come_one_at_a_time() {
        let pending = Arc::new(Pending::default());
        let shown = Arc::new(Mutex::new(Vec::new()));
        let spawn = |pending: Arc<Pending>, shown: Arc<Mutex<Vec<u64>>>| {
            tokio::spawn(async move {
                pending
                    .ask(
                        |id| card_view(id, &ask(), "w", true),
                        WAIT,
                        |view| shown.lock().unwrap().push(view.id),
                        |_| {},
                    )
                    .await
            })
        };
        let first = spawn(pending.clone(), shown.clone());
        let second = spawn(pending.clone(), shown.clone());
        while shown.lock().unwrap().is_empty() {
            tokio::task::yield_now().await;
        }
        for _ in 0..10 {
            tokio::task::yield_now().await;
        }
        assert_eq!(shown.lock().unwrap().len(), 1, "the second card waits");
        pending.cancel_all();
        assert_eq!(first.await.unwrap(), Approval::NoAnswer);
        while shown.lock().unwrap().len() < 2 {
            tokio::task::yield_now().await;
        }
        pending.cancel_all();
        assert_eq!(second.await.unwrap(), Approval::NoAnswer);
    }

    use std::sync::Arc;
}
