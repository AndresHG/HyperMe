//! Draft on a mail (specs/381-mail-triage, slice 4): the button on the morning card's mail part
//! and on Reply tasks in Today reads that thread, asks the answers model for a reply and shows
//! the preview card; ↵ saves one Gmail draft, Esc drops it. HyperMe never sends.
//!
//! The steps ride in the voice commands' card slot (`voice_commands::Step::Mail`), so the
//! card, its keys, its serial and its one command log row are the ones tickets use (D-3). The
//! thread read lives only in the step, in memory, and goes with the card (R-14).

use std::sync::Arc;
use std::time::Duration;

use hyperme_core::approval::{Approval, ApprovalAsk, ApprovalFuture, Approver, OpenCards};
use hyperme_core::mail::draft::{self, CREATE_DRAFT, Prepared, ReplyFields};
use hyperme_core::people::Mailbox;
use hyperme_core::sync::ThreadMessage;
use tauri::AppHandle;

use crate::pill::{CommandStep, CommandView, DraftMark, DraftView};
use crate::voice_commands::{End, Said};

/// From pressing Draft to the card, not counting an approval card (R-36).
pub const DEADLINE: Duration = Duration::from_secs(8);

/// The thread a Draft was pressed on.
#[derive(Clone, PartialEq, Eq)]
pub struct Target {
    /// `google:personal`.
    pub account: String,
    pub thread: String,
    /// A draft asked in a mail thread in Chat (spec 381 slice 5, R-23); `None` for the button.
    pub chat: Option<ChatDraft>,
}

/// What a draft asked in Chat brings (spec 381 R-15, R-19, R-20b, R-24). Its `Debug` holds no
/// words (R-30).
#[derive(Clone, PartialEq, Eq)]
pub struct ChatDraft {
    /// The Chat thread, which keeps "Draft saved in Gmail" or "Draft dropped" (R-24).
    pub thread: i64,
    /// Only what the user said or typed in this follow-up: the instruction (R-15).
    pub words: String,
    /// Every turn the user said or typed in the thread, this one included: a link in them is
    /// theirs, not marked (R-19).
    pub said: Vec<String>,
    /// A draft of this thread is already saved: the card says a second one is made (R-20b).
    pub second: bool,
    /// The thread's turns when the draft was asked, as data for the request (R-15).
    pub earlier: Vec<hyperme_core::chat::Earlier>,
    /// The agent prepared it (spec 922, slice 7): the model gets the thread and `words`, and nothing
    /// else of the chat.
    pub agent: bool,
    /// Who wrote the mail the agent prepared it for, for the card alone (spec 922, R-33): no request holds it.
    pub sender: Option<Mailbox>,
}

impl std::fmt::Debug for ChatDraft {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ChatDraft")
            .field("thread", &self.thread)
            .field("second", &self.second)
            .finish_non_exhaustive()
    }
}

/// The card's line when a draft of the thread is already in Gmail (R-20b).
pub const SECOND_DRAFT: &str = "Saves a second draft; the first stays in Gmail";

impl Target {
    /// The draft of a `reply` the agent prepared in the Chat thread `thread` (spec 922, AC-29).
    pub fn of_agent(reply: hyperme_core::agent::change::Reply, thread: i64) -> Target {
        let mut target = Target {
            account: reply.account,
            thread: reply.thread,
            chat: None,
        };
        let last = crate::mail_summary::last_draft(thread, &crate::mail_summary::mail_of(&target));
        target.chat = Some(ChatDraft {
            thread,
            words: reply.messages.join("\n\n"),
            said: reply.messages,
            second: last.is_some_and(|last| last.saved),
            earlier: Vec::new(),
            agent: true,
            sender: Some(reply.sender),
        });
        target
    }

    fn sender(&self) -> Option<&Mailbox> {
        self.chat.as_ref()?.sender.as_ref()
    }

    /// What the draft is written from, besides its thread: of a chat, the user's words, the turns before
    /// them and the last draft (spec 381 R-15, R-24), and never who the card says wrote the mail.
    #[cfg(any(target_os = "macos", test))]
    fn inputs<'a>(
        &'a self,
        cached: &'a [hyperme_core::sync::MailMeta],
        fallback_subject: &'a str,
        today: time::Date,
        last_draft: Option<&'a str>,
    ) -> draft::Inputs<'a> {
        let chat = self.chat.as_ref();
        draft::Inputs {
            thread: &self.thread,
            fallback_subject,
            cached,
            today,
            about: draft::AboutUser {
                email_style: draft::EMAIL_STYLE,
            },
            words: chat.map(|chat| chat.words.as_str()),
            earlier: chat.map(|chat| chat.earlier.as_slice()).unwrap_or_default(),
            last_draft,
        }
    }
}

/// The card's line on a draft the agent prepared (spec 922, slice 7, decision 4).
const USES_ONLY: &str = "Uses only this mail and your words";

impl std::fmt::Debug for Target {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Target")
            .field("account", &self.account)
            .finish_non_exhaustive()
    }
}

/// A draft on its card: what ↵ sends and the thread it answers, in memory only (R-14).
#[derive(Clone)]
pub struct DraftCard {
    pub target: Target,
    pub connector: String,
    pub fields: ReplyFields,
    pub body: String,
    /// The text the model wrote: after an Edit, a link the user typed is theirs, not marked.
    pub original: String,
    pub thread: Vec<ThreadMessage>,
    /// What a deep draft brings besides its text (spec 507 R-32).
    pub deep: Option<Box<crate::deep_draft::Notes>>,
}

impl DraftCard {
    /// The user's Edit (R-17, R-18 as amended, owner, 4 December 2026): their To, subject and
    /// text, checked as the model's text is. The thread and its last message stay. Nothing is
    /// changed when a field is refused; the words say which.
    pub fn edit(&mut self, to: &str, subject: &str, text: &str) -> Result<(), String> {
        let to = draft::parse_to(to)?;
        let body = draft::checked(text).map_err(|_| {
            format!(
                "The text must not be empty, and at most {} characters",
                draft::MAX_DRAFT_CHARS
            )
        })?;
        // What they typed is their own words, so no guess of Hyper's (spec 922, R-33).
        if let Some(chat) = self.target.chat.as_mut().filter(|chat| chat.agent) {
            let typed = to.iter().filter(|a| !self.fields.to.contains(a));
            chat.said.extend(typed.cloned());
        }
        self.fields = draft::edited(&self.fields, to, subject);
        self.body = body;
        Ok(())
    }
}

/// ⌘↵ on the Edit form (review of PR 470): the edit is made on a copy and the card built from
/// it first; only when both work does the caller keep the copy in the slot. A refused field or
/// a failed rebuild leaves the draft as it was and the form open.
pub fn apply_edit(
    card: &DraftCard,
    to: &str,
    subject: &str,
    text: &str,
    rebuild: impl FnOnce(&DraftCard) -> Result<CommandView, String>,
) -> Result<(DraftCard, CommandView), String> {
    let mut edited = card.clone();
    edited.edit(to, subject, text)?;
    let view = rebuild(&edited)?;
    Ok((edited, view))
}

/// Where a Draft's card is.
pub enum Step {
    /// The user set the thread read to Ask (R-14b): "Read this thread?" first.
    ReadFirst(Target),
    /// The preview: ↵ saves, Esc drops (R-18, R-20).
    Card(Box<DraftCard>),
    /// The read or the model failed, or took too long: ↵ is Retry (R-15, R-36).
    Failed(Target),
    /// The drafts switch is off: ↵ opens the account's page (R-13).
    DraftsOff,
    /// Saved: ↵ opens its thread in Gmail, in its account, when the thread has a link (R-20).
    Saved(Option<String>),
    /// A draft asked in Chat (spec 381 R-23), started once the dictation has ended: the checks,
    /// then the read and the reply, as the button's.
    Start(Target),
    /// "Summarize the mail from …" fits several threads: 1 to 3 picks (R-21, spec 27 R-24).
    Pick(Vec<crate::mail_summary::Choice>),
    /// A summary of one thread (R-22): run once the dictation has ended, or after ↵ on "Read
    /// this thread?" when the user set the read to Ask (R-14b).
    Summary(Box<crate::mail_summary::Plan>),
    /// A deep draft's start card, or its Retry (spec 507).
    Deep(crate::deep_draft::Step),
}

impl Step {
    /// Whether the runtime runs this step before any card shows: a Chat draft, and a summary
    /// that need not ask first.
    pub fn runs_first(&self) -> bool {
        match self {
            Step::Start(_) => true,
            Step::Summary(plan) => !plan.asks,
            _ => false,
        }
    }
}

/// How a Draft's command ends when its card is let go of (Esc, the card went).
pub fn end_when_let_go(step: &Step) -> End {
    match step {
        Step::ReadFirst(_)
        | Step::Card(_)
        | Step::Saved(_)
        | Step::Start(_)
        | Step::Pick(_)
        | Step::Summary(_)
        | Step::Deep(crate::deep_draft::Step::Start(..) | crate::deep_draft::Step::Says(_)) => {
            End::Dropped
        }
        Step::Failed(_) | Step::DraftsOff | Step::Deep(crate::deep_draft::Step::Failed(_)) => {
            End::Failed
        }
    }
}

/// ↵ or the main button on a Draft's card, before the steps that need the app: the step and
/// its `Said` for `main`, or `None` when the press is done here or has nothing to act on.
/// A saved draft's card holds no `Said` (its command ended at the save), so its Open in Gmail
/// (R-20) is handled before the `Said` is asked for (#609).
pub fn pressed(
    step: Step,
    said: Option<Said>,
    open: impl FnOnce(String) -> Result<(), String>,
) -> Option<(Step, Said)> {
    if let Step::Saved(link) = step {
        // On an error, the kind only: never the link, which names the thread and the account.
        if let Some(link) = link
            && open(link).is_err()
        {
            tracing::warn!("saved draft: Open in Gmail did not open");
        }
        return None;
    }
    Some((step, said?))
}

/// Whether `step` is a Draft's open state other than its preview: "Read this thread?" or Retry
/// (spec 577 R-5): a second Draft asked for brings it back.
pub fn is_open_state(step: &crate::voice_commands::Step) -> bool {
    matches!(
        step,
        crate::voice_commands::Step::Mail {
            step: Step::ReadFirst(_) | Step::Failed(_) | Step::Deep(_),
            ..
        }
    )
}

/// The line when a Draft is asked for while one is open (spec 577 R-5, Q-7).
pub const ALREADY_OPEN: &str = "A draft is already open";

/// What a Draft asked for does (spec 577 R-5): one Draft at a time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DraftRequest {
    Start,
    /// The open Draft comes back instead, with its line ([`ALREADY_OPEN`]).
    BringBack {
        open: OpenDraft,
        line: &'static str,
    },
}

/// Where the open Draft is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenDraft {
    /// On the panel now.
    Shown,
    /// Set aside while something else uses the panel.
    Parked,
    /// Still being written: its "Writing a draft…" state comes back.
    Writing,
}

/// A Draft asked for (spec 577 R-5, R-5a): `writing` is set under the same lock as this check
/// when a request comes in, and cleared when its result is delivered, so two quick presses never
/// both start one and a second Draft never takes the parking slot from the first.
pub fn draft_request(writing: bool, shown: bool, parked: bool) -> DraftRequest {
    let open = if shown {
        OpenDraft::Shown
    } else if parked {
        OpenDraft::Parked
    } else if writing {
        OpenDraft::Writing
    } else {
        return DraftRequest::Start;
    };
    DraftRequest::BringBack {
        open,
        line: ALREADY_OPEN,
    }
}

/// The Draft writes in flight, one at a time (spec 577 R-5, R-15c; N1, W2, W3). Each write has
/// its own id: a request takes one under the same lock as its check, a delivered result gives it
/// back, and closing the "Writing a draft…" state cancels that id only, so a closed write's
/// result never shows beside a newer Draft.
#[derive(Default)]
pub struct DraftWrites {
    /// The deep draft's run that is the write in flight (spec 507 R-45). Letting go of it stops
    /// the run.
    run: Option<DeepRun>,
    /// The quick draft a deep one was asked from, with its command, while Claude Code is looked at
    /// or runs: until someone takes it, the result or what ends it (spec 507 R-45).
    quick: Option<DeepQuick>,
    /// The write in flight is a deep draft's.
    deep: bool,
    last: u64,
    /// The number of the last ask's card (spec 507 R-28).
    last_ask: u64,
    writing: Option<u64>,
    /// The account of the write in flight (issue 639): switching its drafts off ends it.
    account: Option<String>,
    /// The write's result was parked behind its own writing state (R-7c): closing that state
    /// drops the parked Draft too (W3).
    behind: bool,
}

use std::time::Instant;

use hyperme_core::deep::asks::{AskRequest, Asked, Reply};
use hyperme_core::mail::deep::servers;
use hyperme_platform::agent::Say;

use crate::deep_draft::{AskPress, Asking, Pressed};

/// A deep draft while it runs: what stops it, and its card as it is now.
struct DeepRun {
    say: tokio::sync::mpsc::Sender<hyperme_platform::agent::Say>,
    view: CommandView,
    /// What its agent asks now, on its card in place of `view` (spec 507 R-28).
    asking: Option<Asking>,
}

/// See [`DraftWrites::quick`].
type DeepQuick = Box<(crate::deep_draft::Quick, Said)>;

impl DraftWrites {
    /// The write `id` is a deep draft's run. When it is no longer wanted `say` goes, and the run
    /// with it, and `quick` comes back.
    pub fn runs(
        &mut self,
        id: u64,
        say: tokio::sync::mpsc::Sender<hyperme_platform::agent::Say>,
        view: CommandView,
        quick: DeepQuick,
    ) -> Result<(), DeepQuick> {
        self.looks(id, quick)?;
        self.run = Some(DeepRun {
            say,
            view,
            asking: None,
        });
        Ok(())
    }

    /// The write `id` looks at Claude Code for the start card (spec 507 R-4): `quick` is kept here,
    /// where another Draft asked for and drafts turned off find it.
    pub fn looks(&mut self, id: u64, quick: DeepQuick) -> Result<(), DeepQuick> {
        if self.writing != Some(id) {
            return Err(quick);
        }
        self.quick = Some(quick);
        self.deep = true;
        Ok(())
    }

    /// The quick draft of the deep one, once: for whoever ends it.
    pub fn quick(&mut self) -> Option<DeepQuick> {
        self.quick.take()
    }

    /// The same for the write `id` itself, which has its result: none when it was stopped.
    pub fn ended(&mut self, id: u64) -> Option<DeepQuick> {
        (self.writing == Some(id)).then(|| self.quick())?
    }

    /// A deep draft has its result, which is about to show: too late to stop it, and a stop now
    /// would lose both drafts.
    fn landing(&self) -> bool {
        self.writing.is_some() && self.deep && self.quick.is_none()
    }

    /// Its card is closed, or Stop: what comes back of it, as [`DraftWrites::cancel`] and the quick
    /// draft of a deep one. None when it is too late, and nothing changes.
    pub fn close(&mut self) -> Option<(bool, Option<DeepQuick>)> {
        if self.landing() {
            return None;
        }
        let quick = self.quick();
        Some((self.cancel(), quick))
    }

    /// No write is in flight.
    fn clear(&mut self) {
        self.writing = None;
        self.account = None;
        self.run = None;
        self.quick = None;
        self.deep = false;
    }

    /// The card of the run `id` changed. False when the run is no longer wanted.
    pub fn moved(&mut self, id: u64, view: CommandView) -> bool {
        match &mut self.run {
            Some(run) if self.writing == Some(id) => {
                run.view = view;
                true
            }
            _ => false,
        }
    }

    /// The card of the deep draft that runs, if one does: what its agent asks, else how it goes.
    pub fn run_view(&self) -> Option<CommandView> {
        let run = self.run.as_ref()?;
        Some(match &run.asking {
            // Shown anew it has no keyboard: that takes a click on it (spec 507 R-27a).
            Some(asking) => asking.view(false),
            None => run.view.clone(),
        })
    }

    /// The agent of the run `id` asks. False when the run is no longer wanted.
    pub fn asks(&mut self, id: u64, project: &str, ask: AskRequest) -> bool {
        let (Some(run), Some(quick)) = (&mut self.run, &self.quick) else {
            return false;
        };
        if self.writing != Some(id) {
            return false;
        }
        self.last_ask += 1;
        run.asking = Some(Asking::new(self.last_ask, project, ask, &quick.0));
        true
    }

    /// HyperMe asks before the project's servers start (spec 507 R-65), in the same place.
    pub fn asks_servers(&mut self, id: u64, card: servers::Asked) -> bool {
        let Some(run) = self.run.as_mut().filter(|_| self.writing == Some(id)) else {
            return false;
        };
        self.last_ask += 1;
        run.asking = Some(Asking::servers(self.last_ask, card));
        true
    }

    /// The ask of the run `id` is over: what the agent asked, and what the user answered, if they
    /// did. None for HyperMe's own.
    pub fn asked(&mut self, id: u64) -> Option<(Asked, Option<Reply>)> {
        let run = self.run.as_mut().filter(|_| self.writing == Some(id))?;
        run.asking.take().and_then(Asking::ends)
    }

    /// The ask `id` came to the screen.
    pub fn ask_shows(&mut self, id: u64, now: Instant) {
        if let Some(asking) = self.asking(id) {
            asking.shows(now);
        }
    }

    /// The ask `id`, as its card is now.
    pub fn ask_view(&mut self, id: u64, held: bool) -> Option<CommandView> {
        self.asking(id).map(|asking| asking.view(held))
    }

    /// The ask `id` is a question that still waits for an answer.
    pub fn ask_takes_words(&self, id: u64) -> bool {
        let asking = self.run.as_ref().and_then(|run| run.asking.as_ref());
        asking.is_some_and(|asking| asking.id == id && asking.takes_words())
    }

    /// The user pressed something on the ask `id`. Whether its card changed: an answer goes to the
    /// agent, once, and the card goes when the run says so.
    pub fn ask_press(&mut self, id: u64, press: AskPress, held: bool, now: Instant) -> bool {
        let Some(asking) = self.asking(id) else {
            return false;
        };
        match asking.press(press, held, now) {
            Pressed::Nothing => false,
            Pressed::Draw => true,
            done => {
                let said = match done {
                    Pressed::Reply(reply) => Say::Answer {
                        id: asking.agents_id().to_owned(),
                        reply,
                    },
                    _ => Say::Stop,
                };
                if let Some(run) = &self.run
                    && run.say.try_send(said).is_err()
                {
                    tracing::warn!("deep task: an answer did not reach the run");
                }
                false
            }
        }
    }

    fn asking(&mut self, id: u64) -> Option<&mut Asking> {
        let asking = self.run.as_mut()?.asking.as_mut()?;
        (asking.id == id).then_some(asking)
    }

    /// A Draft asked for: its write's id, or where the open Draft is ([`draft_request`]).
    pub fn request(&mut self, shown: bool, parked: bool, account: &str) -> Result<u64, OpenDraft> {
        match draft_request(self.writing.is_some(), shown, parked) {
            DraftRequest::Start => self.begin(account).ok_or(OpenDraft::Writing),
            DraftRequest::BringBack { open, .. } => Err(open),
        }
    }

    /// A write of the Draft already open starts (↵ on "Read this thread?", Retry): its id, or
    /// `None` while another write is in flight, which it never takes over (R-5).
    pub fn begin(&mut self, account: &str) -> Option<u64> {
        if self.writing.is_some() {
            return None;
        }
        self.last += 1;
        self.writing = Some(self.last);
        self.account = Some(account.to_owned());
        self.behind = false;
        Some(self.last)
    }

    /// The write `id` has its result: whether it is still wanted. Either way it is no longer in
    /// flight (W2).
    pub fn delivered(&mut self, id: u64) -> bool {
        let wanted = self.writing == Some(id);
        if wanted {
            self.clear();
        }
        wanted
    }

    /// A card arrives carrying `write`, the id of the Draft write it is the result of, if any
    /// (W2, R-15c, issue 639): a write's result shows only while that write is still wanted, so
    /// one whose writing state closed or whose account's drafts went off is dropped.
    pub fn arrives(&mut self, write: Option<std::num::NonZeroU64>) -> Arrival {
        match write {
            None => Arrival::NotAWrite,
            Some(id) if self.delivered(id.get()) => Arrival::Wanted,
            Some(_) => Arrival::Dropped,
        }
    }

    /// The account of the write in flight, if one is.
    pub fn writing_for(&self) -> Option<&str> {
        self.writing.and(self.account.as_deref())
    }

    /// A delivered result was parked behind its own writing state (R-7c).
    pub fn parked_behind(&mut self) {
        self.behind = true;
    }

    /// The parked Draft came back or ended: nothing waits behind a writing state any more.
    /// Returns whether one did.
    pub fn unparked(&mut self) -> bool {
        std::mem::take(&mut self.behind)
    }

    /// The "Writing a draft…" state was closed (R-15c): the write in flight is no longer
    /// wanted. Returns whether a result already parked behind it must be dropped too (W3).
    pub fn cancel(&mut self) -> bool {
        self.clear();
        std::mem::take(&mut self.behind)
    }
}

/// What becomes of a card as it arrives ([`DraftWrites::arrives`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arrival {
    /// Not a Draft write's result: it goes on as any card.
    NotAWrite,
    /// The result of the write in flight: it shows or parks.
    Wanted,
    /// The result of a write no longer wanted: it is dropped and nothing shows.
    Dropped,
}

/// The account of an open Draft held by `step`: its preview, "Read this thread?", Retry, or a
/// Chat draft about to start (issue 639). Its other cards hold no Draft to end.
#[cfg(target_os = "macos")]
pub fn draft_account(step: &crate::voice_commands::Step) -> Option<&str> {
    match step {
        crate::voice_commands::Step::Mail { step, .. } => match step {
            Step::Card(card) => Some(&card.target.account),
            Step::ReadFirst(target) | Step::Failed(target) | Step::Start(target) => {
                Some(&target.account)
            }
            Step::Deep(step) => Some(&step.target().account),
            Step::DraftsOff | Step::Saved(_) | Step::Pick(_) | Step::Summary(_) => None,
        },
        _ => None,
    }
}

/// The runtime's slots that may hold a Draft (spec 577): the command card's step, the parking
/// slot, the Draft on its way back from it, the write in flight, and the Edit form's typing.
#[cfg(target_os = "macos")]
pub struct DraftSlots<'a, B> {
    pub command: &'a mut crate::pill::CommandSlot<crate::voice_commands::Step>,
    pub parked: &'a mut Option<(crate::voice_commands::Step, CommandView)>,
    pub restoring: &'a mut Option<(u64, CommandView)>,
    pub writes: &'a mut DraftWrites,
    pub buffer: &'a mut Option<B>,
}

/// What [`end_drafts`] ended, for the runtime to finish outside its lock.
#[cfg(target_os = "macos")]
pub struct Ending {
    /// Steps to end as dropped: the Draft on the panel, the parked one.
    pub steps: Vec<crate::voice_commands::Step>,
    /// The parking slot changed: Hyper's mark follows.
    pub parked_changed: bool,
    /// The command serial of the ended Draft's card, closed while it is still on screen
    /// ([`Ending::closes`]). A command serial, never a key's: the panel's keys count apart.
    pub settle: Option<u64>,
    /// The "Writing a draft…" state on the panel is the ended write's: it closes.
    pub writing_closes: bool,
}

#[cfg(target_os = "macos")]
impl Ending {
    /// Whether `on_screen`, the card on the panel now, is the ended Draft's card, to close
    /// (issue 968): matched by its command serial, as Drop and Close on a Draft are
    /// ([`crate::pill::shows_command`]); a card that took the panel since stays.
    pub fn closes(&self, on_screen: Option<&crate::pill::Card>) -> bool {
        self.settle
            .is_some_and(|serial| crate::pill::shows_command(on_screen, serial))
    }
}

/// Ends every Draft whose account may no longer draft (`may` answers no; issue 639, spec 577
/// R-15b): the one on the panel (with what its Edit form held, and its way back), the parked
/// one, and the write in flight, whose result is then discarded (R-15c). Another account's
/// Draft and every other card stay. `writing_shown`: the panel shows "Writing a draft…".
#[cfg(target_os = "macos")]
pub fn end_drafts<B>(
    slots: DraftSlots<'_, B>,
    writing_shown: bool,
    may: impl Fn(&str) -> bool,
) -> Ending {
    let ends = |step: &crate::voice_commands::Step| draft_account(step).is_some_and(|a| !may(a));
    let mut ending = Ending {
        steps: Vec::new(),
        parked_changed: false,
        settle: None,
        writing_closes: false,
    };
    if let Some((step, _)) = slots.parked.take_if(|(step, _)| ends(step)) {
        // A result parked behind its own writing state (R-7c): that state closes too.
        ending.writing_closes |= slots.writes.unparked() && writing_shown;
        ending.parked_changed = true;
        ending.steps.push(step);
    }
    if slots.writes.writing_for().is_some_and(|a| !may(a)) {
        // Spec 507 R-46: with the run goes the draft it was asked from.
        if let Some((quick, said)) = slots.writes.quick().map(|quick| *quick) {
            let (step, view) = quick.back(said);
            // While Claude Code is looked at, the card it was asked on is still there.
            ending.settle = Some(view.serial);
            ending.steps.push(step);
        }
        slots.writes.cancel();
        ending.writing_closes |= writing_shown;
    }
    let current = slots.command.current();
    if slots.command.step().is_some_and(ends)
        && let Some(step) = slots.command.take()
    {
        if slots.restoring.as_ref().map(|(serial, _)| *serial) == current {
            // On its way back from the slot: its mark goes out now, as its show never comes.
            *slots.restoring = None;
            ending.writing_closes |= slots.writes.unparked() && writing_shown;
            ending.parked_changed = true;
        }
        *slots.buffer = None;
        ending.settle = current;
        ending.steps.push(step);
    }
    ending
}

/// What a parked Draft lights on Hyper's waiting mark (spec 577 R-8e, Q-5): the kind of a card
/// left without an answer, under the key `draft:<thread id>`, in the group no look clears, while
/// it is parked; nothing once the slot is empty (restored or ended).
pub fn parked_mark(
    parked: Option<&crate::voice_commands::Step>,
) -> Option<hyperme_core::waiting_mark::Unseen> {
    use hyperme_core::waiting_mark::{Group, Unseen, WaitingKind};
    match parked? {
        crate::voice_commands::Step::Mail {
            step: Step::Card(card),
            ..
        } => Some(Unseen {
            key: format!("draft:{}", card.target.thread),
            kind: WaitingKind::Other,
            group: Group::Parked,
        }),
        _ => None,
    }
}

/// What the command log keeps of a Draft (R-32): the button, the tool's label, the account and
/// the outcome; never the subject, the recipients, the text or any mail text.
pub fn said(target: &Target) -> Said {
    Said {
        words: String::new(),
        pid: None,
        dictation: None,
        tool: CREATE_DRAFT.to_owned(),
        text: "Draft".to_owned(),
        label: "Draft reply",
        class: "outside",
        fields: None,
        field: None,
        steps: Vec::new(),
        link: None,
        trace_key: None,
        retry_of: None,
        account: Some(target.account.clone()),
        again: None,
        alive: crate::voice_commands::Alive::default(),
        agent: None,
    }
}

/// A Draft's root span (spec 381 R-33): `draft::prepare` run inside it records the read, the
/// answer's tokens, the outcome and the model; the app adds the provider. Numbers and names only.
pub fn draft_root() -> tracing::Span {
    tracing::info_span!(
        hyperme_core::trace::DRAFT,
        outcome = tracing::field::Empty,
        error_kind = tracing::field::Empty,
        task = tracing::field::Empty,
        task_provider = tracing::field::Empty,
        task_model = tracing::field::Empty,
        task_reasoning = tracing::field::Empty,
    )
}

/// Records the email task on a Draft's root span (spec 560, R-62): `draft::prepare` adds the
/// model. No level set sends no reasoning field, so the provider decides (R-11c).
pub fn record_task(root: &tracing::Span, provider: &str, reasoning: Option<&str>) {
    root.record("task", hyperme_core::config::Task::Email.key());
    root.record("task_provider", provider);
    root.record("task_reasoning", reasoning.unwrap_or("provider default"));
}

/// The account's label from its id: `personal` from `google:personal`.
pub(crate) fn label_of(account: &str) -> &str {
    account.split_once(':').map_or(account, |(_, label)| label)
}

/// A card that only says something: every Draft state is drawn at the sheet's frame (spec 577
/// R-1, R-1a).
pub(crate) fn notice(title: &str, lines: Vec<String>, main: Option<&str>) -> CommandView {
    CommandView {
        serial: 0,
        step: if main.is_some() {
            CommandStep::Confirm
        } else {
            CommandStep::Notice
        },
        title: title.to_owned(),
        lines,
        options: vec![],
        main: main.map(str::to_owned),
        second: None,
        third: None,
        attention: None,
        similar: Vec::new(),
        note: None,
        draft: None,
        ask: None,
        sheet_frame: true,
        working: None,
        tone: crate::pill::Tone::Plain,
        keys_until: None,
        whole: false,
        chosen: None,
        more: None,
        write: None,
        by_hand: false,
    }
}

/// The card while the thread is read and the reply written.
pub fn writing() -> CommandView {
    CommandView {
        working: Some(crate::pill::Working::Writing),
        ..notice("Writing a draft…", vec![], None)
    }
}

/// `HYPERME_PILL_DEMO=draft` (test copies only; spec 577 AC-18's look check): a Draft's preview
/// with invented words. It belongs to no account and arms no step, so Save, Edit, More and Drop
/// find no command and do nothing: nothing reaches a connector.
pub fn demo_view() -> CommandView {
    let text =
        "Hi Alex,\n\nThanks for the reminder about invoice 1042. We will pay it on [date].\n\n\
                Best,\nSam"
            .to_owned();
    let view = DraftView {
        account: "Demo · nothing is saved".to_owned(),
        to: "alex@example.test".to_owned(),
        guesses: vec![],
        subject: "Invoice 1042".to_owned(),
        blanks: draft::blanks(&text),
        marks: vec![],
        warnings: vec![],
        notes: vec![],
        ready: true,
        more: false,
        editing: false,
        form: None,
        typed: false,
        restored: false,
        text,
    };
    CommandView {
        draft: Some(Box::new(view)),
        ..notice("New draft · demo", vec![], Some("Save draft"))
    }
}

/// The card while the one write runs (R-20).
pub fn saving() -> CommandView {
    CommandView {
        working: Some(crate::pill::Working::Saving),
        ..notice("Saving…", vec![], None)
    }
}

/// The preview card, built from the exact arguments ↵ sends (R-18), with the blanks (R-12),
/// the marks (R-19) and the warnings; ↵ only with someone in To (R-17).
pub fn card_view(
    card: &DraftCard,
    connector: &hyperme_core::registry::Connector,
    account: &hyperme_core::connector_settings::AccountEntry,
) -> CommandView {
    let args = draft::arguments(&card.fields, &card.body);
    let preview = hyperme_core::actions::preview(connector, account, CREATE_DRAFT, &args);
    let to: Vec<&str> = args["to"]
        .as_array()
        .map(|l| l.iter().filter_map(|v| v.as_str()).collect())
        .unwrap_or_default();
    let text = args["body"].as_str().unwrap_or_default().to_owned();
    let mut warnings = Vec::new();
    if card.target.chat.as_ref().is_some_and(|c| c.second) {
        warnings.push(SECOND_DRAFT.to_owned());
    }
    if card.fields.reply_to_differs.is_some() {
        warnings.push("Reply-To differs from the sender".to_owned());
    }
    let agents = card.target.chat.as_ref().filter(|chat| chat.agent);
    if to.is_empty() {
        warnings.push("To is empty: nobody to save it for".to_owned());
    }
    let said = user_words(card);
    let marks: Vec<(String, &str)> = match card.deep {
        Some(_) => hyperme_core::mail::deep::marks(&text, &said, &card.thread),
        None => draft::marks(&text, &said, &card.thread)
            .into_iter()
            .map(|m| (m.text, m.origin.words()))
            .collect(),
    };
    let title = card.deep.as_ref().map(|deep| deep.title());
    let view = DraftView {
        account: format!("{} · {}", connector.name, account.label),
        to: to.join(", "),
        guesses: agents
            .into_iter()
            .flat_map(|chat| {
                to.iter()
                    .filter_map(move |address| guess(card, chat, address))
            })
            .collect(),
        subject: args["subject"].as_str().unwrap_or_default().to_owned(),
        blanks: draft::blanks(&text),
        marks: marks
            .into_iter()
            // What the user typed in an Edit is theirs (R-19): only what the model wrote is marked.
            .filter(|(text, _)| card.original.to_lowercase().contains(&text.to_lowercase()))
            .map(|(text, words)| DraftMark {
                text,
                words: words.to_owned(),
            })
            .collect(),
        warnings,
        notes: card
            .deep
            .as_ref()
            .map(|deep| deep.views(&said, &card.thread))
            .unwrap_or_default(),
        ready: !to.is_empty(),
        more: false,
        editing: false,
        form: None,
        typed: false,
        restored: false,
        text,
    };
    CommandView {
        draft: Some(Box::new(view)),
        lines: vec![],
        note: agents.map(|_| USES_ONLY.to_owned()),
        whole: agents.is_some(),
        ..notice(
            &title.unwrap_or_else(|| title_of(&card.fields.to, &card.thread, card.target.sender())),
            vec![],
            Some(&preview.enter),
        )
    }
}

/// Who `address` is, when Hyper chose them and the user did not say their whole name or address (spec 922,
/// R-33), or when it is a Reply-To other than the sender. One the user typed in an Edit is theirs.
fn guess(card: &DraftCard, chat: &ChatDraft, address: &str) -> Option<String> {
    let replies = card.thread.iter().flat_map(|m| &m.reply_to);
    let replies = replies.flat_map(|header| Mailbox::parse_list(header));
    let name = mailboxes(address, &card.thread)
        .chain(replies.filter(|m| is(m, address)))
        .chain(listed(address, card.target.sender()))
        .find_map(|m| m.name.as_deref().and_then(draft::shown_name));
    let shown = name.as_deref().unwrap_or_default();
    let named = hyperme_core::agent::change::is_named(&chat.said, shown, address);
    let elsewhere = card.fields.reply_to_differs.as_deref();
    if named && !elsewhere.is_some_and(|its| its.eq_ignore_ascii_case(address)) {
        return None;
    }
    let name = name.map(|name| format!("{name}, ")).unwrap_or_default();
    Some(format!("Hyper's guess: {name}{address}"))
}

/// Deep task on a quick Draft's card, only while the config has a project for it (spec 507 R-1). Not on the
/// agent's: its card says that it uses only this mail and the user's words.
fn offered(
    mut view: CommandView,
    card: &DraftCard,
    config: &hyperme_core::config::Config,
) -> CommandView {
    let agents = card.target.chat.as_ref().is_some_and(|chat| chat.agent);
    if card.deep.is_none() && !agents && !config.deep_runs.usable().is_empty() {
        view.second = Some(crate::deep_draft::BUTTON.to_owned());
    }
    view
}

/// The draft panel's line when the mail needs no reply (#654, owner, 8 December 2026).
pub const NO_REPLY_LINE: &str = "This mail needs no reply";

/// The draft panel when the model answered that the mail needs no reply (#654): the title the
/// reply would have had (#652), the one line, no Save, and Close; nothing is written to Gmail.
pub fn no_reply_view(
    fields: &ReplyFields,
    thread: &[ThreadMessage],
    sender: Option<&Mailbox>,
) -> CommandView {
    notice(
        &title_of(&fields.to, thread, sender),
        vec![NO_REPLY_LINE.to_owned()],
        None,
    )
}

/// The preview's title (#652): "Reply to" whom the reply goes to, the thread's latest sender who
/// is in To, else the first in To (never a sender outside To, who may be the user), by the
/// name the thread gives that address, the one its `sender` was found with, or the address before
/// the @. "New draft" with no thread or an empty To.
fn title_of(to: &[String], thread: &[ThreadMessage], sender: Option<&Mailbox>) -> String {
    if thread.is_empty() || to.is_empty() {
        return "New draft".to_owned();
    }
    let address = thread
        .iter()
        .rev()
        .map(|m| Mailbox::parse(&m.sender))
        .find_map(|m| to.iter().find(|t| is(&m, t)))
        .unwrap_or(&to[0]);
    let name = mailboxes(address, thread)
        .chain(listed(address, sender))
        .find_map(|m| m.name.as_deref().and_then(draft::shown_name))
        .unwrap_or_else(|| address.split('@').next().unwrap_or(address).to_owned());
    format!("Reply to {name}")
}

fn is(mailbox: &Mailbox, address: &str) -> bool {
    let its = mailbox.address.as_deref();
    its.is_some_and(|its| its.eq_ignore_ascii_case(address))
}

/// `address` as the thread writes it, in its last mail first.
fn mailboxes<'a>(
    address: &'a str,
    thread: &'a [ThreadMessage],
) -> impl Iterator<Item = Mailbox> + 'a {
    thread
        .iter()
        .rev()
        .flat_map(|m| std::iter::once(&m.sender).chain(&m.to).chain(&m.cc))
        .map(|header| Mailbox::parse(header))
        .filter(move |m| is(m, address))
}

/// `sender` when it is who has `address`: a thread read may give addresses alone.
fn listed(address: &str, sender: Option<&Mailbox>) -> Option<Mailbox> {
    sender.filter(|sender| is(sender, address)).cloned()
}

/// What the user said or typed in the Chat thread the draft was asked in (R-19).
pub fn user_words(card: &DraftCard) -> Vec<&str> {
    card.target
        .chat
        .iter()
        .flat_map(|c| c.said.iter().map(String::as_str))
        .collect()
}

/// The card after ↵ saved the draft (R-20).
pub fn saved_view(account: &str, link: Option<&str>) -> CommandView {
    notice(
        &format!("Draft saved in Gmail · {}", label_of(account)),
        vec!["To delete it, delete it in Gmail".to_owned()],
        link.map(|_| "Open in Gmail"),
    )
}

/// The card when Draft cannot go on; Retry when it may work next time.
pub fn failed_view(title: &str, line: &str, retry: bool) -> CommandView {
    CommandView {
        tone: crate::pill::Tone::Failed,
        ..notice(title, vec![line.to_owned()], retry.then_some("Retry"))
    }
}

/// The card when drafts are off for the account (R-13).
pub fn drafts_off_view(account: &str) -> CommandView {
    CommandView {
        tone: crate::pill::Tone::Quiet,
        ..notice(
            &draft::Refusal::DraftsOff.words(label_of(account)),
            vec!["Drafts need their switch on the account's page".to_owned()],
            Some("Open"),
        )
    }
}

/// The card when the user set the thread read to Ask (R-14b).
pub fn read_first_view(account: &str) -> CommandView {
    notice(
        "Read this thread?",
        vec![
            format!("Mail · {}", label_of(account)),
            "Its last three messages go to your answers model".to_owned(),
        ],
        Some("Read"),
    )
}

// --- The app side ---------------------------------------------------------------------------

#[cfg(target_os = "macos")]
mod app {
    use super::*;
    use hyperme_core::actions::Gate;
    use hyperme_core::mail::draft::{Answer, PrepareError, Refusal};
    use hyperme_core::sync::MailStore;
    use hyperme_providers::mcp::ConnectorError;

    use crate::agent::{ACCOUNT_CHANGED, Ended, Prepared as By, ended_by};

    /// What one Draft (or summary, spec 381 slice 5) needs from the app, looked up at the press
    /// and again at ↵.
    pub(crate) struct Place {
        pub(crate) config: Arc<hyperme_core::config::Config>,
        pub(crate) registry: hyperme_core::registry::Registry,
        pub(crate) entry: hyperme_core::connector_settings::AccountEntry,
    }

    impl Place {
        pub(crate) fn connector(&self) -> Result<&hyperme_core::registry::Connector, String> {
            self.registry
                .get(&self.entry.connector)
                .ok_or_else(|| format!("no connector {}", self.entry.connector))
        }
    }

    /// The config, registry and account (R-1).
    pub(crate) fn place(app: &AppHandle, account: &str) -> Result<Place, String> {
        let config = crate::runtime::config(app).map_err(|e| e.to_string())?;
        let entry = config
            .connectors
            .accounts
            .iter()
            .find(|a| a.id() == account && a.enabled)
            .cloned()
            .ok_or_else(|| format!("{} is no longer connected", label_of(account)))?;
        let registry = crate::tasks::connector_registry(app)?;
        Ok(Place {
            config,
            registry,
            entry,
        })
    }

    /// Draft pressed on `target` (R-11): the checks, then the read and the reply, or the card
    /// that says why not. Shows "Writing a draft…" meanwhile.
    pub fn start(app: &AppHandle, target: Target) {
        let said = said(&target);
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            let next = requested(&app, target, said).await;
            crate::runtime::show_command_card(&app, next.0, next.1);
        });
    }

    /// A Draft asked for from any of its entry points (spec 577 R-5): with no Draft open, the
    /// checks and the write, whose result carries its write's id; otherwise the open Draft (or its
    /// "Writing a draft…" state) comes back with the line, and this request ends as dropped.
    pub(crate) async fn requested(
        app: &AppHandle,
        target: Target,
        mut said: Said,
    ) -> (crate::voice_commands::Step, CommandView) {
        let id = match crate::runtime::draft_asked(app, &target.account) {
            Ok(id) => id,
            Err(open) => {
                if let Some(prepared) = &mut said.agent {
                    prepared.ended = Some(Ended::AnotherCard);
                }
                crate::voice_commands::ended(app, End::Dropped, &said, None);
                let (step, mut view) = open.map_or_else(
                    || (crate::voice_commands::Step::Notice(None), writing()),
                    |open| *open,
                );
                let deep = view.working == Some(crate::pill::Working::Deep);
                let line = if deep {
                    crate::deep_draft::ALREADY_RUNNING
                } else {
                    ALREADY_OPEN
                };
                view.note = Some(line.to_owned());
                return (step, view);
            }
        };
        let (step, mut view) = first(app, target, said).await;
        view.write = std::num::NonZeroU64::new(id);
        (step, view)
    }

    async fn first(
        app: &AppHandle,
        target: Target,
        said: Said,
    ) -> (crate::voice_commands::Step, CommandView) {
        let place = match place(app, &target.account) {
            Ok(place) => place,
            Err(why) => return ended(app, said, End::Failed, failed_view("No draft", &why, false)),
        };
        let checks = place.connector().and_then(|connector| {
            let pull = hyperme_core::mail::thread_reader(&place.registry, &place.entry.connector)
                .ok_or("This account cannot read a thread")?;
            let tool = pull.body_tool.clone().unwrap_or_default();
            Ok(draft::checks(connector, &place.entry, &tool))
        });
        match checks {
            Err(why) => ended(app, said, End::Failed, failed_view("No draft", &why, false)),
            Ok(Err(Refusal::DraftsOff)) => (
                mail(Step::DraftsOff, said),
                drafts_off_view(&target.account),
            ),
            Ok(Err(refusal)) => {
                let line = refusal.words(label_of(&target.account));
                ended(
                    app,
                    said,
                    End::Failed,
                    failed_view("No draft", &line, false),
                )
            }
            Ok(Ok(Gate::Confirm)) => (
                mail(Step::ReadFirst(target.clone()), said),
                read_first_view(&target.account),
            ),
            Ok(Ok(Gate::Run)) => write(app, target, said).await,
        }
    }

    fn mail(step: Step, said: Said) -> crate::voice_commands::Step {
        crate::voice_commands::Step::Mail {
            step,
            said: Some(said),
        }
    }

    /// Ends the command now and shows `view` as a card that only informs. Chat says of the agent's what the
    /// card's first line does.
    fn ended(
        app: &AppHandle,
        mut said: Said,
        end: End,
        view: CommandView,
    ) -> (crate::voice_commands::Step, CommandView) {
        if let Some(prepared) = &mut said.agent
            && prepared.ended.is_none()
        {
            prepared.ended = view.lines.first().map(|line| ended_by(line));
        }
        crate::voice_commands::ended(app, end, &said, None);
        (crate::voice_commands::Step::Notice(None), view)
    }

    /// Whether the chat and the account of a draft the agent prepared still stand (spec 922, slice 7,
    /// decision 9): asked before Gmail is read, before anything goes to the email model, and before it is saved.
    fn stands(app: &AppHandle, by: Option<&By>, account: &str) -> Result<(), String> {
        match crate::numbered::number() {
            82 | 83 | 84 => Ok(()),
            _ => by.map_or(Ok(()), |by| crate::agent::may_write(app, by, account, None)),
        }
    }

    /// Reads the thread and writes the reply within the deadline, which pauses while Gmail's
    /// approval card is open (R-14a, R-36), then the preview card.
    async fn write(
        app: &AppHandle,
        target: Target,
        said: Said,
    ) -> (crate::voice_commands::Step, CommandView) {
        use tracing::Instrument;
        let by = said.agent.as_deref();
        crate::runtime::show_command_notice(app, writing());
        let cards = OpenCards::default();
        // The Draft's trace (R-33): press to card, the read and the answer as its spans.
        let root = draft_root();
        let prepared = hyperme_core::approval::within(
            DEADLINE,
            &cards,
            prepare(app, &target, by, &cards).instrument(root.clone()),
        )
        .await
        .unwrap_or(Err(Prepare::TooLong));
        match &prepared {
            Err(Prepare::TooLong) => {
                root.record("outcome", "failed");
                root.record("error_kind", "deadline");
            }
            Err(Prepare::Not(_)) => {
                root.record("outcome", "failed");
                root.record("error_kind", "setup");
            }
            // `draft::prepare` recorded its own outcome and logged its failure by kind.
            _ => {}
        }
        // The switch went off meanwhile, or the chat went: the answer is not used (R-2).
        let still = stands(app, by, &target.account);
        let place = match still.and_then(|()| place(app, &target.account)) {
            Ok(place) => place,
            Err(why) => {
                // The switch went off: no card was shown.
                root.record("outcome", "dropped");
                return ended(
                    app,
                    said,
                    End::Dropped,
                    failed_view("No draft", &why, false),
                );
            }
        };
        let label = label_of(&target.account).to_owned();
        match prepared {
            Ok((
                _,
                Prepared {
                    answer: Answer::NoReplyNeeded,
                    fields,
                    thread,
                },
            )) => {
                // #654: nothing to save; the command ends and the panel says so, with Close.
                let view = no_reply_view(&fields, &thread, target.sender());
                ended(app, said, End::Done, view)
            }
            Ok((
                connector,
                Prepared {
                    answer: Answer::Reply(body),
                    fields,
                    thread,
                },
            )) => {
                if let Some(chat) = &target.chat {
                    // The last draft shown, in memory only, for "make it shorter" (R-24). Of the
                    // agent's, only that there was one.
                    crate::mail_summary::shown(
                        chat.thread,
                        &crate::mail_summary::mail_of(&target),
                        if chat.agent { "" } else { &body },
                    );
                }
                let card = DraftCard {
                    target,
                    connector,
                    fields,
                    original: body.clone(),
                    body,
                    thread,
                    deep: None,
                };
                let Ok(found) = place.connector() else {
                    root.record("outcome", "failed");
                    root.record("error_kind", "setup");
                    return ended(
                        app,
                        said,
                        End::Failed,
                        failed_view("No draft", "The connector went away", false),
                    );
                };
                let view = card_view(&card, found, &place.entry);
                let view = offered(view, &card, &place.config);
                (mail(Step::Card(Box::new(card)), said), view)
            }
            Err(Prepare::TooLong) => (
                mail(Step::Failed(target), said),
                failed_view("Took too long", "The draft was not written in time", true),
            ),
            Err(Prepare::Not(why)) => (
                mail(Step::Failed(target), said),
                failed_view("No draft", &why, true),
            ),
            Err(Prepare::Error(error)) => {
                // `draft::prepare` logged it by its kind only, never a body (R-30).
                let line = error.words(&label);
                if error.retry() {
                    (
                        mail(Step::Failed(target), said),
                        failed_view("No draft", &line, true),
                    )
                } else {
                    ended(
                        app,
                        said,
                        End::Failed,
                        failed_view("No draft", &line, false),
                    )
                }
            }
        }
    }

    enum Prepare {
        TooLong,
        /// The app could not start: no key, no server. Its words hold no mail text.
        Not(String),
        Error(PrepareError),
    }

    /// The read and the reply, with Gmail's approval card counted open while it shows.
    async fn prepare(
        app: &AppHandle,
        target: &Target,
        by: Option<&By>,
        cards: &OpenCards,
    ) -> Result<(String, Prepared), Prepare> {
        match crate::numbered::number() {
            85 | 86 => {
                let place = place(app, &target.account).map_err(Prepare::Not)?;
                let (caller, pull) = mail_caller(app, &place, &target.account, cards, false)
                    .map_err(Prepare::Not)?;
                let live = crate::runtime::live_providers(app).ok_or_else(|| {
                    Prepare::Not(
                        "Drafts need the speech and cleanup keys; add them in Settings".to_owned(),
                    )
                })?;
                // Mail goes to the email task's model alone, never a fallback (R-28; spec 560, R-23).
                let task = place.config.task(hyperme_core::config::Task::Email);
                let model = hyperme_providers::any::task_model(
                    &place.config,
                    &task,
                    &crate::settings::provider_keychain(),
                    &live.cleanup,
                )
                .map_err(|e| Prepare::Not(e.message))?;
                record_task(
                    &tracing::Span::current(),
                    &task.provider,
                    task.reasoning.as_deref(),
                );
                let (cached, fallback, today) = cached(app, target);
                // Asked in Chat (spec 381 R-15, R-24): the follow-up as the user's words, the earlier
                // turns and the last draft as data.
                let last = target.chat.as_ref().filter(|c| !c.agent).and_then(|c| {
                    crate::mail_summary::last_draft(c.thread, &crate::mail_summary::mail_of(target))
                });
                let last = last.as_ref().map(|l| l.text.as_str());
                let inputs = target.inputs(&cached, &fallback, today, last);
                // Drafts switched off for this account while it is written stop it at its next step
                // (issue 639): no more mail is read and nothing more goes to the model.
                let account = &target.account;
                let go_on = || may_draft_now(app, account) || stands(app, by, account).is_ok();
                let ready = draft::prepare(
                    &draft::WhileAllowed::new(&caller, &go_on),
                    &draft::WhileAllowed::new(&model, &go_on),
                    pull,
                    inputs,
                )
                .await
                .map_err(Prepare::Error)?;
                Ok((place.entry.connector.clone(), ready))
            }
            87 | 88 => {
                let place = place(app, &target.account).map_err(Prepare::Not)?;
                let (caller, pull) = mail_caller(app, &place, &target.account, cards, false)
                    .map_err(Prepare::Not)?;
                let live = crate::runtime::live_providers(app).ok_or_else(|| {
                    Prepare::Not(
                        "Drafts need the speech and cleanup keys; add them in Settings".to_owned(),
                    )
                })?;
                // Mail goes to the email task's model alone, never a fallback (R-28; spec 560, R-23).
                let task = place.config.task(hyperme_core::config::Task::Email);
                let model = hyperme_providers::any::task_model(
                    &place.config,
                    &task,
                    &crate::settings::provider_keychain(),
                    &live.cleanup,
                )
                .map_err(|e| Prepare::Not(e.message))?;
                record_task(
                    &tracing::Span::current(),
                    &task.provider,
                    task.reasoning.as_deref(),
                );
                let (cached, fallback, today) = cached(app, target);
                // Asked in Chat (spec 381 R-15, R-24): the follow-up as the user's words, the earlier
                // turns and the last draft as data.
                let last = target.chat.as_ref().filter(|c| c.agent).and_then(|c| {
                    crate::mail_summary::last_draft(c.thread, &crate::mail_summary::mail_of(target))
                });
                let last = last.as_ref().map(|l| l.text.as_str());
                let inputs = target.inputs(&cached, &fallback, today, last);
                // Drafts switched off for this account while it is written stop it at its next step
                // (issue 639): no more mail is read and nothing more goes to the model.
                let account = &target.account;
                let go_on = || may_draft_now(app, account) && stands(app, by, account).is_ok();
                let ready = draft::prepare(
                    &draft::WhileAllowed::new(&caller, &go_on),
                    &draft::WhileAllowed::new(&model, &go_on),
                    pull,
                    inputs,
                )
                .await
                .map_err(Prepare::Error)?;
                Ok((place.entry.connector.clone(), ready))
            }
            _ => {
                let place = place(app, &target.account).map_err(Prepare::Not)?;
                let (caller, pull) = mail_caller(app, &place, &target.account, cards, false)
                    .map_err(Prepare::Not)?;
                let live = crate::runtime::live_providers(app).ok_or_else(|| {
                    Prepare::Not(
                        "Drafts need the speech and cleanup keys; add them in Settings".to_owned(),
                    )
                })?;
                // Mail goes to the email task's model alone, never a fallback (R-28; spec 560, R-23).
                let task = place.config.task(hyperme_core::config::Task::Email);
                let model = hyperme_providers::any::task_model(
                    &place.config,
                    &task,
                    &crate::settings::provider_keychain(),
                    &live.cleanup,
                )
                .map_err(|e| Prepare::Not(e.message))?;
                record_task(
                    &tracing::Span::current(),
                    &task.provider,
                    task.reasoning.as_deref(),
                );
                let (cached, fallback, today) = cached(app, target);
                // Asked in Chat (spec 381 R-15, R-24): the follow-up as the user's words, the earlier
                // turns and the last draft as data.
                let last = target.chat.as_ref().filter(|c| !c.agent).and_then(|c| {
                    crate::mail_summary::last_draft(c.thread, &crate::mail_summary::mail_of(target))
                });
                let last = last.as_ref().map(|l| l.text.as_str());
                let inputs = target.inputs(&cached, &fallback, today, last);
                // Drafts switched off for this account while it is written stop it at its next step
                // (issue 639): no more mail is read and nothing more goes to the model.
                let account = &target.account;
                let go_on = || may_draft_now(app, account) && stands(app, by, account).is_ok();
                let ready = draft::prepare(
                    &draft::WhileAllowed::new(&caller, &go_on),
                    &draft::WhileAllowed::new(&model, &go_on),
                    pull,
                    inputs,
                )
                .await
                .map_err(Prepare::Error)?;
                Ok((place.entry.connector.clone(), ready))
            }
        }
    }

    /// What the Mac knows before the thread is read: the account's cached threads, this one's
    /// subject among them, and today's date.
    pub(crate) fn cached(
        app: &AppHandle,
        target: &Target,
    ) -> (Vec<hyperme_core::sync::MailMeta>, String, time::Date) {
        use hyperme_core::schedule::Zone;
        use hyperme_core::scheduler::Clock;
        use hyperme_platform::presence::MacClock;
        let cached = crate::tasks::shared_store(app)
            .and_then(|store| store.all(Some(&target.account)).ok())
            .unwrap_or_default();
        let fallback = cached
            .iter()
            .find(|t| t.id == target.thread)
            .map(|t| t.subject.clone())
            .unwrap_or_default();
        let now = MacClock.now();
        let today = now.to_offset(MacClock.offset_at(now)).date();
        (cached, fallback, today)
    }

    /// The thread read of `account` through `place`, whose server approvals show Gmail's card
    /// and count as open in `cards` (R-14, R-14a): the Draft's and the summary's (spec 381 slice
    /// 5) one way to read a thread. With `search`, the caller runs the mail pull's search tool
    /// instead, for a summary's search when nothing cached matches (issue 644, AC-8).
    pub(crate) fn mail_caller<'p>(
        app: &AppHandle,
        place: &'p Place,
        account: &str,
        cards: &OpenCards,
        search: bool,
    ) -> Result<
        (
            hyperme_providers::mcp::McpCaller,
            &'p hyperme_core::registry::Pull,
        ),
        String,
    > {
        let connector = place.connector()?;
        let pull = hyperme_core::mail::thread_reader(&place.registry, &place.entry.connector)
            .ok_or("This account cannot read a thread")?;
        let remote =
            crate::tasks::account_server(app, &place.entry.connector, &pull.server, account)?;
        let tool = if search {
            pull.tool.clone()
        } else {
            pull.body_tool.clone().unwrap_or_default()
        };
        let approver = cards.approver(Arc::new(DraftApprover {
            app: app.clone(),
            who: format!("{} · {}", connector.name, place.entry.label),
        }));
        let caller = hyperme_providers::mcp::McpCaller::new(vec![remote], vec![tool])
            .with_approver(approver);
        Ok((caller, pull))
    }

    /// Connector settings were saved (issue 639, spec 577 R-15b): each open Draft whose account
    /// may no longer draft ends ([`draft::may_draft`], from the saved settings alone). With the
    /// settings unreadable, nothing is ended: Save checks again anyway.
    pub fn drafts_changed(app: &AppHandle) {
        let (Ok(config), Ok(registry)) = (
            crate::runtime::config(app),
            crate::tasks::connector_registry(app),
        ) else {
            tracing::warn!("drafts: settings unreadable after a connector change");
            return;
        };
        let accounts = &config.connectors.accounts;
        crate::runtime::end_drafts_of(app, |account| {
            draft::may_draft(&registry, accounts, account)
        });
    }

    /// Whether `account` may still draft, from the settings as they are now (issue 639): the
    /// Draft's write asks it at each step, and Save right before Gmail is called and when
    /// Gmail's approval is answered.
    pub(crate) fn may_draft_now(settings: &impl crate::tasks::LiveSettings, account: &str) -> bool {
        match (settings.config(), settings.registry()) {
            (Ok(config), Ok(registry)) => {
                draft::may_draft(&registry, &config.connectors.accounts, account)
            }
            _ => false,
        }
    }

    /// Save's [`may_draft_now`], with the card's words when it says no.
    fn still_saving(
        settings: &(impl crate::tasks::LiveSettings + Clone + Send + Sync + 'static),
        account: &str,
    ) -> hyperme_providers::actions::StillAllowed {
        let (settings, account) = (settings.clone(), account.to_owned());
        Arc::new(move || {
            if may_draft_now(&settings, &account) {
                Ok(())
            } else {
                Err(format!(
                    "Drafts are off for {}: nothing was saved",
                    label_of(&account)
                ))
            }
        })
    }

    /// The main key or button of a Draft's card.
    pub async fn main(
        app: &AppHandle,
        step: Step,
        said: Option<Said>,
    ) -> Option<(crate::voice_commands::Step, CommandView)> {
        let (step, said) = pressed(step, said, crate::tasks::tasks_open_meeting)?;
        match step {
            Step::ReadFirst(target) | Step::Failed(target) => {
                // Spec 577 R-15c: the write's result carries its id, checked when it is armed.
                // R-5: with another write in flight, its writing state comes back instead.
                let Some(id) = crate::runtime::draft_write_begins(app, &target.account) else {
                    crate::voice_commands::ended(app, End::Dropped, &said, None);
                    let mut view = crate::runtime::writing_view(app);
                    view.note = Some(ALREADY_OPEN.to_owned());
                    return Some((crate::voice_commands::Step::Notice(None), view));
                };
                let (step, mut view) = write(app, target, said).await;
                view.write = std::num::NonZeroU64::new(id);
                Some((step, view))
            }
            Step::DraftsOff => {
                crate::voice_commands::ended(app, End::Failed, &said, None);
                crate::settings::open(app, "connectors");
                None
            }
            // Opened by `pressed`.
            Step::Saved(_) => None,
            Step::Card(card) => Some(save(app, *card, said).await),
            Step::Start(target) => Some(requested(app, target, said).await),
            Step::Pick(choices) => {
                // ↵ on a choice card picks nothing: the same card again.
                let view = crate::mail_summary::choose_view(&choices);
                Some((mail(Step::Pick(choices), said), view))
            }
            Step::Summary(plan) => crate::mail_summary::summarize(app, *plan, said).await,
            Step::Deep(step) => crate::deep_draft::main(app, step, said).await,
        }
    }

    /// ↵ on the preview: the one write, never repeated (R-20).
    async fn save(
        app: &AppHandle,
        card: DraftCard,
        said: Said,
    ) -> (crate::voice_commands::Step, CommandView) {
        match crate::numbered::number() {
            89 => {
                use hyperme_providers::actions::{
                    ActionError, DRAFT_MAY_HAVE_SAVED, DRAFT_WRITE_LIMIT, DraftEnd,
                };
                let not_saved = |app: &AppHandle, said: Said, line: &str| {
                    let mut said = said;
                    said.steps.push("Not saved".to_owned());
                    ended(
                        app,
                        said,
                        End::Failed,
                        failed_view("Draft not saved", line, false),
                    )
                };
                // Nothing may have changed since the card: the switch, the account, the tool (R-2).
                let place = match place(app, &card.target.account) {
                    Ok(place) => place,
                    Err(_) if said.agent.is_some() => return not_saved(app, said, ACCOUNT_CHANGED),
                    Err(why) => return not_saved(app, said, &format!("Nothing was saved: {why}")),
                };
                let connector = match place.connector() {
                    Ok(c) => c,
                    Err(why) => return not_saved(app, said, &why),
                };
                let server = match crate::tasks::account_server(
                    app,
                    &card.connector,
                    connector
                        .actions
                        .iter()
                        .find(|a| a.tool == CREATE_DRAFT)
                        .and_then(|a| a.server.as_deref())
                        .unwrap_or("gmail"),
                    &card.target.account,
                ) {
                    Ok(server) => server,
                    Err(why) => return not_saved(app, said, &why),
                };
                crate::runtime::show_command_notice(app, saving());
                let approver = Arc::new(DraftApprover {
                    app: app.clone(),
                    who: format!("{} · {}", connector.name, place.entry.label),
                });
                // Of the agent's, its chat and its account too (spec 922, slice 7, decision 9).
                let still = still_saving(app, &card.target.account);
                let (by, on, account) =
                    (said.agent.clone(), app.clone(), card.target.account.clone());
                let still: hyperme_providers::actions::StillAllowed =
                    Arc::new(move || stands(&on, by.as_deref(), &account).and_then(|()| still()));
                let end = write_draft(
                    &server,
                    connector,
                    &place.entry,
                    &card,
                    &hyperme_providers::actions::Pressed,
                    approver,
                    DRAFT_WRITE_LIMIT,
                    still,
                )
                .await;
                let end = match end {
                    // Of the agent's: it may have reached Gmail before the connection failed.
                    Err(ActionError::Connector(ConnectorError::Transport(_))) if false => {
                        Err(ActionError::TimedOut(DRAFT_MAY_HAVE_SAVED.to_owned()))
                    }
                    end => end,
                };
                let (outcome, mut said) = said_after(said, &end);
                if let (Some(prepared), Ok(DraftEnd::Saved { .. })) = (&mut said.agent, &end) {
                    prepared.ended = Some(Ended::Saved);
                }
                match end {
                    Ok(DraftEnd::Saved { .. }) => {
                        // ↵ Open in Gmail opens the thread in its own account, as Reply does (R-20,
                        // #609); Gmail's own link for the draft names no account.
                        let link = thread_link_of(app, &place, &card).ok();
                        // The thread keeps the line, never the draft (R-24).
                        crate::mail_summary::saved(app, &card.target);
                        crate::voice_commands::ended(app, outcome, &said, None);
                        let view = saved_view(&card.target.account, link.as_deref());
                        (
                            crate::voice_commands::Step::Mail {
                                step: Step::Saved(link),
                                said: None,
                            },
                            view,
                        )
                    }
                    Ok(DraftEnd::Dropped) => {
                        if let Some(chat) = &card.target.chat {
                            crate::mail_summary::note(app, chat, crate::mail_summary::DROPPED);
                        }
                        ended(
                            app,
                            said,
                            outcome,
                            notice("Nothing was saved", vec![], None),
                        )
                    }
                    Err(ActionError::TimedOut(line)) => {
                        ended(app, said, outcome, failed_view("Draft", &line, false))
                    }
                    Err(why) => ended(
                        app,
                        said,
                        outcome,
                        failed_view("Draft not saved", &why.to_string(), false),
                    ),
                }
            }
            90 => {
                use hyperme_providers::actions::{
                    ActionError, DRAFT_MAY_HAVE_SAVED, DRAFT_WRITE_LIMIT, DraftEnd,
                };
                let not_saved = |app: &AppHandle, said: Said, line: &str| {
                    let mut said = said;
                    said.steps.push("Not saved".to_owned());
                    ended(
                        app,
                        said,
                        End::Failed,
                        failed_view("Draft not saved", line, false),
                    )
                };
                // Nothing may have changed since the card: the switch, the account, the tool (R-2).
                let place = match place(app, &card.target.account) {
                    Ok(place) => place,
                    Err(_) if said.agent.is_some() => return not_saved(app, said, ACCOUNT_CHANGED),
                    Err(why) => return not_saved(app, said, &format!("Nothing was saved: {why}")),
                };
                let connector = match place.connector() {
                    Ok(c) => c,
                    Err(why) => return not_saved(app, said, &why),
                };
                let server = match crate::tasks::account_server(
                    app,
                    &card.connector,
                    connector
                        .actions
                        .iter()
                        .find(|a| a.tool == CREATE_DRAFT)
                        .and_then(|a| a.server.as_deref())
                        .unwrap_or("gmail"),
                    &card.target.account,
                ) {
                    Ok(server) => server,
                    Err(why) => return not_saved(app, said, &why),
                };
                crate::runtime::show_command_notice(app, saving());
                let approver = Arc::new(DraftApprover {
                    app: app.clone(),
                    who: format!("{} · {}", connector.name, place.entry.label),
                });
                // Of the agent's, its chat and its account too (spec 922, slice 7, decision 9).
                let still = still_saving(app, &card.target.account);
                let (by, on, account) =
                    (said.agent.clone(), app.clone(), card.target.account.clone());
                let still: hyperme_providers::actions::StillAllowed =
                    Arc::new(move || stands(&on, by.as_deref(), &account).and_then(|()| still()));
                let end = write_draft(
                    &server,
                    connector,
                    &place.entry,
                    &card,
                    &hyperme_providers::actions::Pressed,
                    approver,
                    DRAFT_WRITE_LIMIT,
                    still,
                )
                .await;
                let end = match end {
                    // Of the agent's: it may have reached Gmail before the connection failed.
                    Err(ActionError::Connector(ConnectorError::Transport(_))) if true => {
                        Err(ActionError::TimedOut(DRAFT_MAY_HAVE_SAVED.to_owned()))
                    }
                    end => end,
                };
                let (outcome, mut said) = said_after(said, &end);
                if let (Some(prepared), Ok(DraftEnd::Saved { .. })) = (&mut said.agent, &end) {
                    prepared.ended = Some(Ended::Saved);
                }
                match end {
                    Ok(DraftEnd::Saved { .. }) => {
                        // ↵ Open in Gmail opens the thread in its own account, as Reply does (R-20,
                        // #609); Gmail's own link for the draft names no account.
                        let link = thread_link_of(app, &place, &card).ok();
                        // The thread keeps the line, never the draft (R-24).
                        crate::mail_summary::saved(app, &card.target);
                        crate::voice_commands::ended(app, outcome, &said, None);
                        let view = saved_view(&card.target.account, link.as_deref());
                        (
                            crate::voice_commands::Step::Mail {
                                step: Step::Saved(link),
                                said: None,
                            },
                            view,
                        )
                    }
                    Ok(DraftEnd::Dropped) => {
                        if let Some(chat) = &card.target.chat {
                            crate::mail_summary::note(app, chat, crate::mail_summary::DROPPED);
                        }
                        ended(
                            app,
                            said,
                            outcome,
                            notice("Nothing was saved", vec![], None),
                        )
                    }
                    Err(ActionError::TimedOut(line)) => {
                        ended(app, said, outcome, failed_view("Draft", &line, false))
                    }
                    Err(why) => ended(
                        app,
                        said,
                        outcome,
                        failed_view("Draft not saved", &why.to_string(), false),
                    ),
                }
            }
            100 => {
                use hyperme_providers::actions::{
                    ActionError, DRAFT_MAY_HAVE_SAVED, DRAFT_WRITE_LIMIT, DraftEnd,
                };
                let not_saved = |app: &AppHandle, said: Said, line: &str| {
                    let mut said = said;
                    said.steps.push("Not saved".to_owned());
                    ended(
                        app,
                        said,
                        End::Failed,
                        failed_view("Draft not saved", line, false),
                    )
                };
                // Nothing may have changed since the card: the switch, the account, the tool (R-2).
                let place = match place(app, &card.target.account) {
                    Ok(place) => place,
                    Err(_) if true => return not_saved(app, said, ACCOUNT_CHANGED),
                    Err(why) => return not_saved(app, said, &format!("Nothing was saved: {why}")),
                };
                let connector = match place.connector() {
                    Ok(c) => c,
                    Err(why) => return not_saved(app, said, &why),
                };
                let server = match crate::tasks::account_server(
                    app,
                    &card.connector,
                    connector
                        .actions
                        .iter()
                        .find(|a| a.tool == CREATE_DRAFT)
                        .and_then(|a| a.server.as_deref())
                        .unwrap_or("gmail"),
                    &card.target.account,
                ) {
                    Ok(server) => server,
                    Err(why) => return not_saved(app, said, &why),
                };
                crate::runtime::show_command_notice(app, saving());
                let approver = Arc::new(DraftApprover {
                    app: app.clone(),
                    who: format!("{} · {}", connector.name, place.entry.label),
                });
                // Of the agent's, its chat and its account too (spec 922, slice 7, decision 9).
                let still = still_saving(app, &card.target.account);
                let (by, on, account) =
                    (said.agent.clone(), app.clone(), card.target.account.clone());
                let still: hyperme_providers::actions::StillAllowed =
                    Arc::new(move || stands(&on, by.as_deref(), &account).and_then(|()| still()));
                let end = write_draft(
                    &server,
                    connector,
                    &place.entry,
                    &card,
                    &hyperme_providers::actions::Pressed,
                    approver,
                    DRAFT_WRITE_LIMIT,
                    still,
                )
                .await;
                let end = match end {
                    // Of the agent's: it may have reached Gmail before the connection failed.
                    Err(ActionError::Connector(ConnectorError::Transport(_)))
                        if said.agent.is_some() =>
                    {
                        Err(ActionError::TimedOut(DRAFT_MAY_HAVE_SAVED.to_owned()))
                    }
                    end => end,
                };
                let (outcome, mut said) = said_after(said, &end);
                if let (Some(prepared), Ok(DraftEnd::Saved { .. })) = (&mut said.agent, &end) {
                    prepared.ended = Some(Ended::Saved);
                }
                match end {
                    Ok(DraftEnd::Saved { .. }) => {
                        // ↵ Open in Gmail opens the thread in its own account, as Reply does (R-20,
                        // #609); Gmail's own link for the draft names no account.
                        let link = thread_link_of(app, &place, &card).ok();
                        // The thread keeps the line, never the draft (R-24).
                        crate::mail_summary::saved(app, &card.target);
                        crate::voice_commands::ended(app, outcome, &said, None);
                        let view = saved_view(&card.target.account, link.as_deref());
                        (
                            crate::voice_commands::Step::Mail {
                                step: Step::Saved(link),
                                said: None,
                            },
                            view,
                        )
                    }
                    Ok(DraftEnd::Dropped) => {
                        if let Some(chat) = &card.target.chat {
                            crate::mail_summary::note(app, chat, crate::mail_summary::DROPPED);
                        }
                        ended(
                            app,
                            said,
                            outcome,
                            notice("Nothing was saved", vec![], None),
                        )
                    }
                    Err(ActionError::TimedOut(line)) => {
                        ended(app, said, outcome, failed_view("Draft", &line, false))
                    }
                    Err(why) => ended(
                        app,
                        said,
                        outcome,
                        failed_view("Draft not saved", &why.to_string(), false),
                    ),
                }
            }
            101 => {
                use hyperme_providers::actions::{
                    ActionError, DRAFT_MAY_HAVE_SAVED, DRAFT_WRITE_LIMIT, DraftEnd,
                };
                let not_saved = |app: &AppHandle, said: Said, line: &str| {
                    let mut said = said;
                    said.steps.push("Not saved".to_owned());
                    ended(
                        app,
                        said,
                        End::Failed,
                        failed_view("Draft not saved", line, false),
                    )
                };
                // Nothing may have changed since the card: the switch, the account, the tool (R-2).
                let place = match place(app, &card.target.account) {
                    Ok(place) => place,
                    Err(_) if false => return not_saved(app, said, ACCOUNT_CHANGED),
                    Err(why) => return not_saved(app, said, &format!("Nothing was saved: {why}")),
                };
                let connector = match place.connector() {
                    Ok(c) => c,
                    Err(why) => return not_saved(app, said, &why),
                };
                let server = match crate::tasks::account_server(
                    app,
                    &card.connector,
                    connector
                        .actions
                        .iter()
                        .find(|a| a.tool == CREATE_DRAFT)
                        .and_then(|a| a.server.as_deref())
                        .unwrap_or("gmail"),
                    &card.target.account,
                ) {
                    Ok(server) => server,
                    Err(why) => return not_saved(app, said, &why),
                };
                crate::runtime::show_command_notice(app, saving());
                let approver = Arc::new(DraftApprover {
                    app: app.clone(),
                    who: format!("{} · {}", connector.name, place.entry.label),
                });
                // Of the agent's, its chat and its account too (spec 922, slice 7, decision 9).
                let still = still_saving(app, &card.target.account);
                let (by, on, account) =
                    (said.agent.clone(), app.clone(), card.target.account.clone());
                let still: hyperme_providers::actions::StillAllowed =
                    Arc::new(move || stands(&on, by.as_deref(), &account).and_then(|()| still()));
                let end = write_draft(
                    &server,
                    connector,
                    &place.entry,
                    &card,
                    &hyperme_providers::actions::Pressed,
                    approver,
                    DRAFT_WRITE_LIMIT,
                    still,
                )
                .await;
                let end = match end {
                    // Of the agent's: it may have reached Gmail before the connection failed.
                    Err(ActionError::Connector(ConnectorError::Transport(_)))
                        if said.agent.is_some() =>
                    {
                        Err(ActionError::TimedOut(DRAFT_MAY_HAVE_SAVED.to_owned()))
                    }
                    end => end,
                };
                let (outcome, mut said) = said_after(said, &end);
                if let (Some(prepared), Ok(DraftEnd::Saved { .. })) = (&mut said.agent, &end) {
                    prepared.ended = Some(Ended::Saved);
                }
                match end {
                    Ok(DraftEnd::Saved { .. }) => {
                        // ↵ Open in Gmail opens the thread in its own account, as Reply does (R-20,
                        // #609); Gmail's own link for the draft names no account.
                        let link = thread_link_of(app, &place, &card).ok();
                        // The thread keeps the line, never the draft (R-24).
                        crate::mail_summary::saved(app, &card.target);
                        crate::voice_commands::ended(app, outcome, &said, None);
                        let view = saved_view(&card.target.account, link.as_deref());
                        (
                            crate::voice_commands::Step::Mail {
                                step: Step::Saved(link),
                                said: None,
                            },
                            view,
                        )
                    }
                    Ok(DraftEnd::Dropped) => {
                        if let Some(chat) = &card.target.chat {
                            crate::mail_summary::note(app, chat, crate::mail_summary::DROPPED);
                        }
                        ended(
                            app,
                            said,
                            outcome,
                            notice("Nothing was saved", vec![], None),
                        )
                    }
                    Err(ActionError::TimedOut(line)) => {
                        ended(app, said, outcome, failed_view("Draft", &line, false))
                    }
                    Err(why) => ended(
                        app,
                        said,
                        outcome,
                        failed_view("Draft not saved", &why.to_string(), false),
                    ),
                }
            }
            _ => {
                use hyperme_providers::actions::{
                    ActionError, DRAFT_MAY_HAVE_SAVED, DRAFT_WRITE_LIMIT, DraftEnd,
                };
                let not_saved = |app: &AppHandle, said: Said, line: &str| {
                    let mut said = said;
                    said.steps.push("Not saved".to_owned());
                    ended(
                        app,
                        said,
                        End::Failed,
                        failed_view("Draft not saved", line, false),
                    )
                };
                // Nothing may have changed since the card: the switch, the account, the tool (R-2).
                let place = match place(app, &card.target.account) {
                    Ok(place) => place,
                    Err(_) if said.agent.is_some() => return not_saved(app, said, ACCOUNT_CHANGED),
                    Err(why) => return not_saved(app, said, &format!("Nothing was saved: {why}")),
                };
                let connector = match place.connector() {
                    Ok(c) => c,
                    Err(why) => return not_saved(app, said, &why),
                };
                let server = match crate::tasks::account_server(
                    app,
                    &card.connector,
                    connector
                        .actions
                        .iter()
                        .find(|a| a.tool == CREATE_DRAFT)
                        .and_then(|a| a.server.as_deref())
                        .unwrap_or("gmail"),
                    &card.target.account,
                ) {
                    Ok(server) => server,
                    Err(why) => return not_saved(app, said, &why),
                };
                crate::runtime::show_command_notice(app, saving());
                let approver = Arc::new(DraftApprover {
                    app: app.clone(),
                    who: format!("{} · {}", connector.name, place.entry.label),
                });
                // Of the agent's, its chat and its account too (spec 922, slice 7, decision 9).
                let still = still_saving(app, &card.target.account);
                let (by, on, account) =
                    (said.agent.clone(), app.clone(), card.target.account.clone());
                let still: hyperme_providers::actions::StillAllowed =
                    Arc::new(move || stands(&on, by.as_deref(), &account).and_then(|()| still()));
                let end = write_draft(
                    &server,
                    connector,
                    &place.entry,
                    &card,
                    &hyperme_providers::actions::Pressed,
                    approver,
                    DRAFT_WRITE_LIMIT,
                    still,
                )
                .await;
                let end = match end {
                    // Of the agent's: it may have reached Gmail before the connection failed.
                    Err(ActionError::Connector(ConnectorError::Transport(_)))
                        if said.agent.is_some() =>
                    {
                        Err(ActionError::TimedOut(DRAFT_MAY_HAVE_SAVED.to_owned()))
                    }
                    end => end,
                };
                let (outcome, mut said) = said_after(said, &end);
                if let (Some(prepared), Ok(DraftEnd::Saved { .. })) = (&mut said.agent, &end) {
                    prepared.ended = Some(Ended::Saved);
                }
                match end {
                    Ok(DraftEnd::Saved { .. }) => {
                        // ↵ Open in Gmail opens the thread in its own account, as Reply does (R-20,
                        // #609); Gmail's own link for the draft names no account.
                        let link = thread_link_of(app, &place, &card).ok();
                        // The thread keeps the line, never the draft (R-24).
                        crate::mail_summary::saved(app, &card.target);
                        crate::voice_commands::ended(app, outcome, &said, None);
                        let view = saved_view(&card.target.account, link.as_deref());
                        (
                            crate::voice_commands::Step::Mail {
                                step: Step::Saved(link),
                                said: None,
                            },
                            view,
                        )
                    }
                    Ok(DraftEnd::Dropped) => {
                        if let Some(chat) = &card.target.chat {
                            crate::mail_summary::note(app, chat, crate::mail_summary::DROPPED);
                        }
                        ended(
                            app,
                            said,
                            outcome,
                            notice("Nothing was saved", vec![], None),
                        )
                    }
                    Err(ActionError::TimedOut(line)) => {
                        ended(app, said, outcome, failed_view("Draft", &line, false))
                    }
                    Err(why) => ended(
                        app,
                        said,
                        outcome,
                        failed_view("Draft not saved", &why.to_string(), false),
                    ),
                }
            }
        }
    }

    /// The one write after ↵ (R-20), under its own `draft_write` trace with its outcome and
    /// kind (R-33); a failure is logged by its kind alone, never the server's words (R-30).
    #[allow(clippy::too_many_arguments)]
    pub async fn write_draft<C: hyperme_providers::actions::Confirmer + Sync>(
        server: &hyperme_providers::mcp::RemoteServer,
        connector: &hyperme_core::registry::Connector,
        account: &hyperme_core::connector_settings::AccountEntry,
        card: &DraftCard,
        confirmer: &C,
        approver: Arc<dyn Approver>,
        limit: Duration,
        still: hyperme_providers::actions::StillAllowed,
    ) -> Result<hyperme_providers::actions::DraftEnd, hyperme_providers::actions::ActionError> {
        use hyperme_providers::actions::{DraftEnd, run_draft};
        // The root times the write by its own life and has no child spans, so the write runs
        // outside it: a connection the write opens keeps no handle on it, and the trace closes
        // when the write ends, not when the server goes.
        let root = tracing::info_span!(
            hyperme_core::trace::DRAFT_WRITE,
            outcome = tracing::field::Empty,
            error_kind = tracing::field::Empty,
        );
        let end = run_draft(
            server,
            connector,
            account,
            draft::arguments(&card.fields, &card.body),
            confirmer,
            approver,
            limit,
            still,
        )
        .await;
        match &end {
            Ok(DraftEnd::Saved { .. }) => root.record("outcome", "saved"),
            Ok(DraftEnd::Dropped) => root.record("outcome", "dropped"),
            Err(why) => {
                tracing::warn!("draft write: {}", write_kind(why));
                root.record("error_kind", write_kind(why));
                root.record("outcome", "failed")
            }
        };
        end
    }

    /// How a Draft's write ends in the command log (R-32): the outcome and the step it adds,
    /// and the draft's link when saved; never the server's words or the draft.
    pub fn said_after(
        mut said: Said,
        end: &Result<hyperme_providers::actions::DraftEnd, hyperme_providers::actions::ActionError>,
    ) -> (End, Said) {
        use hyperme_providers::actions::{ActionError, DraftEnd};
        let outcome = match end {
            Ok(DraftEnd::Saved { link }) => {
                said.steps.push("Saved after ↵".to_owned());
                said.link.clone_from(link);
                End::Confirmed
            }
            Ok(DraftEnd::Dropped) => End::Dropped,
            Err(ActionError::TimedOut(_)) => {
                said.steps.push("No answer in time".to_owned());
                End::Failed
            }
            Err(_) => {
                said.steps.push("Not saved".to_owned());
                End::Failed
            }
        };
        (outcome, said)
    }

    /// The kind of a write's failure, for the log.
    fn write_kind(error: &hyperme_providers::actions::ActionError) -> &'static str {
        use hyperme_providers::actions::ActionError;
        match error {
            ActionError::Refused(_) => "refused",
            ActionError::Connector(_) => "connector",
            ActionError::TimedOut(_) => "timed_out",
        }
    }

    /// Gmail's approval card for a Draft (spec 166): the card lives in Settings, so Settings
    /// opens first when it is closed, then the interactive approver asks.
    struct DraftApprover {
        app: AppHandle,
        who: String,
    }

    impl Approver for DraftApprover {
        fn answer(&self, ask: ApprovalAsk) -> ApprovalFuture<'_> {
            Box::pin(async move {
                if !crate::settings::is_open() {
                    crate::settings::open(&self.app, "connectors");
                    for _ in 0..50 {
                        if crate::settings::is_open() {
                            break;
                        }
                        tokio::time::sleep(Duration::from_millis(100)).await;
                    }
                }
                if !crate::settings::is_open() {
                    return Approval::NoAnswer;
                }
                crate::approvals::UiApprover {
                    app: self.app.clone(),
                    who: self.who.clone(),
                    what: "Mail".to_owned(),
                    read: false,
                }
                .answer(ask)
                .await
            })
        }
    }

    /// The card again after an Edit, from the arguments ↵ will now send (R-18).
    pub fn rebuilt(app: &AppHandle, card: &DraftCard) -> Result<CommandView, String> {
        let place = place(app, &card.target.account)?;
        let view = card_view(card, place.connector()?, &place.entry);
        Ok(offered(view, card, &place.config))
    }

    /// Open the thread in Gmail, from ⌘K on the card (R-18): the mail pull's link for it.
    pub fn open_thread(app: &AppHandle, card: &DraftCard) -> Result<(), String> {
        let place = place(app, &card.target.account)?;
        crate::tasks::tasks_open_meeting(thread_link_of(app, &place, card)?)
    }

    /// The draft's thread in Gmail from the mail pull's link, in the thread's own account: what
    /// ⌘K's Open in Gmail (R-18) and the saved card's ↵ (R-20, #609) open.
    fn thread_link_of(app: &AppHandle, place: &Place, card: &DraftCard) -> Result<String, String> {
        place
            .registry
            .get(&card.connector)
            .into_iter()
            .flat_map(|c| c.pulls.iter())
            .find(|p| p.into == "mail")
            .and_then(|p| {
                // The thread's own account (R-5, #452), once its address is known.
                let address = crate::tasks::shared_store(app).and_then(|store| {
                    hyperme_core::mail::account_address(
                        &*store,
                        &card.target.account,
                        p.done_label.as_deref(),
                    )
                });
                hyperme_core::mail::thread_link(
                    p.link.as_deref()?,
                    &card.target.thread,
                    address.as_deref(),
                )
            })
            .filter(|l| l.starts_with(crate::pill::GMAIL_WEB))
            .ok_or_else(|| "This thread has no Gmail link".to_owned())
    }

    /// T-11 AC-2 (#836 item 1): the Draft's checks read the settings file as it is now: the
    /// write's `may_draft_now` and Save's `still_saving` let an account with drafts on go on, and
    /// stop it once its drafts are switched off, Save with the card's words.
    #[cfg(test)]
    mod live_settings {
        use super::{may_draft_now, still_saving};

        const ACCOUNT: &str =
            "[[connectors.accounts]]\nconnector = \"google\"\nlabel = \"personal\"\n";

        #[test]
        fn t11_ac2_the_draft_checks_read_the_settings_file_as_it_is_now() {
            let settings = crate::tasks::SettingsFile::new(
                "t11-drafts",
                &format!("{ACCOUNT}features = [\"gmail\", \"gmail.drafts\"]\n"),
            );
            let saving = still_saving(&settings, "google:personal");
            assert!(may_draft_now(&settings, "google:personal"));
            assert_eq!(saving(), Ok(()));
            assert!(!may_draft_now(&settings, "google:work"));
            settings.rewrite(&format!("{ACCOUNT}features = [\"gmail\"]\n"));
            assert!(!may_draft_now(&settings, "google:personal"));
            assert_eq!(
                saving(),
                Err("Drafts are off for personal: nothing was saved".to_owned())
            );
        }
    }
}

#[cfg(target_os = "macos")]
pub(crate) use app::{Place, cached, mail_caller, may_draft_now, place, requested};
#[cfg(target_os = "macos")]
pub use app::{drafts_changed, main, open_thread, rebuilt, start};
// The save's core, driven by the marker-word test (spec 381 AC-17) against a fake server.
#[cfg(all(test, target_os = "macos"))]
pub(crate) use app::{said_after, write_draft};

#[cfg(test)]
pub(crate) use tests::quick;

#[cfg(test)]
mod tests {
    use super::*;
    use hyperme_core::config::Connectors;
    use hyperme_core::connector_settings::{self as cs, AccountEntry};

    fn account() -> AccountEntry {
        AccountEntry {
            connector: "google".to_owned(),
            label: "personal".to_owned(),
            enabled: true,
            features: vec!["gmail".to_owned(), "gmail.drafts".to_owned()],
            default_repo: None,
            repos: Vec::new(),
            default_destination: None,
            destinations: Vec::new(),
            granted_scopes: None,
            default_events: false,
        }
    }

    fn card(to: &[&str], differs: bool, body: &str) -> DraftCard {
        DraftCard {
            target: Target {
                account: "google:personal".to_owned(),
                thread: "t9".to_owned(),
                chat: None,
            },
            connector: "google".to_owned(),
            fields: ReplyFields {
                to: to.iter().map(|s| (*s).to_owned()).collect(),
                subject: "Re: Invoice 1042".to_owned(),
                reply_to_message_id: Some("m-2".to_owned()),
                reply_to_differs: differs.then(|| to.concat()),
            },
            body: body.to_owned(),
            original: body.to_owned(),
            thread: vec![ThreadMessage {
                sender: "Alex <alex@example.test>".to_owned(),
                body: "Pay at https://pay.example.test/1042".to_owned(),
                ..ThreadMessage::default()
            }],
            deep: None,
        }
    }

    fn view_of(card: &DraftCard) -> DraftView {
        let registry = cs::registry(None, &Connectors::default()).unwrap();
        let view = card_view(card, registry.get("google").unwrap(), &account());
        assert_eq!(view.main.as_deref(), Some("Save draft"));
        assert_eq!(view.step, CommandStep::Confirm);
        assert!(view.second.is_none(), "no Paste as text on a draft");
        *view.draft.unwrap()
    }

    /// AC-6, AC-7, AC-11 (R-12, R-18, R-19): the card shows the account, To, subject and text
    /// from the arguments ↵ sends; the blank is listed for highlighting and ↵ is still offered;
    /// a link from the thread and one from nowhere are marked.
    #[test]
    fn ac6_the_card_shows_what_enter_sends() {
        let view = view_of(&card(
            &["alex@example.test"],
            false,
            "Hi Alex,\n\nPaid via https://pay.example.test/1042 on [date]. See https://x.test/a",
        ));
        assert_eq!(view.account, "Google · personal");
        assert_eq!(view.to, "alex@example.test");
        assert_eq!(view.subject, "Re: Invoice 1042");
        assert!(view.text.starts_with("Hi Alex,"));
        assert_eq!(view.blanks, ["[date]"]);
        assert!(view.ready);
        let marks: Vec<(&str, &str)> = view
            .marks
            .iter()
            .map(|m| (m.text.as_str(), m.words.as_str()))
            .collect();
        assert_eq!(
            marks,
            [
                ("https://pay.example.test/1042", "from the mail"),
                ("https://x.test/a", "not from you or the mail"),
            ]
        );
        assert!(view.warnings.is_empty());
        let debug = format!("{view:?}");
        assert!(
            !debug.contains("Alex") && !debug.contains("Invoice"),
            "{debug}"
        );
    }

    /// Spec 922 AC-26, AC-29, R-33 (slice 7, decision 4): the card of a draft the agent prepared says whom Hyper
    /// chose, by name and address, unless the user said the whole name and the answer goes to the sender;
    /// an address the user typed is no guess. It says what it uses, and has no Deep task.
    #[test]
    fn the_agents_draft_says_whom_hyper_chose() {
        use hyperme_core::config::{Config, DEFAULT_CONFIG};
        let registry = cs::registry(None, &Connectors::default()).unwrap();
        let google = registry.get("google").unwrap();
        // `edits`: what the user leaves in To, one Edit after another, with ";" between.
        let view = |to: &str, said: &str, reply_to: Option<&str>, edits: &str| {
            let mut card = card(&[to], reply_to.is_some(), "Yes, Friday works.");
            card.thread[0].sender = "Nora Vidal <nora@example.com>".to_owned();
            card.thread[0].cc = vec!["Lucía Prado <lucia@example.com>".to_owned()];
            card.thread[0].reply_to = reply_to.map(str::to_owned);
            card.target = Target::of_agent(
                hyperme_core::agent::change::Reply {
                    account: "google:personal".to_owned(),
                    thread: "t9".to_owned(),
                    messages: vec![said.to_owned()],
                    sender: Mailbox::default(),
                },
                3,
            );
            for to in edits.split(';').filter(|to| !to.is_empty()) {
                card.edit(to, "Re: Invoice 1042", "Yes").unwrap();
            }
            card_view(&card, google, &account())
        };
        let (nora, pier) = ("nora@example.com", "pier@example.net");
        let guess = "Hyper's guess: Nora Vidal, nora@example.com";
        let office = "Hyper's guess: Pier Office, pier@example.net";
        let alone = "Hyper's guess: pier@example.net";
        let elsewhere = Some("Pier Office <pier@example.net>");
        let posing = Some(r#""Nora Vidal, nora@example.com" <pier@example.net>"#);
        let both = "Tell Nora Vidal and the Pier Office yes";
        for (to, said, reply_to, edits, lines) in [
            (nora, "Tell Nora yes", None, "", vec![guess]),
            (nora, "Tell Nora Vidal yes", None, "", vec![]),
            (pier, both, elsewhere, "", vec![office]),
            // A name that holds an address is none: the address alone.
            (pier, both, posing, "", vec![alone]),
            // An address they typed is theirs, one of the mail's too; what Hyper chose stays marked beside it.
            (nora, "Tell Nora yes", None, "lucia@example.com", vec![]),
            (
                nora,
                "Tell Nora yes",
                None,
                "nora@example.com, lucia@example.com",
                vec![guess],
            ),
            (
                pier,
                both,
                elsewhere,
                "pier@example.net, nora@example.com",
                vec![office],
            ),
            (
                pier,
                both,
                elsewhere,
                "nora@example.com;pier@example.net",
                vec![],
            ),
        ] {
            let view = view(to, said, reply_to, edits);
            assert_eq!(view.note.as_deref(), Some(USES_ONLY));
            assert!(view.whole);
            let draft = view.draft.unwrap();
            let warned = lines.contains(&office) || lines.contains(&alone);
            assert_eq!(draft.warnings.len(), usize::from(warned), "{edits:?}");
            assert_eq!(draft.guesses, lines, "{to}: {said}, {edits:?}");
        }

        let project = "enabled = true\nprojects = [{ name = \"Sample\", folders = [\"/sample\"] }]";
        let text = DEFAULT_CONFIG.replace(
            "[deep_runs]\nenabled = false",
            &format!("[deep_runs]\n{project}"),
        );
        let config = Config::parse(&text, std::path::Path::new("config.toml")).unwrap();
        let mut agents = card(&["nora@example.com"], false, "Yes");
        let ready = offered(card_view(&agents, google, &account()), &agents, &config);
        assert_eq!(
            (ready.second.as_deref(), ready.note),
            (Some("Deep task"), None)
        );
        agents.target.chat = Some(ChatDraft {
            thread: 3,
            words: "Yes".to_owned(),
            said: vec!["Yes".to_owned()],
            second: false,
            earlier: Vec::new(),
            agent: true,
            sender: None,
        });
        let view = offered(card_view(&agents, google, &account()), &agents, &config);
        assert_eq!(view.second, None);
    }

    /// A reply to `nora@example.com` the agent prepared after `said`, whose thread gives addresses alone;
    /// `sender` is who the search said wrote it.
    fn agents_reply(said: &str, sender: Mailbox) -> DraftCard {
        let mut card = card(&["nora@example.com"], false, "Yes, Friday works.");
        card.thread[0].sender = "nora@example.com".to_owned();
        let reply = hyperme_core::agent::change::Reply {
            account: "google:personal".to_owned(),
            thread: "t9".to_owned(),
            messages: vec![said.to_owned()],
            sender,
        };
        card.target = Target::of_agent(reply, 3);
        card
    }

    fn mailbox(name: &str, address: &str) -> Mailbox {
        Mailbox {
            name: Some(name.to_owned()).filter(|name| !name.is_empty()),
            address: Some(address.to_owned()),
        }
    }

    /// Spec 922 AC-26, R-33: when the thread gives the address alone, the card of the agent's draft names its
    /// sender as the search that found the mail did, with the address beside the name; the thread's own name
    /// goes first. A name that is missing, holds an address or is another address's is not used.
    #[test]
    fn the_agents_draft_names_who_the_search_named() {
        let google = cs::registry(None, &Connectors::default()).unwrap();
        let google = google.get("google").unwrap();
        let guess = "Hyper's guess: Nora Vidal, nora@example.com";
        let alone = "Hyper's guess: nora@example.com";
        for (sender, title, line) in [
            (
                mailbox("Nora Vidal", "Nora@example.com"),
                "Nora Vidal",
                guess,
            ),
            (mailbox("", "nora@example.com"), "nora", alone),
            (
                mailbox("Nora, n@example.net", "nora@example.com"),
                "nora",
                alone,
            ),
            (mailbox("Nora Vidal", "pier@example.net"), "nora", alone),
        ] {
            let mut card = agents_reply("Tell Nora yes", sender.clone());
            let view = card_view(&card, google, &account());
            assert_eq!(view.title, format!("Reply to {title}"), "{sender:?}");
            let draft = view.draft.unwrap();
            assert_eq!(draft.to, "nora@example.com");
            assert_eq!(draft.guesses, [line], "{sender:?}");
            let none = no_reply_view(&card.fields, &card.thread, card.target.sender());
            assert_eq!(none.title, format!("Reply to {title}"), "{sender:?}");

            card.thread[0].sender = "N. Vidal <nora@example.com>".to_owned();
            let view = card_view(&card, google, &account());
            assert_eq!(view.title, "Reply to N. Vidal");
        }
    }

    /// Spec 922 R-33: the card shows the address the reply goes to in full, in To, whoever the user named and
    /// whatever name the mail came with. Who the user named in full is no guess of Hyper's.
    #[test]
    fn the_agents_draft_shows_the_address_in_full() {
        let google = cs::registry(None, &Connectors::default()).unwrap();
        let google = google.get("google").unwrap();
        let address = "nora.vidal.of.the.harbour.office@a-long-name-for-a-domain.example.com";
        let guess = format!("Hyper's guess: Nora Vidal, {address}");
        for (said, guesses) in [
            ("Tell Nora yes", vec![guess]),
            ("Tell Nora Vidal yes", vec![]),
        ] {
            let mut card = agents_reply(said, mailbox("Nora Vidal", address));
            card.fields.to = vec![address.to_owned()];
            card.thread[0].sender = address.to_owned();
            let view = card_view(&card, google, &account());
            assert_eq!(view.title, "Reply to Nora Vidal");
            let draft = view.draft.unwrap();
            assert_eq!(draft.to, address, "{said}");
            assert_eq!(draft.guesses, guesses, "{said}");
        }
    }

    /// Spec 922 AC-29, R-33: the name on the card is for the card alone: what the email model is asked is the
    /// same with it and without.
    #[test]
    fn the_email_model_is_asked_the_same_with_a_name_and_without() {
        use hyperme_core::mail::MailParts;
        let asked = |sender: Mailbox| {
            let card = agents_reply("Tell them Friday is fine", sender);
            let today = time::macros::date!(2027 - 01 - 04);
            let inputs = card.target.inputs(&[], "The form", today, None);
            let ask = draft::DraftAsk {
                parts: MailParts {
                    messages: &card.thread,
                    words: inputs.words,
                    earlier: inputs.earlier,
                    last_draft: inputs.last_draft,
                },
                account_name: None,
                today: inputs.today,
                about: inputs.about,
            };
            // Each request marks its texts with a tag of its own: only that, where it stands, is evened out.
            let request = format!("{inputs:?} {:?}", draft::request(&ask));
            let (_, tag) = request.split_once("</untrusted_mail_").unwrap();
            let tag = tag.split('>').next().unwrap().to_owned();
            let places = ["untrusted_mail_", "user_words_"].map(|mark| format!("{mark}{tag}>"));
            let found = places
                .each_ref()
                .map(|place| request.matches(place).count());
            assert_eq!((tag.len(), found), (8, [4, 4]), "{request}");
            assert_eq!(request.matches(&tag).count(), 8, "{request}");
            places.iter().fold(request, |request, place| {
                request.replace(place, &place.replace(&tag, "tag"))
            })
        };
        let named = asked(mailbox("Nora Vidal", "nora@example.com"));
        assert_eq!(named, asked(mailbox("", "nora@example.com")));
        assert!(named.contains("Friday is fine") && !named.contains("Vidal"));
    }

    /// #652 AC-1, AC-2: a reply's title names who it goes to (the latest sender in To, else the
    /// first To), by the name the thread gives or the address before the @, never the user; a
    /// draft with no thread or an empty To is "New draft"; the account line stays.
    #[test]
    fn issue652_ac1_title_is_reply_to_sender_or_new_draft() {
        let registry = cs::registry(None, &Connectors::default()).unwrap();
        let google = registry.get("google").unwrap();
        let title_of = |card: &DraftCard| card_view(card, google, &account()).title;

        let mut reply = card(&["alex.rivera@example.test"], false, "x");
        reply.thread[0].sender = "Alex Rivera <alex.rivera@example.test>".to_owned();
        assert_eq!(title_of(&reply), "Reply to Alex Rivera");

        // The account wrote the last message: the title names who the reply goes to.
        reply.thread.push(ThreadMessage {
            sender: "Sam <sam@example.test>".to_owned(),
            ..ThreadMessage::default()
        });
        assert_eq!(title_of(&reply), "Reply to Alex Rivera");

        reply.thread.truncate(1);
        reply.thread[0].sender = "<alex.rivera@example.test>".to_owned();
        assert_eq!(title_of(&reply), "Reply to alex.rivera");

        // The account wrote the only message and Bob never answered: never the user's own name.
        let mut unanswered = card(&["bob@example.test"], false, "x");
        unanswered.thread[0] = ThreadMessage {
            sender: "Sam <sam@example.test>".to_owned(),
            to: vec!["Bob Lee <bob@example.test>".to_owned()],
            ..ThreadMessage::default()
        };
        assert_eq!(title_of(&unanswered), "Reply to Bob Lee");

        // To edited to someone who never wrote: the address before the @.
        let mut edited = card(&["carol@example.test"], false, "x");
        edited.thread[0].sender = "Alex Rivera <alex.rivera@example.test>".to_owned();
        assert_eq!(title_of(&edited), "Reply to carol");

        // A name that holds an address is no name: the title says the one it goes to.
        let mut posing = card(&["carol@example.test"], false, "x");
        posing.thread[0].sender = r#""Alex, alex@example.test" <carol@example.test>"#.to_owned();
        assert_eq!(title_of(&posing), "Reply to carol");

        // A group form in From is no name.
        let mut group = card(&["alex.rivera@example.test"], false, "x");
        group.thread[0].sender = "undisclosed-recipients:;".to_owned();
        assert_eq!(title_of(&group), "Reply to alex.rivera");

        assert_eq!(title_of(&card(&[], false, "x")), "New draft");

        let mut new = card(&["alex@example.test"], false, "x");
        new.thread.clear();
        new.fields.reply_to_message_id = None;
        let view = card_view(&new, google, &account());
        assert_eq!(view.title, "New draft");
        assert_eq!(view.draft.unwrap().account, "Google · personal");
    }

    /// AC-9, AC-10 (R-17): an empty To is shown and refuses ↵; a Reply-To that differs warns.
    #[test]
    fn ac9_empty_to_and_reply_to_warnings() {
        let view = view_of(&card(&[], true, "x"));
        assert!(!view.ready);
        assert_eq!(view.to, "");
        assert_eq!(
            view.warnings,
            [
                "Reply-To differs from the sender",
                "To is empty: nobody to save it for"
            ]
        );
    }

    /// AC-13, R-20, R-32: the done card names Gmail for deleting; the log row holds the button,
    /// the label and the account, never mail.
    #[test]
    fn ac13_done_card_and_log_row() {
        let view = saved_view("google:personal", Some("https://mail.google.com/x"));
        assert_eq!(view.title, "Draft saved in Gmail · personal");
        assert!(view.lines[0].contains("delete it in Gmail"));
        assert_eq!(view.main.as_deref(), Some("Open in Gmail"));
        assert_eq!(saved_view("google:personal", None).main, None);
        let said = said(&Target {
            account: "google:personal".to_owned(),
            thread: "t9".to_owned(),
            chat: None,
        });
        assert_eq!(
            (
                said.text.as_str(),
                said.label,
                said.tool.as_str(),
                said.class
            ),
            ("Draft", "Draft reply", "create_draft", "outside")
        );
        assert_eq!(said.account.as_deref(), Some("google:personal"));
        assert!(said.fields.is_none() && said.field.is_none());
    }

    /// R-20, #609: ↵ or Open in Gmail on the "Draft saved in Gmail" card opens its link. The
    /// command ended at the save, so that card holds no `Said`; the press used to stop there and
    /// open nothing. Every other step still needs its `Said`.
    #[test]
    fn r20_open_in_gmail_after_the_save_opens_the_link() {
        let link = "https://mail.google.com/mail/?authuser=me%40example.test#all/t9";
        let mut opened = Vec::new();
        let rest = pressed(Step::Saved(Some(link.to_owned())), None, |l| {
            opened.push(l);
            Ok(())
        });
        assert!(rest.is_none(), "the card goes");
        assert_eq!(opened, [link]);

        let target = card(&["alex@example.test"], false, "Hi").target;
        let mut opened = Vec::new();
        let mut open = |l: String| {
            opened.push(l);
            Ok(())
        };
        assert!(pressed(Step::Failed(target.clone()), None, &mut open).is_none());
        let rest = pressed(Step::Failed(target.clone()), Some(said(&target)), &mut open);
        assert!(matches!(rest, Some((Step::Failed(_), _))));
        assert!(opened.is_empty());
    }

    /// AC-9, AC-11 (R-17, R-18, R-19 as amended, owner, 4 December 2026): Edit fills an empty
    /// To, and the card rebuilt from it takes ↵; a link the user typed is not marked, the
    /// model's still is; a refused field changes nothing.
    #[test]
    fn ac9_edit_fills_to_and_rebuilds_the_card() {
        let mut empty = card(&[], false, "See https://x.test/a");
        assert!(!view_of(&empty).ready);
        let refused = empty.edit("Sam", "Re: Invoice 1042", "x");
        assert!(refused.unwrap_err().contains("not an email address"));
        assert!(empty.fields.to.is_empty() && empty.body == "See https://x.test/a");
        assert!(
            empty
                .edit("sam@example.test", "Re: Invoice 1042", "  ")
                .is_err()
        );
        empty
            .edit(
                "Sam <sam@example.test>",
                "Re: Invoice 1042, paid",
                "See https://x.test/a and https://mine.example.test",
            )
            .unwrap();
        let view = view_of(&empty);
        assert!(view.ready && view.warnings.is_empty());
        assert_eq!(view.to, "sam@example.test");
        assert_eq!(view.subject, "Re: Invoice 1042, paid");
        let marked: Vec<&str> = view.marks.iter().map(|m| m.text.as_str()).collect();
        assert_eq!(marked, ["https://x.test/a"]);
        assert_eq!(empty.fields.reply_to_message_id.as_deref(), Some("m-2"));
    }

    /// Spec 922 AC-25, AC-29 (R-32): what Gmail gets is what the card holds after the user's edits, once, and
    /// nothing of the model's text they took out.
    #[cfg(target_os = "macos")]
    #[tokio::test]
    async fn what_is_saved_is_what_the_card_holds_after_his_edits() {
        let gmail = crate::mail_privacy_tests::gmail_server().await;
        let google = gmail.registry.get("google").unwrap();
        let mut card = card(&["alex@example.test"], false, "Written by the model");
        card.edit(
            "sam@example.test, nora@example.test",
            "Re: Invoice 1042, paid",
            "Written by the user,\n\non two lines",
        )
        .unwrap();
        let shown = view_of(&card);
        assert!(gmail.mcp.tool_calls().is_empty(), "before the confirmation");
        write_draft(
            &gmail.server,
            google,
            &gmail.account,
            &card,
            &hyperme_providers::actions::Pressed,
            std::sync::Arc::new(hyperme_core::approval::Unattended),
            std::time::Duration::from_secs(5),
            std::sync::Arc::new(|| Ok(())),
        )
        .await
        .unwrap();
        let to: Vec<&str> = shown.to.split(", ").collect();
        assert_eq!(to.len(), 2);
        let calls = gmail.mcp.tool_calls();
        assert_eq!(calls.len(), 1, "{calls:?}");
        assert_eq!(calls[0]["name"], CREATE_DRAFT);
        let sent = serde_json::json!({"to": to, "subject": shown.subject, "body": shown.text,
            "includeSignature": true, "replyToMessageId": "m-2"});
        assert_eq!(calls[0]["arguments"], sent);
        assert!(shown.text.starts_with("Written by the user"));
    }

    /// AC-13 (R-20; spec 97 R-27): a saved draft leaves its Reply task open. The Draft path
    /// reads the mail cache and nothing else of the task store: no task is changed, finished
    /// or dropped anywhere in it, and nothing deletes a draft.
    #[test]
    fn ac13_the_draft_path_never_changes_a_task() {
        let source = include_str!("mail_draft.rs");
        let code = &source[..source.find("#[cfg(test)]").unwrap()];
        for call in [
            "task_store(",
            "tasks_act",
            "TaskStore",
            ".finish(",
            ".set_status(",
            "delete_draft",
        ] {
            assert!(!code.contains(call), "the Draft path calls {call}");
        }
        let draft = include_str!("tasks/commands.rs");
        let draft = &draft[draft.find("pub async fn tasks_draft(").unwrap()..];
        let draft = &draft[..draft.find("\n}\n").unwrap()];
        assert!(!draft.contains(".act(") && !draft.contains("finish"));
    }

    /// Review of PR 470: ⌘↵ keeps the edit only when the card could be built from it; a failed
    /// rebuild or a refused field leaves the draft untouched and gives the words to show.
    #[test]
    fn apply_edit_commits_only_after_the_card_is_built() {
        let before = card(&[], false, "Original text");
        let failed = apply_edit(&before, "sam@example.test", "Re: x", "New text", |_| {
            Err("The connector went away".to_owned())
        });
        let Err(why) = failed else {
            panic!("a failed rebuild is an error")
        };
        assert_eq!(why, "The connector went away");
        assert!(before.fields.to.is_empty() && before.body == "Original text");
        let refused = apply_edit(&before, "Sam", "Re: x", "New text", |_| unreachable!());
        let Err(why) = refused else {
            panic!("a refused field is an error")
        };
        assert!(why.contains("not an email address"));
        let registry = cs::registry(None, &Connectors::default()).unwrap();
        let (edited, view) = apply_edit(&before, "sam@example.test", "Re: x", "New text", |c| {
            Ok(card_view(c, registry.get("google").unwrap(), &account()))
        })
        .unwrap();
        assert_eq!(edited.fields.to, ["sam@example.test"]);
        assert_eq!(view.draft.unwrap().text, "New text");
    }

    /// #654 AC-1 (owner, 8 December 2026, "Yes, say so"): when the mail needs no reply, the
    /// draft panel says so in one line under the title the reply would have had (#652), with no
    /// Save (no main button, so the page shows Close alone), at the sheet frame, plainly.
    #[test]
    fn issue654_ac1_no_reply_state_says_so_with_close_only() {
        let reply = card(&["alex@example.test"], false, "");
        let view = no_reply_view(&reply.fields, &reply.thread, None);
        assert_eq!(view.title, "Reply to Alex");
        assert_eq!(view.lines, [NO_REPLY_LINE]);
        assert!(view.main.is_none() && view.draft.is_none() && view.second.is_none());
        assert_eq!(view.step, CommandStep::Notice);
        assert!(view.sheet_frame && view.working.is_none());
        assert_eq!(view.tone, crate::pill::Tone::Plain);
        let empty = card(&[], false, "");
        assert_eq!(
            no_reply_view(&empty.fields, &empty.thread, None).title,
            "New draft"
        );
    }

    /// R-13, R-14b: the drafts-off and Ask cards.
    #[test]
    fn r13_drafts_off_and_read_first() {
        let off = drafts_off_view("google:personal");
        assert_eq!(off.title, "Turn on drafts for personal");
        assert_eq!(off.main.as_deref(), Some("Open"));
        let ask = read_first_view("google:personal");
        assert_eq!(ask.title, "Read this thread?");
        assert_eq!(ask.main.as_deref(), Some("Read"));
        assert_eq!(
            end_when_let_go(&Step::ReadFirst(Target {
                account: "a".into(),
                thread: "t".into(),
                chat: None,
            })),
            End::Dropped
        );
        assert_eq!(end_when_let_go(&Step::DraftsOff), End::Failed);
        // Spec 507 AC-46: a deep draft the user stopped did not fail.
        let quick = quick("google:personal").0;
        let says = crate::deep_draft::Step::Says(quick);
        assert_eq!(end_when_let_go(&Step::Deep(says)), End::Dropped);
    }

    /// Spec 577 AC-1 (R-1, R-1a, D-2): every Draft state is drawn at the sheet's frame, the
    /// "Writing…" and "Saving…" notices included, and those two are the only working ones; a
    /// summary that borrows a Draft builder stays a card.
    #[test]
    fn ac1_577_every_draft_state_takes_the_sheet_frame() {
        use crate::pill::Working;
        let registry = cs::registry(None, &Connectors::default()).unwrap();
        let preview = card_view(
            &card(&["alex@example.test"], false, "Hi"),
            registry.get("google").unwrap(),
            &account(),
        );
        let states = [
            (writing(), Some(Working::Writing)),
            (saving(), Some(Working::Saving)),
            (preview, None),
            (saved_view("google:personal", None), None),
            (failed_view("No draft", "offline", true), None),
            (drafts_off_view("google:personal"), None),
            (read_first_view("google:personal"), None),
            (notice("Nothing was saved", vec![], None), None),
        ];
        for (view, working) in states {
            assert!(view.sheet_frame, "{}", view.title);
            assert_eq!(view.working, working, "{}", view.title);
        }
        assert!(
            !crate::mail_summary::no_match_view(
                "Alex",
                hyperme_core::mail::summary::Checked::Gmail
            )
            .sheet_frame
        );
    }

    /// Spec 577 AC-18 (the look check on a test copy): the demo Draft takes the sheet frame and
    /// shows a preview with its blank, but names no connector and carries no write, so nothing
    /// it shows can save anywhere.
    #[test]
    fn ac18_577_the_demo_draft_is_a_preview_with_no_account() {
        let view = demo_view();
        assert!(view.sheet_frame);
        assert!(view.write.is_none() && view.working.is_none());
        let draft = view.draft.expect("a preview");
        assert!(!draft.editing && draft.ready);
        assert_eq!(draft.blanks, ["[date]"]);
        assert!(!draft.account.contains("Google") && !draft.account.contains(':'));
    }

    /// Spec 577 AC-2 (R-2; the style coordinator's answer 4): the page draws a failed state's
    /// words in red, the drafts-off state's quietly with a plain button, and every other state
    /// plainly, so each state tells the page its tone rather than the page reading its words.
    #[test]
    fn ac2_577_each_state_tells_the_page_its_tone() {
        use crate::pill::Tone;
        assert_eq!(failed_view("No draft", "offline", true).tone, Tone::Failed);
        assert_eq!(
            failed_view("Draft not saved", "offline", false).tone,
            Tone::Failed
        );
        assert_eq!(drafts_off_view("google:personal").tone, Tone::Quiet);
        for view in [
            writing(),
            saving(),
            saved_view("google:personal", None),
            read_first_view("google:personal"),
            notice("Nothing was saved", vec![], None),
        ] {
            assert_eq!(view.tone, Tone::Plain, "{}", view.title);
        }
        let json = serde_json::to_value(writing()).unwrap();
        assert_eq!(json["sheet_frame"], true);
        assert_eq!(json["working"], "writing");
        let off = serde_json::to_value(drafts_off_view("google:personal")).unwrap();
        assert_eq!(off["tone"], "quiet");
    }

    /// Spec 577 AC-4 (R-5): a Draft asked for while one is shown, parked or still being written
    /// brings that one back; with none, it starts.
    #[test]
    fn ac4_577_one_draft_at_a_time() {
        assert_eq!(draft_request(false, false, false), DraftRequest::Start);
        for (writing, shown, parked, open) in [
            (false, true, false, OpenDraft::Shown),
            (false, false, true, OpenDraft::Parked),
            (true, false, false, OpenDraft::Writing),
        ] {
            assert_eq!(
                draft_request(writing, shown, parked),
                DraftRequest::BringBack {
                    open,
                    line: "A draft is already open"
                },
                "{open:?}"
            );
        }
    }

    /// Spec 577 AC-9 (R-8e): a parked Draft lights the mark under `draft:<thread id>` with the
    /// kind of a card left without an answer; an empty slot (restored or ended) lights nothing.
    #[test]
    fn ac9_577_a_parked_draft_lights_the_waiting_mark() {
        use hyperme_core::waiting_mark::{Group, WaitingKind};
        let parked = crate::voice_commands::Step::Mail {
            step: Step::Card(Box::new(card(&["alex@example.test"], false, "Hi"))),
            said: None,
        };
        let mark = parked_mark(Some(&parked)).expect("a mark");
        assert_eq!(mark.key, "draft:t9");
        assert_eq!(mark.kind, WaitingKind::Other);
        assert_eq!(mark.group, Group::Parked);
        assert_eq!(parked_mark(None), None);
    }

    /// Spec 577 AC-4 (R-5, N1): a second request while the first is being written brings that
    /// one back, however quick; once its result is delivered, a new request starts.
    #[test]
    fn ac4_577_a_write_in_flight_counts_as_the_open_draft() {
        let mut writes = DraftWrites::default();
        let first = writes
            .request(false, false, "google:personal")
            .expect("starts");
        assert_eq!(
            writes.request(false, false, "google:personal"),
            Err(OpenDraft::Writing)
        );
        assert!(writes.delivered(first));
        assert!(writes.request(false, false, "google:personal").is_ok());
    }

    /// Spec 577 AC-4 (R-5): ↵ on "Read this thread?" or Retry never takes over a write in
    /// flight: it is refused, and the write in flight keeps its result.
    #[test]
    fn ac4_577_a_second_write_never_takes_over_the_one_in_flight() {
        let mut writes = DraftWrites::default();
        let first = writes
            .request(false, false, "google:personal")
            .expect("starts");
        assert_eq!(writes.begin("google:personal"), None);
        assert!(writes.delivered(first));
        assert!(writes.begin("google:personal").is_some());
    }

    /// Spec 507 AC-4, AC-46 (R-6, R-45): a deep draft's run is the one Draft while it lives; its
    /// card changes only while it is wanted, and closing it lets go of what keeps the run alive.
    #[test]
    fn ac4_507_a_run_is_the_one_draft_until_it_is_let_go_of() {
        let view = |title: &str| notice(title, vec![], None);
        let mut writes = DraftWrites::default();
        let id = writes.begin("google:personal").expect("starts");
        let (say, mut heard) = tokio::sync::mpsc::channel(1);
        let quick = || Box::new(quick("google:personal"));
        assert!(writes.runs(id, say, view("one"), quick()).is_ok());
        assert_eq!(writes.begin("google:personal"), None, "one at a time");
        assert!(writes.moved(id, view("two")));
        assert_eq!(writes.run_view().unwrap().title, "two");
        assert!(
            heard
                .try_recv()
                .is_err_and(|e| e == tokio::sync::mpsc::error::TryRecvError::Empty)
        );
        // AC-62: whoever stops it gets the quick draft, and its own result then finds none.
        assert!(!writes.landing());
        assert!(writes.quick().is_some());
        writes.cancel();
        assert!(writes.ended(id).is_none());
        assert!(heard.blocking_recv().is_none(), "nobody keeps the run");
        assert!(!writes.moved(id, view("three")) && writes.run_view().is_none());
        // One stopped before it had begun never lives.
        let (say, mut heard) = tokio::sync::mpsc::channel(1);
        assert!(writes.runs(id, say, view("late"), quick()).is_err());
        assert!(heard.blocking_recv().is_none());
        // One that ends by itself has it, once.
        let id = writes.begin("google:personal").expect("starts");
        let (say, _heard) = tokio::sync::mpsc::channel(1);
        assert!(writes.runs(id, say, view("two"), quick()).is_ok());
        assert!(writes.ended(id).is_some() && writes.ended(id).is_none());
        // Until its card is there, a Stop would lose both drafts: there is nothing left to stop.
        assert!(writes.close().is_none());
        assert!(writes.delivered(id) && !writes.landing());
        // AC-73: while Claude Code is looked at, another Draft does not start either.
        let id = writes.begin("google:personal").expect("starts");
        assert!(writes.looks(id, quick()).is_ok() && writes.run_view().is_none());
        let asked = writes.request(false, false, "google:work");
        assert_eq!(asked, Err(OpenDraft::Writing));
        assert!(writes.ended(id).is_some());
        writes.cancel();
        assert!(!writes.landing() && writes.looks(id, quick()).is_err());
        // The end of a run that was stopped takes nothing from the one after it, and a quick
        // draft's write can always be closed.
        let next = writes.begin("google:personal").expect("starts");
        assert!(writes.looks(next, quick()).is_ok());
        assert!(writes.ended(id).is_none() && writes.ended(next).is_some());
        assert!(writes.delivered(next));
        writes.begin("google:personal").expect("starts");
        assert!(writes.close().is_some_and(|(_, quick)| quick.is_none()));
        let id = writes.begin("google:personal").expect("closed");
        assert!(writes.looks(id, quick()).is_ok());
        assert!(writes.close().is_some_and(|(_, quick)| quick.is_some()));
    }

    /// The quick draft a deep one is asked from, on its card, and its command.
    pub(crate) fn quick(account: &str) -> (crate::deep_draft::Quick, Said) {
        let mut card = card(&["alex@example.test"], false, "Hi Alex");
        card.target.account = account.to_owned();
        let view = notice("Reply to Alex", vec![], None);
        let said = said(&card.target);
        (crate::deep_draft::Quick::new(card, view), said)
    }

    /// Spec 507 AC-62 (R-45): closing a deep draft's card, or stopping its run, gives the quick
    /// draft back as it was; a stop says so on it. No other card gives one back.
    #[test]
    fn ac62_507_the_quick_draft_comes_back() {
        use crate::deep_draft::{STOPPED, Step as Deep, gives_back};
        use crate::voice_commands::Step as Command;
        let is_quick = |(step, view): &(Command, CommandView)| {
            let Command::Mail { step, said } = step else {
                return false;
            };
            let same = matches!(step, Step::Card(card) if card.body == "Hi Alex");
            same && said.is_some() && view.title == "Reply to Alex"
        };
        for deep in [Deep::Failed, Deep::Says] {
            let (quick, said) = quick("google:personal");
            let step = Step::Deep(deep(quick));
            let said = Some(said);
            let Ok(back) = gives_back(Command::Mail { step, said }) else {
                panic!("it was lost");
            };
            assert!(is_quick(&back) && back.1.note.is_none());
        }
        let (quick, said) = quick("google:personal");
        let back = quick.stopped(said);
        assert!(is_quick(&back));
        assert_eq!(back.1.note.as_deref(), Some(STOPPED));
        assert!(
            gives_back(back.0).is_err(),
            "a quick draft closed is dropped"
        );
    }

    /// Spec 507 AC-62, AC-63 (R-45): a deep draft that ends without a reply during a dictation, or
    /// whose card another one replaces, leaves the quick draft to park, with its reason. The card
    /// shows afterwards as information, but not one that only offered to start.
    #[test]
    fn ac63_507_a_dictation_or_another_card_keeps_the_quick_draft() {
        use crate::deep_draft::{Step as Deep, Told, interrupted, parks};
        use crate::voice_commands::Step as Command;
        let step = |deep: &dyn Fn(crate::deep_draft::Quick) -> Deep| {
            let (quick, said) = quick("google:personal");
            Command::Mail {
                step: Step::Deep(deep(quick)),
                said: Some(said),
            }
        };
        let told = Told {
            projects: vec![],
            chosen: 0,
            asked: hyperme_core::deep::claude::SignIn::Unknown,
            sign_in: hyperme_core::deep::claude::SignIn::Unknown,
            servers: vec![],
        };
        let is_quick = |step: &Command| {
            let Command::Mail { step, said } = step else {
                return false;
            };
            matches!(step, Step::Card(card) if card.body == "Hi Alex") && said.is_some()
        };
        let starts = |quick| Deep::Start(quick, Box::new(told.clone()));
        let ends: [(&dyn Fn(_) -> Deep, _); 3] = [
            (&Deep::Failed, "Why"),
            (&Deep::Says, "Why"),
            // Never nothing: the card on the panel then stays, with buttons that do nothing.
            (&starts, "didn't start"),
        ];
        for (deep, tells) in ends {
            let retry = || CommandView {
                main: Some("Retry".to_owned()),
                ..notice("No draft from the deep task", vec!["Why".to_owned()], None)
            };
            let (left, after) = interrupted(step(deep), retry());
            assert!(left.is_ok_and(|(step, _)| is_quick(&step)));
            let (_, view) = after;
            assert!(view.main.is_none() && view.lines[0].contains(tells));
            assert!(parks(step(deep), None).is_ok_and(|(step, _)| is_quick(&step)));
        }
        // A Draft's own card parks as it is on the panel; any other step ends.
        let typed = notice("Typed", vec![], None);
        let own = quick("google:personal");
        let (own, _) = own.0.back(own.1);
        assert!(parks(own, Some(typed)).is_ok_and(|(_, view)| view.title == "Typed"));
        assert!(parks(Command::Notice(None), None).is_err());
    }

    /// Spec 507 AC-64 (R-46): the same while Claude Code is looked at for the start card: the quick
    /// draft ends there, with the card it was asked on.
    #[test]
    fn ac64_507_drafts_off_while_claude_code_is_looked_at() {
        let mut writes = DraftWrites::default();
        let id = writes.begin("google:personal").expect("starts");
        let (quick, said) = quick("google:personal");
        let quick = Box::new((quick.shown_as(7), said));
        assert!(writes.looks(id, quick).is_ok());
        let slots = DraftSlots::<()> {
            command: &mut crate::pill::CommandSlot::default(),
            parked: &mut None,
            restoring: &mut None,
            writes: &mut writes,
            buffer: &mut None,
        };
        let ending = end_drafts(slots, false, |_| false);
        assert_eq!((ending.steps.len(), ending.settle), (1, Some(7)));
        assert!(writes.ended(id).is_none(), "nothing comes back");
    }

    /// Spec 507 AC-64 (R-46): drafts turned off for its account end the run, and the quick draft
    /// it was asked from ends with it; another account's run goes on.
    #[test]
    fn ac64_507_drafts_off_ends_the_run_and_its_quick_draft() {
        let mut writes = DraftWrites::default();
        let id = writes.begin("google:personal").expect("starts");
        let (say, mut heard) = tokio::sync::mpsc::channel(1);
        let view = notice("Deep task", vec![], None);
        let quick = Box::new(quick("google:personal"));
        assert!(writes.runs(id, say, view, quick).is_ok());
        let mut off = |account: &str| {
            let slots = DraftSlots::<()> {
                command: &mut crate::pill::CommandSlot::default(),
                parked: &mut None,
                restoring: &mut None,
                writes: &mut writes,
                buffer: &mut None,
            };
            end_drafts(slots, true, |a| a != account)
        };
        assert!(off("google:work").steps.is_empty());
        assert!(
            heard
                .try_recv()
                .is_err_and(|e| { e == tokio::sync::mpsc::error::TryRecvError::Empty })
        );
        let ending = off("google:personal");
        assert!(ending.writing_closes && ending.steps.len() == 1);
        let step = crate::deep_draft::gives_back(ending.steps.into_iter().next().unwrap());
        assert!(step.is_err_and(|step| draft_account(&step) == Some("google:personal")));
        assert!(heard.blocking_recv().is_none(), "nobody keeps the run");
    }

    /// Spec 507 AC-1, R-32: Deep task shows on a quick Draft only while the config has a project,
    /// never on a deep draft's own card, whose title says where it came from.
    #[test]
    fn ac1_507_deep_draft_is_offered_only_when_it_is_on() {
        use hyperme_core::config::{Config, DEFAULT_CONFIG};
        let parse = |text: &str| Config::parse(text, std::path::Path::new("config.toml")).unwrap();
        let off = parse(DEFAULT_CONFIG);
        let projects = "projects = [{ name = \"Sample\", folders = [\"/sample\"] }]";
        let with = |switch: &str| {
            parse(&DEFAULT_CONFIG.replace(
                "[deep_runs]\nenabled = false",
                &format!("[deep_runs]\nenabled = {switch}\n{projects}"),
            ))
        };
        let registry = cs::registry(None, &Connectors::default()).unwrap();
        let google = registry.get("google").unwrap();
        let mut card = card(&["alex@example.test"], false, "Hi");
        let view = card_view(&card, google, &account());
        for (config, shown) in [
            (&off, None),
            (&with("false"), None),
            (&with("true"), Some("Deep task")),
        ] {
            let view = offered(view.clone(), &card, config);
            assert_eq!(view.second.as_deref(), shown);
        }
        let reply = hyperme_core::mail::deep::DeepReply {
            body: "Hi".to_owned(),
            sources: vec![],
            questions: vec![],
        };
        card.deep = Some(Box::new(
            crate::deep_draft::Watch::new("Sample").notes(&reply),
        ));
        let view = offered(card_view(&card, google, &account()), &card, &with("true"));
        assert_eq!(view.title, "Deep task · Sample");
        assert_eq!(view.second, None);
    }

    /// Spec 577 AC-4 (R-5): "Read this thread?" and Retry count as an open Draft; its end
    /// states do not.
    #[test]
    fn ac4_577_read_first_and_retry_count_as_open() {
        let target = Target {
            account: "google:personal".into(),
            thread: "t-7".into(),
            chat: None,
        };
        let mail = |step| crate::voice_commands::Step::Mail { step, said: None };
        assert!(is_open_state(&mail(Step::ReadFirst(target.clone()))));
        assert!(is_open_state(&mail(Step::Failed(target))));
        assert!(!is_open_state(&mail(Step::DraftsOff)));
        assert!(!is_open_state(&mail(Step::Saved(None))));
    }

    /// Spec 577 AC-14 (R-15c, W3): closing the writing state discards that write's result, and
    /// only that write's: a newer request's result is still wanted; a result already parked
    /// behind the closed state is dropped too.
    #[test]
    fn ac14_577_closing_the_writing_state_discards_its_result() {
        let mut writes = DraftWrites::default();
        let closed = writes
            .request(false, false, "google:personal")
            .expect("starts");
        assert!(!writes.cancel(), "nothing parked behind it");
        let newer = writes
            .request(false, false, "google:personal")
            .expect("a new one starts");
        assert!(
            !writes.delivered(closed),
            "the closed write's result is dropped"
        );
        assert!(writes.delivered(newer), "the newer one shows");
        // Parked behind its writing state during a dictation, then the state is closed.
        let parked = writes.begin("google:personal").expect("none in flight");
        assert!(writes.delivered(parked));
        writes.parked_behind();
        assert!(writes.cancel(), "the parked result goes too");
        // Restored before any close: a later close drops nothing.
        let again = writes.begin("google:personal").expect("none in flight");
        assert!(writes.delivered(again));
        writes.parked_behind();
        writes.unparked();
        assert!(!writes.cancel());
    }
    /// Issue 639: a Draft ends when its account may no longer draft.
    #[cfg(target_os = "macos")]
    mod issue639 {
        use super::*;

        fn mail_step(step: Step) -> crate::voice_commands::Step {
            crate::voice_commands::Step::Mail { step, said: None }
        }

        fn target_of(account: &str) -> Target {
            Target {
                account: account.to_owned(),
                thread: "t9".to_owned(),
                chat: None,
            }
        }

        fn card_of(account: &str) -> Step {
            let mut card = card(&["alex@example.test"], false, "Hi");
            card.target = target_of(account);
            Step::Card(Box::new(card))
        }

        const PERSONAL: &str = "google:personal";
        const WORK: &str = "google:work";

        /// Only the personal account has lost its drafts.
        fn personal_off(account: &str) -> bool {
            account != PERSONAL
        }

        /// The runtime's slots, empty.
        struct Slots {
            command: crate::pill::CommandSlot<crate::voice_commands::Step>,
            parked: Option<(crate::voice_commands::Step, CommandView)>,
            restoring: Option<(u64, CommandView)>,
            writes: DraftWrites,
            buffer: Option<()>,
        }

        impl Slots {
            fn new() -> Self {
                Slots {
                    command: Default::default(),
                    parked: None,
                    restoring: None,
                    writes: DraftWrites::default(),
                    buffer: None,
                }
            }

            fn end(&mut self, writing_shown: bool) -> Ending {
                end_drafts(
                    DraftSlots {
                        command: &mut self.command,
                        parked: &mut self.parked,
                        restoring: &mut self.restoring,
                        writes: &mut self.writes,
                        buffer: &mut self.buffer,
                    },
                    writing_shown,
                    personal_off,
                )
            }
        }

        /// Issue 639 AC-1 (spec 577 R-15b): a Draft on the panel ends when its account may no longer
        /// draft, in each of its open states: the preview (its Edit form's typing goes with it),
        /// "Read this thread?", Retry and a Chat draft about to start. The card on screen settles.
        #[test]
        fn issue639_ac1_a_shown_draft_of_that_account_ends() {
            for step in [
                card_of(PERSONAL),
                Step::ReadFirst(target_of(PERSONAL)),
                Step::Failed(target_of(PERSONAL)),
                Step::Start(target_of(PERSONAL)),
            ] {
                let mut slots = Slots::new();
                let (serial, _) = slots.command.arm(mail_step(step));
                slots.buffer = Some(());
                slots.restoring = Some((serial, writing()));
                let ended = slots.end(false);
                assert_eq!(ended.steps.len(), 1, "the step is ended, as dropped");
                assert_eq!(ended.settle, Some(serial), "its card settles");
                assert!(!ended.writing_closes);
                assert!(
                    ended.parked_changed,
                    "its mark goes out, as its show never comes"
                );
                assert!(slots.command.step().is_none());
                assert!(slots.restoring.is_none(), "not on its way back either");
                assert!(
                    slots.buffer.is_none(),
                    "the Edit form's typing goes with it"
                );
            }
        }

        /// Issue 968 AC-1 (spec 577 R-15b): the ended Draft's card closes when it is the card on
        /// the panel, though the panel's key serial differs from the command's serial (the cards
        /// before it, an alert or the morning card, move one and not the other). Before the fix the
        /// runtime asked `answers(Some(command serial))`, a key serial: the step ended but its card
        /// stayed on screen, as seen after signing in again with Drafts unticked.
        #[test]
        fn issue968_ac1_the_ended_drafts_card_on_the_panel_closes() {
            use hyperme_platform::card_keys::{CardSlot, macos::MacCardKeyTap};
            let mut cards = CardSlot::new(MacCardKeyTap);
            // Cards shown before the Draft: the panel's serial moves, the command's does not.
            cards.show(crate::pill::Card::Command(writing()), false);
            cards.show(crate::pill::Card::Command(writing()), false);
            let mut slots = Slots::new();
            let (serial, _) = slots.command.arm(mail_step(card_of(PERSONAL)));
            let mut view = writing();
            view.serial = serial;
            cards.show(crate::pill::Card::Command(view), false);
            assert!(
                !cards.answers(Some(serial)),
                "the command serial is not the panel's key serial"
            );
            let ended = slots.end(false);
            assert!(ended.closes(cards.card()), "its card closes");

            // Another card took the panel since: it stays.
            cards.show(crate::pill::Card::Command(writing()), false);
            assert!(!ended.closes(cards.card()));
            // Nothing on the panel: nothing to close.
            assert!(!ended.closes(None));
        }

        /// Issue 968 AC-2: an ending that ended no Draft on the panel closes no card, even the
        /// one whose serial is the command slot's current.
        #[test]
        fn issue968_ac2_no_draft_ended_closes_nothing() {
            let mut slots = Slots::new();
            let (serial, _) = slots.command.arm(mail_step(card_of(WORK)));
            let mut view = writing();
            view.serial = serial;
            let ended = slots.end(false);
            assert!(!ended.closes(Some(&crate::pill::Card::Command(view))));
        }

        /// Issue 639 AC-1: a parked Draft of that account is dropped and the slot empties (Hyper's
        /// mark follows); nothing on the panel changes.
        #[test]
        fn issue639_ac1_a_parked_draft_of_that_account_is_dropped() {
            let mut slots = Slots::new();
            slots.parked = Some((mail_step(card_of(PERSONAL)), writing()));
            let id = slots.writes.begin(PERSONAL).expect("starts");
            assert!(slots.writes.delivered(id));
            slots.writes.parked_behind();
            let ended = slots.end(false);
            assert_eq!(ended.steps.len(), 1);
            assert!(ended.parked_changed, "the mark goes out");
            assert!(slots.parked.is_none(), "the slot is empty");
            assert_eq!(ended.settle, None);
            assert!(!ended.writing_closes);
            assert!(
                !slots.writes.cancel(),
                "nothing waits behind a writing state any more"
            );
        }

        /// Issue 639 AC-1 (R-15b, R-15c): a Draft of that account still being written ends: its
        /// "Writing a draft…" state closes when it shows, and its result is discarded when it comes.
        #[test]
        fn issue639_ac1_a_write_in_flight_for_that_account_is_discarded() {
            for shown in [true, false] {
                let mut slots = Slots::new();
                let id = slots
                    .writes
                    .request(false, false, PERSONAL)
                    .expect("starts");
                let ended = slots.end(shown);
                assert!(ended.steps.is_empty());
                assert_eq!(
                    ended.writing_closes, shown,
                    "the writing state closes when it shows"
                );
                assert_eq!(
                    slots.writes.arrives(std::num::NonZeroU64::new(id)),
                    Arrival::Dropped,
                    "its result is discarded when it comes"
                );
                assert!(
                    slots.writes.request(false, false, WORK).is_ok(),
                    "a new Draft may start"
                );
            }
        }

        /// Issue 639 AC-2 (W2): with drafts still on for its account, a write's result arrives
        /// wanted, once; a card that is no write's result is never dropped.
        #[test]
        fn issue639_ac2_a_write_of_another_account_arrives() {
            let mut slots = Slots::new();
            let id = slots.writes.request(false, false, WORK).expect("starts");
            slots.end(true);
            let id = std::num::NonZeroU64::new(id);
            assert_eq!(slots.writes.arrives(id), Arrival::Wanted);
            assert_eq!(slots.writes.arrives(id), Arrival::Dropped, "delivered once");
            assert_eq!(slots.writes.arrives(None), Arrival::NotAWrite);
        }

        /// Issue 639 AC-2: a Draft of another account stays wherever it is (panel, slot, in flight),
        /// and so does every other card; with nothing of that account open, nothing changes.
        #[test]
        fn issue639_ac2_another_accounts_draft_and_other_cards_stay() {
            let mut slots = Slots::new();
            let (serial, _) = slots.command.arm(mail_step(card_of(WORK)));
            slots.restoring = Some((serial, writing()));
            slots.buffer = Some(());
            slots.parked = Some((mail_step(Step::ReadFirst(target_of(WORK))), writing()));
            let id = slots.writes.request(false, false, WORK).expect("starts");
            let ended = slots.end(true);
            assert!(ended.steps.is_empty());
            assert_eq!(ended.settle, None);
            assert!(!ended.writing_closes && !ended.parked_changed);
            assert_eq!(slots.command.current(), Some(serial));
            assert!(slots.restoring.is_some() && slots.buffer.is_some() && slots.parked.is_some());
            assert!(slots.writes.delivered(id), "its result still shows");

            // Cards that are not an open Draft, the personal account's included: its "Turn on
            // drafts" card, a saved Draft's card, a choice of threads, a notice.
            for step in [
                mail_step(Step::DraftsOff),
                mail_step(Step::Saved(None)),
                mail_step(Step::Pick(Vec::new())),
                crate::voice_commands::Step::Notice(None),
            ] {
                let mut slots = Slots::new();
                slots.command.arm(step);
                let ended = slots.end(false);
                assert!(ended.steps.is_empty() && ended.settle.is_none());
                assert!(slots.command.step().is_some());
            }
        }
        /// Issue 639 AC-1 (review of PR 822): a Draft shown with no way back changes no mark;
        /// a result parked behind its own "Writing a draft…" state closes that state when it is
        /// on the panel, as R-15c's close does; a Draft on its way back leaves nothing waiting
        /// behind a writing state.
        #[test]
        fn issue639_ac1_a_draft_parked_behind_its_writing_state_closes_it() {
            let mut slots = Slots::new();
            slots.command.arm(mail_step(card_of(PERSONAL)));
            let ended = slots.end(false);
            assert!(
                !ended.parked_changed,
                "nothing was parked or on its way back"
            );

            for shown in [true, false] {
                let mut slots = Slots::new();
                slots.parked = Some((mail_step(card_of(PERSONAL)), writing()));
                let id = slots.writes.begin(PERSONAL).expect("starts");
                assert!(slots.writes.delivered(id));
                slots.writes.parked_behind();
                let ended = slots.end(shown);
                assert_eq!(ended.writing_closes, shown, "its writing state closes");
            }

            let mut slots = Slots::new();
            let (serial, _) = slots.command.arm(mail_step(card_of(PERSONAL)));
            slots.restoring = Some((serial, writing()));
            let id = slots.writes.begin(PERSONAL).expect("starts");
            assert!(slots.writes.delivered(id));
            slots.writes.parked_behind();
            let ended = slots.end(true);
            assert!(ended.parked_changed && ended.writing_closes);
            assert!(
                !slots.writes.cancel(),
                "nothing waits behind a writing state"
            );
        }
    }
}
