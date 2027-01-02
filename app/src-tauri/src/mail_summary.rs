//! Summaries in Chat (specs/381-mail-triage, slice 5): "Hyper, summarize the mail from Alex"
//! finds the thread on this Mac, reads it, and shows a short summary from the answers model on
//! the answer card and in a new Chat thread tied to that mail thread (R-21, R-22). In that
//! thread every way to ask re-reads the mail and offers no tools (R-23, R-23a); "draft a
//! response" goes through the router to slice 4's card (R-23, R-23b).
//!
//! The steps ride in slice 4's card slot (`mail_draft::Step`), so the card, its keys and its one
//! command log row are the ones every command uses. The thread read lives only in the turn that
//! needed it (R-14). The last draft shown in a Chat thread is kept here, in memory, and gone on
//! restart (R-24).

use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use hyperme_platform::history::MailRef;

use crate::mail_draft::{ChatDraft, Step, Target};
use crate::pill::{CommandStep, CommandView};

/// The Chat thread's line after ↵ saved a draft, never the draft's text (R-24).
pub const SAVED: &str = "Draft saved in Gmail";
/// The Chat thread's line after Esc on a draft (R-24).
pub const DROPPED: &str = "Draft dropped";

/// One thread on the choice card (R-21): what the pick runs, and how the card names it (the
/// sender and the subject, from the mail cache). Its `Debug` names neither (R-30).
#[derive(Clone, PartialEq, Eq)]
pub struct Choice {
    pub target: Target,
    pub title: String,
}

impl std::fmt::Debug for Choice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Choice").finish_non_exhaustive()
    }
}

/// A summary to run (R-22): its thread, the Chat thread's title, and whether the user set the
/// read to Ask, so "Read this thread?" comes first (R-14b).
#[derive(Clone, PartialEq, Eq)]
pub struct Plan {
    pub target: Target,
    pub title: String,
    pub asks: bool,
}

impl std::fmt::Debug for Plan {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Plan")
            .field("asks", &self.asks)
            .finish_non_exhaustive()
    }
}

/// A Chat thread tied to a mail thread.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InMail {
    pub thread: i64,
    pub mail: MailRef,
}

/// What a mail turn in Chat is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Asked {
    /// A new summary: its thread is tied to `mail` with `title`. `approved`: the user said yes
    /// on "Read this thread?" (R-14b), which then holds for the thread's follow-ups.
    Summary {
        mail: MailRef,
        title: String,
        approved: bool,
    },
    /// Any later turn of a mail thread: typed, spoken, Regenerate or Switch model (R-23a).
    FollowUp(MailRef),
}

// --- What is kept in memory ------------------------------------------------------------------

/// The last draft shown in a mail thread in Chat (R-24), and whether a draft of that thread is
/// already in Gmail (R-20b). Its `Debug` holds no text.
#[derive(Clone, PartialEq, Eq)]
pub struct LastDraft {
    pub text: String,
    pub saved: bool,
}

impl std::fmt::Debug for LastDraft {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LastDraft")
            .field("saved", &self.saved)
            .finish_non_exhaustive()
    }
}

/// What this run of the app remembers per Chat thread, each entry with the mail thread it is
/// about: SQLite may give a deleted thread's id to a new one, so an entry is used only for the
/// same mail thread, and a new tie clears the id (second review of PR 521). Never written to
/// disk (R-24).
#[derive(Default)]
struct Memory {
    drafts: BTreeMap<i64, (MailRef, LastDraft)>,
    /// Threads whose read the user said yes to on "Read this thread?" (R-14b).
    approved: BTreeMap<i64, MailRef>,
}

static MEMORY: Mutex<Memory> = Mutex::new(Memory {
    drafts: BTreeMap::new(),
    approved: BTreeMap::new(),
});

fn memory() -> MutexGuard<'static, Memory> {
    MEMORY.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The last draft shown in `thread` about `mail`, if any.
pub fn last_draft(thread: i64, mail: &MailRef) -> Option<LastDraft> {
    memory()
        .drafts
        .get(&thread)
        .filter(|(about, _)| about == mail)
        .map(|(_, draft)| draft.clone())
}

/// A draft of `thread` about `mail` is on its card now (R-24). Whether one was saved before
/// stays.
pub fn shown(thread: i64, mail: &MailRef, text: &str) {
    let saved = last_draft(thread, mail).is_some_and(|d| d.saved);
    memory().drafts.insert(
        thread,
        (
            mail.clone(),
            LastDraft {
                text: text.to_owned(),
                saved,
            },
        ),
    );
}

fn mark_saved(thread: i64, mail: &MailRef) {
    if let Some((about, draft)) = memory().drafts.get_mut(&thread)
        && about == mail
    {
        draft.saved = true;
    }
}

fn approve(thread: i64, mail: &MailRef) {
    memory().approved.insert(thread, mail.clone());
}

fn approved(thread: i64, mail: &MailRef) -> bool {
    memory().approved.get(&thread) == Some(mail)
}

/// Clears what memory holds for `thread`: it was just tied to a mail thread, so anything kept
/// under its id belonged to another (second review of PR 521).
pub fn clear(thread: i64) {
    let mut memory = memory();
    memory.drafts.remove(&thread);
    memory.approved.remove(&thread);
}

/// Forgets every thread for which `alive` says no: a thread deleted, expired or closed with
/// Keep chats off leaves nothing about its mail behind (R-24a).
pub fn forget(alive: impl Fn(i64) -> bool) {
    let mut memory = memory();
    memory.drafts.retain(|thread, _| alive(*thread));
    memory.approved.retain(|thread, _| alive(*thread));
}

/// The last draft of a thread goes when it `has` what was forgotten (spec 12 R-130), or the next
/// follow-up would send it to the model again.
pub fn forget_drafts(has: &dyn Fn(&str) -> bool) {
    memory().drafts.retain(|_, (_, draft)| !has(&draft.text));
}

// --- Cards -----------------------------------------------------------------------------------

/// The choice card when several threads fit (R-21, spec 27 R-24): each by sender and subject,
/// keyed 1 to 3; nothing is read until one is picked.
pub fn choose_view(choices: &[Choice]) -> CommandView {
    CommandView {
        serial: 0,
        step: CommandStep::Choose,
        title: "Which mail?".to_owned(),
        lines: vec![],
        options: choices.iter().map(|c| c.title.clone()).collect(),
        main: None,
        second: None,
        third: None,
        attention: None,
        similar: Vec::new(),
        note: None,
        draft: None,
        ask: None,
        sheet_frame: false,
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

/// The card when nothing matches (R-21), saying what was checked (issue 644, AC-8, AC-10).
pub fn no_match_view(words: &str, checked: hyperme_core::mail::summary::Checked) -> CommandView {
    as_card(crate::mail_draft::failed_view(
        "No mail found",
        &hyperme_core::mail::summary::no_match_line(words, checked),
        false,
    ))
}

/// A summary's card borrowed from the Draft's builders stays at the card's size: only the Draft
/// moves to the sheet's frame (spec 577 D-2).
fn as_card(view: CommandView) -> CommandView {
    CommandView {
        sheet_frame: false,
        ..view
    }
}

/// The words that name the thread: stage 3's `thread` field, or everything said.
pub fn thread_words<'a>(arguments: &'a serde_json::Value, said: &'a str) -> &'a str {
    arguments["thread"]
        .as_str()
        .filter(|w| !w.trim().is_empty())
        .unwrap_or(said)
}

/// A choice for a cached thread.
pub fn choice(thread: &hyperme_core::sync::MailMeta) -> Choice {
    Choice {
        target: Target {
            account: thread.account.clone(),
            thread: thread.id.clone(),
            chat: None,
        },
        title: hyperme_core::mail::summary::title(thread),
    }
}

/// A draft asked in the mail thread `in_mail` with the follow-up `words` (R-15, R-19, R-20b):
/// `earlier` are the thread's turns so far, read when the draft is routed, before the answer
/// card can close and, with Keep chats off, take the thread (second review of PR 521). Their
/// questions are all the user's own words.
pub fn chat_target(
    in_mail: &InMail,
    words: &str,
    (forgets, earlier): (u64, Vec<hyperme_core::chat::Earlier>),
) -> Target {
    let mut said: Vec<String> = earlier.iter().map(|e| e.question.clone()).collect();
    said.push(words.to_owned());
    Target {
        account: in_mail.mail.account.clone(),
        thread: in_mail.mail.thread.clone(),
        chat: Some(ChatDraft {
            thread: in_mail.thread,
            words: words.to_owned(),
            said,
            second: last_draft(in_mail.thread, &in_mail.mail).is_some_and(|d| d.saved),
            earlier,
            forgets,
            agent: false,
            sender: None,
        }),
    }
}

/// `target` with what its chat says after `forgets` runs of Forget, when that is not what it copied;
/// `again` reads the chat. The agent's holds nothing of a chat.
pub fn as_left(
    target: Target,
    forgets: u64,
    again: impl FnOnce(&InMail) -> Vec<hyperme_core::chat::Earlier>,
) -> Target {
    match &target.chat {
        Some(chat) if !chat.agent && chat.forgets != forgets => {
            let in_mail = InMail {
                thread: chat.thread,
                mail: mail_of(&target),
            };
            chat_target(&in_mail, &chat.words, (forgets, again(&in_mail)))
        }
        _ => target,
    }
}

/// Whether a turn may be regenerated (R-23a): a draft's line ("Draft saved in Gmail", "Draft
/// dropped") may not, since a draft ends on its card; its follow-up redoes it.
pub fn regenerable(answer: Option<&str>) -> Result<(), String> {
    if matches!(answer, Some(SAVED | DROPPED)) {
        Err("A draft is redone from a follow-up: say what to change".to_owned())
    } else {
        Ok(())
    }
}

/// The mail thread a draft's target answers.
pub fn mail_of(target: &Target) -> MailRef {
    MailRef {
        account: target.account.clone(),
        thread: target.thread.clone(),
    }
}

/// Whether text typed in Chat goes to the router as the mail command first (issue 644): only
/// in a thread not tied to a mail, whose follow-ups take R-23 (AC-7), and when the `mail` row's
/// words open it (AC-3). Local: otherwise no router is asked
/// and Chat answers as before.
pub fn typed_is_mail(config: &hyperme_core::config::Config, tied: bool, text: &str) -> bool {
    use hyperme_core::commands::keywords::KeywordTable;
    !tied
        && KeywordTable::new(&config.commands.keywords)
            .rows_said(text)
            .contains(&hyperme_core::mail::summary::SUMMARY_ROW)
}

/// The router's tools for text typed in Chat (issue 644, AC-3): `summarize_mail`, and those
/// that leave the words a Chat question or plain words. No command that acts.
pub fn mail_only(
    registry: hyperme_core::commands::tools::ToolRegistry,
) -> hyperme_core::commands::tools::ToolRegistry {
    const KEEP: [&str; 4] = [
        hyperme_core::mail::summary::SUMMARIZE_MAIL,
        "answer",
        "today",
        "just_dictation",
    ];
    let off: Vec<String> = registry
        .tools()
        .iter()
        .map(|tool| tool.name.clone())
        .filter(|name| !KEEP.contains(&name.as_str()))
        .collect();
    registry.without(&off)
}

/// The mail tools the router offers: `summarize_mail`, and `draft_reply` only in a mail thread
/// (R-1, R-23).
pub fn with_tools(
    registry: hyperme_core::commands::tools::ToolRegistry,
    in_mail: Option<&InMail>,
) -> hyperme_core::commands::tools::ToolRegistry {
    let registry = registry.with_mail();
    if in_mail.is_some() {
        registry.with_draft_reply()
    } else {
        registry
    }
}

// --- The app side ----------------------------------------------------------------------------

#[cfg(target_os = "macos")]
mod app {
    use super::*;
    use hyperme_core::actions::Gate;
    use hyperme_core::approval::OpenCards;
    use hyperme_core::mail::draft;
    use hyperme_core::mail::summary::{self, Kind, Located};
    use hyperme_core::sync::{MailStore, ThreadMessage};
    use tauri::AppHandle;

    use crate::door::DOOR;
    use crate::voice_commands::{End, Said};

    type Next = (crate::voice_commands::Step, CommandView);

    fn mail(step: Step, said: Said) -> crate::voice_commands::Step {
        crate::voice_commands::Step::Mail {
            step,
            said: Some(said),
        }
    }

    /// The mail thread of Chat thread `thread`.
    pub fn in_mail(app: &AppHandle, thread: i64) -> Option<InMail> {
        let mail = crate::runtime::with_history(app, |h| h.mail_ref(thread))
            .ok()
            .flatten()?;
        Some(InMail { thread, mail })
    }

    /// The mail thread of the answer card on screen, for a spoken follow-up (R-23a).
    pub fn open_in_mail(app: &AppHandle) -> Option<InMail> {
        let thread = crate::runtime::shown_answer_thread(app)?;
        in_mail(app, thread)
    }

    /// Forgets what memory holds about threads that are gone (R-24a).
    pub fn prune(app: &AppHandle) {
        forget(|thread| {
            crate::runtime::with_history(app, |h| h.mail_ref(thread))
                .ok()
                .flatten()
                .is_some()
        });
    }

    fn now() -> time::UtcDateTime {
        use hyperme_core::scheduler::Clock;
        hyperme_platform::presence::MacClock.now()
    }

    fn today() -> time::Date {
        use hyperme_core::schedule::Zone;
        use hyperme_core::scheduler::Clock;
        use hyperme_platform::presence::MacClock;
        let now = MacClock.now();
        now.to_offset(MacClock.offset_at(now)).date()
    }

    /// The cached threads of every account that can read a thread now.
    fn readable(app: &AppHandle) -> Vec<hyperme_core::sync::MailMeta> {
        let all = crate::tasks::shared_store(app)
            .and_then(|store| store.all(None).ok())
            .unwrap_or_default();
        let mut can: BTreeMap<String, bool> = BTreeMap::new();
        all.into_iter()
            .filter(|t| {
                *can.entry(t.account.clone()).or_insert_with(|| {
                    crate::mail_draft::place(app, &t.account).is_ok_and(|place| {
                        hyperme_core::mail::thread_reader(&place.registry, &place.entry.connector)
                            .is_some()
                    })
                })
            })
            .collect()
    }

    /// "Hyper, summarize the mail from …" (R-21): the thread found on this Mac from the words,
    /// else by one search in Gmail (issue 644, AC-8), then the summary; several give the choice
    /// card; none, the line. No thread is read here.
    pub async fn route(
        app: &AppHandle,
        arguments: &serde_json::Value,
        said: &Said,
    ) -> (crate::voice_commands::Step, Option<CommandView>) {
        let words = thread_words(arguments, &said.text).to_owned();
        let app2 = app.clone();
        let cached = tokio::task::spawn_blocking(move || readable(&app2))
            .await
            .unwrap_or_default();
        let located = summary::locate(&words, &said.text, &cached, now(), |terms| {
            search(app, terms)
        })
        .await;
        match located {
            Located::None(checked) => (
                crate::voice_commands::Step::Notice(None),
                Some(no_match_view(&words, checked)),
            ),
            Located::One(thread) => planned(app, choice(&thread), said.clone()),
            Located::Several(threads) => {
                let choices: Vec<Choice> = threads.iter().map(choice).collect();
                let view = choose_view(&choices);
                (mail(Step::Pick(choices), said.clone()), Some(view))
            }
        }
    }

    /// One search in Gmail with the user's words `terms` (issue 644, AC-8), in every account
    /// whose search the user left on Read, all at once: the preset's own search, through Gmail's
    /// approval cards, under one deadline, the thread read's (R-14a). Only the words go to
    /// Google; nothing found is kept. An account whose search is Ask or Off is skipped, as no
    /// card can ask here; with none left, no search is tried.
    async fn search(app: &AppHandle, terms: Vec<String>) -> summary::Search {
        let Ok(config) = crate::runtime::config(app) else {
            return summary::Search::NotTried;
        };
        let places: Vec<(String, crate::mail_draft::Place)> = config
            .connectors
            .accounts
            .iter()
            .filter(|a| a.enabled)
            .filter_map(|a| {
                let account = a.id();
                crate::mail_draft::place(app, &account)
                    .ok()
                    .map(|place| (account, place))
            })
            .collect();
        let cards = OpenCards::default();
        let accounts: Vec<_> = places
            .iter()
            .filter(|(_, place)| {
                let Some(pull) =
                    hyperme_core::mail::thread_reader(&place.registry, &place.entry.connector)
                else {
                    return false;
                };
                !pull.search.is_empty()
                    && place
                        .connector()
                        .is_ok_and(|c| matches!(draft::read_check(c, &pull.tool), Ok(Gate::Run)))
            })
            .filter_map(|(account, place)| {
                crate::mail_draft::mail_caller(app, place, account, &cards, true)
                    .ok()
                    .map(|(caller, pull)| (account.clone(), caller, pull))
            })
            .collect();
        summary::search_all(
            &accounts,
            &terms,
            now(),
            crate::mail_draft::DEADLINE,
            &cards,
        )
        .await
    }

    /// The summary of `choice`, once the user's switch for the read says how (R-14b): Off ends
    /// on its line, Ask shows "Read this thread?", Read runs it once the dictation has ended.
    fn planned(
        app: &AppHandle,
        choice: Choice,
        mut said: Said,
    ) -> (crate::voice_commands::Step, Option<CommandView>) {
        said.account = Some(choice.target.account.clone());
        let account = choice.target.account.clone();
        let label = account
            .split_once(':')
            .map_or(account.as_str(), |(_, l)| l)
            .to_owned();
        let gate = crate::mail_draft::place(app, &account).and_then(|place| {
            let connector = place.connector()?;
            let pull = hyperme_core::mail::thread_reader(&place.registry, &place.entry.connector)
                .ok_or("This account cannot read a thread")?;
            let tool = pull.body_tool.clone().unwrap_or_default();
            draft::read_check(connector, &tool).map_err(|r| r.words(&label))
        });
        let plan = |asks| Plan {
            target: choice.target.clone(),
            title: choice.title.clone(),
            asks,
        };
        match gate {
            Err(why) => (
                crate::voice_commands::Step::Notice(None),
                Some(as_card(crate::mail_draft::failed_view(
                    "No summary",
                    &why,
                    false,
                ))),
            ),
            Ok(Gate::Confirm) => (
                mail(Step::Summary(Box::new(plan(true))), said),
                Some(as_card(crate::mail_draft::read_first_view(&account))),
            ),
            Ok(_) => (mail(Step::Summary(Box::new(plan(false))), said), None),
        }
    }

    /// Summarise in Chat from the native quick panel's ⋯ on a mail row (spec 1049, 5.6): the
    /// thread is known, so the summary runs as a pick of it on the choice card does (R-21, R-22):
    /// the user's switch for the read decides (R-14b), and its card takes the panel's place, as
    /// a command typed in the ask box does (spec 391 R-53). Nothing is read before this.
    pub fn summarise_thread(app: &AppHandle, thread: &hyperme_core::sync::MailMeta) {
        let said = Said {
            words: String::new(),
            pid: None,
            dictation: None,
            tool: summary::SUMMARIZE_MAIL.to_owned(),
            text: "Summarise in Chat".to_owned(),
            label: "Mail summary",
            class: "read",
            fields: None,
            field: None,
            steps: vec!["From the quick panel".to_owned()],
            link: None,
            trace_key: None,
            retry_of: None,
            account: None,
            again: None,
            alive: crate::voice_commands::Alive::default(),
            agent: None,
        };
        let (step, card) = planned(app, choice(thread), said);
        crate::runtime::command_from_box(app, step, card);
    }

    /// A pick, 1 to 3, on the choice card (R-21). Out of range: the same card again.
    pub async fn pick(app: &AppHandle, step: Step, said: Option<Said>, n: u8) -> Option<Next> {
        let said = said?;
        let Step::Pick(choices) = step else {
            crate::voice_commands::dropped(
                app,
                crate::voice_commands::Step::Mail {
                    step,
                    said: Some(said),
                },
            );
            return None;
        };
        let Some(choice) = usize::from(n)
            .checked_sub(1)
            .and_then(|i| choices.get(i))
            .cloned()
        else {
            let view = choose_view(&choices);
            return Some((mail(Step::Pick(choices), said), view));
        };
        match planned(app, choice, said.clone()) {
            (crate::voice_commands::Step::Mail { step, said }, None) => {
                start(app, step, said).await
            }
            (step @ crate::voice_commands::Step::Notice(_), Some(view)) => {
                crate::voice_commands::ended(app, End::Failed, &said, None);
                Some((step, view))
            }
            (step, Some(view)) => Some((step, view)),
            (step, None) => {
                crate::voice_commands::dropped(app, step);
                None
            }
        }
    }

    /// A step the runtime runs once the dictation has ended: a Chat draft or a summary.
    pub async fn start(app: &AppHandle, step: Step, said: Option<Said>) -> Option<Next> {
        let said = said?;
        match step {
            Step::Start(target) => {
                let target = after_forget(app, target).await;
                Some(crate::mail_draft::requested(app, target, said).await)
            }
            Step::Summary(plan) => summarize(app, *plan, said).await,
            other => {
                crate::voice_commands::dropped(
                    app,
                    crate::voice_commands::Step::Mail {
                        step: other,
                        said: Some(said),
                    },
                );
                None
            }
        }
    }

    /// The draft asked in a chat waits here for a Forget that is running, where no dictation waits with
    /// it. From here on its command stops the next one.
    async fn after_forget(app: &AppHandle, target: Target) -> Target {
        // The agent's starts with its answer, which is still in.
        if target.chat.as_ref().is_none_or(|chat| chat.agent) {
            return target;
        }
        let _door = DOOR.enter().await;
        as_left(target, DOOR.times_closed(), |was| {
            // Its id may be another chat's by now.
            let same = in_mail(app, was.thread).filter(|now| now == was);
            same.map(|chat| earlier(app, chat.thread))
                .unwrap_or_default()
        })
    }

    fn earlier(app: &AppHandle, thread: i64) -> Vec<hyperme_core::chat::Earlier> {
        crate::runtime::with_history(app, |h| h.turns(thread))
            .map(|turns| crate::chats::earlier_of(turns, None))
            .unwrap_or_default()
    }

    /// What a summary of `plan` asks of Chat: a new thread tied to its mail thread (R-22).
    fn asked_of(plan: &Plan) -> Asked {
        Asked::Summary {
            mail: mail_of(&plan.target),
            title: plan.title.clone(),
            approved: plan.asks,
        }
    }

    /// The summary on the answer card and in a new Chat thread tied to the mail thread (R-22),
    /// as a question's answer streams (spec 271, R-1 to R-4). The command ends with its row:
    /// the words said, the label, the account and the outcome (R-32).
    pub async fn summarize(app: &AppHandle, plan: Plan, mut said: Said) -> Option<Next> {
        said.account = Some(plan.target.account.clone());
        let asked = asked_of(&plan);
        match crate::chats::summary_into_card(app, &said.text, said.dictation, asked).await {
            Ok(crate::chats::Spoken::Answered) => {
                summary_ended(app, said, Ended::Shown);
                None
            }
            Ok(crate::chats::Spoken::Failed(why)) => {
                summary_ended(app, said, Ended::Failed(Some(why)));
                None
            }
            Ok(crate::chats::Spoken::Cancelled) => {
                summary_ended(app, said, Ended::Dropped);
                None
            }
            Err(why) => {
                summary_ended(app, said, Ended::Failed(None));
                Some((
                    crate::voice_commands::Step::Notice(None),
                    as_card(crate::mail_draft::failed_view("No summary", &why, false)),
                ))
            }
        }
    }

    /// How a summary ended, for its command row (R-32).
    enum Ended {
        Shown,
        /// With why, when it is known here.
        Failed(Option<String>),
        Dropped,
    }

    /// Ends a summary's command with its row: the words, the label, the account and the
    /// outcome (R-32), spoken or typed in Chat alike.
    fn summary_ended(app: &AppHandle, mut said: Said, ended: Ended) {
        let end = match ended {
            Ended::Shown => {
                said.steps.push("Summary shown".to_owned());
                End::Done
            }
            Ended::Failed(Some(why)) => {
                said.steps.push(format!("No summary: {why}"));
                End::Failed
            }
            Ended::Failed(None) => {
                said.steps.push("No summary".to_owned());
                End::Failed
            }
            Ended::Dropped => End::Dropped,
        };
        crate::voice_commands::ended(app, end, &said, None);
    }

    /// [`summarize`] for a summary typed in Chat (issue 644, AC-1): streamed into the Chat page
    /// in a new thread tied to the mail thread, whose id comes back for the page; the command
    /// ends with its row as the spoken one does.
    async fn summarize_in_page(app: &AppHandle, plan: Plan, mut said: Said) -> Result<i64, String> {
        said.account = Some(plan.target.account.clone());
        let asked = asked_of(&plan);
        match crate::chats::summary_into_page(app, &said.text, asked).await {
            Ok((thread, answered)) => {
                let ended = if answered {
                    Ended::Shown
                } else {
                    Ended::Failed(None)
                };
                summary_ended(app, said, ended);
                Ok(thread)
            }
            Err(why) => {
                summary_ended(app, said, Ended::Failed(Some(why.clone())));
                Err(why)
            }
        }
    }

    /// Text typed in a Chat thread not tied to a mail that opens with the `mail` row's words
    /// (issue 644): the router, offered only the mail command (AC-3), decides. A summary that
    /// need not ask first streams into the page (AC-1); a choice, "Read this thread?" or the
    /// no-match card shows as from the quick sheet's box (AC-2), and the page stays on `thread`.
    /// `None`: no mail command, or the router failed or took too long; Chat then answers the
    /// words as before, so no question is lost.
    pub async fn ask_typed_new(
        app: &AppHandle,
        thread: Option<i64>,
        text: &str,
    ) -> Option<Result<Option<i64>, String>> {
        match typed_next(crate::voice_commands::typed_mail(app, text).await) {
            TypedNext::Chat => None,
            TypedNext::Summary(plan, said) => {
                Some(summarize_in_page(app, *plan, said).await.map(Some))
            }
            TypedNext::Card(step, card) => {
                crate::runtime::command_from_box(app, *step, card);
                Some(Ok(thread))
            }
        }
    }

    /// What the router's answer for text typed in Chat leads to (issue 644).
    pub(crate) enum TypedNext {
        /// A summary that need not ask first: streamed into the page (AC-1).
        Summary(Box<Plan>, Said),
        /// A choice, "Read this thread?" or the no-match card, shown as from the box (AC-2).
        Card(Box<crate::voice_commands::Step>, Option<CommandView>),
        /// No mail command, or the router failed or took too long: Chat answers (AC-3).
        Chat,
    }

    /// [`TypedNext`] for the router's answer `typed`. Pure.
    pub(crate) fn typed_next(typed: crate::voice_commands::Typed) -> TypedNext {
        use crate::voice_commands::Typed;
        let Typed::Card(step, card) = typed else {
            return TypedNext::Chat;
        };
        match (*step, card) {
            (
                crate::voice_commands::Step::Mail {
                    step: Step::Summary(plan),
                    said: Some(said),
                },
                None,
            ) if !plan.asks => TypedNext::Summary(plan, said),
            (step, card) => TypedNext::Card(Box::new(step), card.map(|view| *view)),
        }
    }

    /// "Draft a response" in a mail thread (R-23): the draft path of slice 4 with the follow-up
    /// as the user's words, once the dictation has ended.
    pub fn draft_step(
        app: &AppHandle,
        in_mail: &InMail,
        said: &Said,
    ) -> (crate::voice_commands::Step, Option<CommandView>) {
        // Counted first, and read now, while the thread is sure to exist (Keep chats off, R-24a).
        let earlier = (DOOR.times_closed(), earlier(app, in_mail.thread));
        let target = chat_target(in_mail, &said.text, earlier);
        let mut said = said.clone();
        said.account = Some(target.account.clone());
        (mail(Step::Start(target), said), None)
    }

    /// Keeps `line` as a turn of the Chat thread the draft was asked in (R-24): the follow-up's
    /// words and the line, never the draft. A thread gone (Keep chats off) keeps nothing. In the
    /// agent's, its own turn says how the draft ended ([`crate::agent::say_ended`]).
    pub fn note(app: &AppHandle, chat: &ChatDraft, line: &str) {
        if chat.agent {
            return;
        }
        let kept = crate::runtime::with_history_mut(app, |h| {
            h.ask_answered(Some(chat.thread), &chat.words, None, line)
        });
        if kept.is_ok() {
            crate::home::refresh(app, &format!("chat/{}", chat.thread));
        }
        prune(app);
    }

    /// ↵ saved the draft (R-20b, R-24).
    pub fn saved(app: &AppHandle, target: &Target) {
        let Some(chat) = &target.chat else {
            return;
        };
        mark_saved(chat.thread, &mail_of(target));
        note(app, chat, SAVED);
    }

    /// The runtime let go of a step: Esc on a Chat draft's card keeps "Draft dropped" (R-24).
    pub fn dropped(app: &AppHandle, step: &crate::voice_commands::Step) {
        if let crate::voice_commands::Step::Mail {
            step: Step::Card(card),
            said: Some(_),
        } = step
            && let Some(chat) = &card.target.chat
        {
            note(app, chat, DROPPED);
        }
    }

    /// Answers a mail turn in Chat (R-22, R-23, R-23a): the turn kept first, the thread read
    /// again through Gmail's approval cards within the draft's deadline (R-14a), then the
    /// answers model with the read wrapped and no tools, its own deadline counted from the end
    /// of the read (R-37). Nothing of the read is kept (R-14).
    #[allow(clippy::too_many_arguments)]
    pub async fn answer(
        app: &AppHandle,
        thread: Option<i64>,
        except: Option<i64>,
        question: &str,
        from: Option<hyperme_core::traits::DictationId>,
        model: Option<&str>,
        asked: Asked,
        on_thread: impl FnOnce(crate::chats::TurnKept),
        on_text: impl FnMut(&str),
    ) -> Result<(i64, hyperme_core::chat::AnswerOutcome), String> {
        let (mail, kind, tie, approve_new) = match asked {
            Asked::Summary {
                mail,
                title,
                approved,
            } => (mail.clone(), Kind::Summary, Some((mail, title)), approved),
            Asked::FollowUp(mail) => {
                // Regenerating the summary itself is a summary again.
                let first = thread.is_none_or(|id| {
                    crate::runtime::with_history(app, |h| h.turns(id))
                        .map(|turns| turns.iter().all(|t| Some(t.id) == except))
                        .unwrap_or(true)
                });
                let kind = if first { Kind::Summary } else { Kind::FollowUp };
                (mail, kind, None, false)
            }
        };
        let place = crate::mail_draft::place(app, &mail.account)?;
        let ok_to_read = approve_new || thread.is_some_and(|t| approved(t, &mail));
        let approved_mail = mail.clone();
        let reader = app.clone();
        let read = Box::pin(async move { read(&reader, &place, &mail, ok_to_read).await });
        let turn = crate::chats::MailTurn {
            kind,
            tie,
            read,
            today: today(),
        };
        crate::chats::run_turn(
            app,
            || crate::chats::setup(app, hyperme_core::config::Task::Email, model),
            thread,
            except,
            question,
            from,
            &hyperme_core::chat::NoTools,
            Some(turn),
            |kept| {
                if approve_new {
                    approve(kept.thread, &approved_mail);
                }
                on_thread(kept);
            },
            on_text,
        )
        .await
    }

    /// Reads the mail thread for one turn (R-14, R-14a, R-14b). Its error holds the kind only,
    /// never the server's or the mail's words (R-30).
    async fn read(
        app: &AppHandle,
        place: &crate::mail_draft::Place,
        mail: &MailRef,
        ok_to_read: bool,
    ) -> Result<Vec<ThreadMessage>, String> {
        let label = place.entry.label.clone();
        let connector = place.connector()?;
        let pull = hyperme_core::mail::thread_reader(&place.registry, &place.entry.connector)
            .ok_or("This account cannot read a thread")?;
        let tool = pull.body_tool.clone().unwrap_or_default();
        match draft::read_check(connector, &tool) {
            Err(refusal) => return Err(refusal.words(&label)),
            Ok(Gate::Confirm) if !ok_to_read => {
                return Err(format!(
                    "Reading mail asks first for {label}: ask for the summary again"
                ));
            }
            Ok(_) => {}
        }
        let cards = OpenCards::default();
        let (caller, pull) =
            crate::mail_draft::mail_caller(app, place, &mail.account, &cards, false)?;
        let read = hyperme_core::approval::within(
            crate::mail_draft::DEADLINE,
            &cards,
            hyperme_core::sync::read_thread(&caller, pull, &mail.thread),
        )
        .await
        .ok_or_else(|| "Took too long to read the thread".to_owned())?;
        read.map_err(|error| read_failure(error, &label))
    }

    /// A follow-up typed in a mail thread in Chat (R-23, R-23b): the router gets its words
    /// alone; a draft ends on the card, a question is answered from the mail read again, and
    /// any other command runs as if said alone.
    pub async fn ask_typed(app: &AppHandle, in_mail: InMail, text: &str) -> Result<i64, String> {
        match crate::voice_commands::typed_in(app, text, Some(&in_mail)).await {
            crate::voice_commands::Typed::Card(step, card) => {
                crate::runtime::command_from_box(app, *step, card.map(|view| *view));
                Ok(in_mail.thread)
            }
            // The door to the agent is never offered in a mail thread (spec 922, R-6).
            crate::voice_commands::Typed::Chat | crate::voice_commands::Typed::WorkItOut => {
                crate::chats::ask_in_thread(app, in_mail.thread, text).await
            }
            crate::voice_commands::Typed::Failed(why) => Err(why),
        }
    }
}

/// A failed thread read for a summary or follow-up: logged by its kind alone, and the card's
/// words, with nothing of the server's error (spec 381 R-30).
#[cfg(target_os = "macos")]
pub fn read_failure(error: hyperme_core::sync::SyncError, label: &str) -> String {
    use hyperme_core::sync::SyncError;
    let (kind, words) = match error {
        SyncError::NeedsUser(state) => (
            "not_approved",
            format!("Nothing was read: {}", state.words().to_lowercase()),
        ),
        SyncError::SignInAgain => ("sign_in_again", format!("Sign in again to {label}")),
        SyncError::Failed(_)
        | SyncError::ScopeMissing(_)
        | SyncError::NotFound
        | SyncError::Withheld => ("read", "Couldn't read the thread".to_owned()),
    };
    tracing::warn!("mail summary: {kind}");
    words
}

#[cfg(all(target_os = "macos", test))]
use app::{TypedNext, typed_next};
#[cfg(target_os = "macos")]
pub use app::{
    answer, ask_typed, ask_typed_new, draft_step, dropped, in_mail, note, open_in_mail, pick,
    prune, route, saved, start, summarise_thread, summarize,
};

#[cfg(test)]
mod tests {
    use super::*;

    fn alex() -> MailRef {
        MailRef {
            account: "google:personal".to_owned(),
            thread: "t-1042".to_owned(),
        }
    }

    fn sam() -> MailRef {
        MailRef {
            account: "google:work".to_owned(),
            thread: "t-7".to_owned(),
        }
    }

    /// Spec 12 AC-97: a follow-up in a mail chat sends no draft that holds what was forgotten, whatever
    /// was ticked; the draft of another chat stays.
    #[test]
    fn a_draft_with_what_was_forgotten_goes() {
        shown(9_101, &alex(), "Hi Alex, Ana runs the support team.");
        shown(9_102, &sam(), "Hi Sam, Friday works.");
        forget_drafts(&|text| text.contains("runs the support team"));
        assert!(last_draft(9_101, &alex()).is_none());
        assert!(last_draft(9_102, &sam()).is_some());
    }

    /// Spec 12 AC-97 (R-130): a draft that waited for a Forget is written from what its chat says now, with the
    /// user's own new words; with no Forget meanwhile it stays as it was asked, and so does the agent's.
    #[test]
    fn a_draft_that_waited_for_forget_reads_its_chat_again() {
        let says = |question: &str| {
            vec![hyperme_core::chat::Earlier {
                question: question.to_owned(),
                answer: "Yes.".to_owned(),
            }]
        };
        let in_mail = InMail {
            thread: 9_103,
            mail: alex(),
        };
        let asked = || chat_target(&in_mail, "say yes", (4, says("Ana runs the support team")));
        let same = as_left(asked(), 4, |_| panic!("nothing was forgotten"));
        assert_eq!(same.chat, asked().chat);

        let again = as_left(asked(), 5, |was| {
            assert_eq!(*was, in_mail);
            says("Who sells?")
        });
        let chat = again.chat.unwrap();
        assert_eq!((chat.words.as_str(), chat.forgets), ("say yes", 5));
        assert_eq!(chat.earlier, says("Who sells?"));
        assert_eq!(chat.said, ["Who sells?", "say yes"]);
        assert_eq!(
            (again.account, again.thread),
            (alex().account, alex().thread)
        );

        let mut agents = asked();
        agents.chat.as_mut().unwrap().agent = true;
        let left = as_left(agents.clone(), 5, |_| {
            panic!("it holds nothing of the chat")
        });
        assert_eq!(left.chat, agents.chat);
    }

    /// Spec 922 AC-29 (slice 7): the card of a second draft the agent prepares for a mail in the same chat says
    /// that it is one.
    #[test]
    fn a_second_draft_of_the_agents_says_so() {
        let second = |thread: &str| {
            let reply = hyperme_core::agent::change::Reply {
                account: alex().account,
                thread: thread.to_owned(),
                messages: vec!["Tell Alex yes".to_owned()],
                sender: Default::default(),
            };
            Target::of_agent(reply, 9_010).chat.unwrap().second
        };
        shown(9_010, &alex(), "");
        assert!(!second(&alex().thread));
        mark_saved(9_010, &alex());
        assert!(second(&alex().thread));
        assert!(!second("another"));
    }

    /// AC-15 (R-24, R-20b): the last draft shown is kept in memory per thread; a save stays
    /// known for the next card's second-draft line; a thread gone is forgotten.
    #[test]
    fn ac15_the_last_draft_is_kept_in_memory_per_thread() {
        shown(9_001, &alex(), "Hi Alex, Friday works.");
        let kept = last_draft(9_001, &alex()).unwrap();
        assert_eq!(kept.text, "Hi Alex, Friday works.");
        assert!(!kept.saved);
        let in_mail = InMail {
            thread: 9_001,
            mail: alex(),
        };
        let earlier = vec![hyperme_core::chat::Earlier {
            question: "summarize the mail from Alex".to_owned(),
            answer: "Alex asks for a date.".to_owned(),
        }];
        let first = chat_target(&in_mail, "draft a response", (0, earlier.clone()));
        let chat = first.chat.as_ref().unwrap();
        assert!(!chat.second);
        // Second review of PR 521: the earlier turns travel with the draft from routing, so a
        // thread closed meanwhile (Keep chats off) still gives them to the request.
        assert_eq!(chat.earlier, earlier);
        assert_eq!(
            chat.said,
            ["summarize the mail from Alex", "draft a response"]
        );
        mark_saved(9_001, &alex());
        shown(9_001, &alex(), "Hi Alex, Friday.");
        let again = last_draft(9_001, &alex()).unwrap();
        assert_eq!(again.text, "Hi Alex, Friday.");
        assert!(again.saved, "a save stays known");
        let second = chat_target(&in_mail, "make it shorter", (0, vec![]));
        let chat = second.chat.unwrap();
        assert!(chat.second, "R-20b");
        assert_eq!(chat.words, "make it shorter");
        assert!(
            !format!("{chat:?}").contains("shorter"),
            "no words in Debug"
        );
        forget(|thread| thread != 9_001);
        assert!(last_draft(9_001, &alex()).is_none());
    }

    /// Second review of PR 521: SQLite may reuse a deleted thread's id; what memory kept under
    /// it is never used for another mail thread, and a new tie clears it.
    #[test]
    fn a_reused_thread_id_never_sees_another_threads_memory() {
        shown(9_002, &alex(), "Hi Alex.");
        mark_saved(9_002, &alex());
        approve(9_002, &alex());
        assert!(last_draft(9_002, &sam()).is_none());
        assert!(!approved(9_002, &sam()));
        let in_sam = InMail {
            thread: 9_002,
            mail: sam(),
        };
        assert!(
            !chat_target(&in_sam, "draft", (0, vec![]))
                .chat
                .unwrap()
                .second
        );
        clear(9_002);
        assert!(last_draft(9_002, &alex()).is_none());
        assert!(!approved(9_002, &alex()));
    }

    /// R-23a: a draft's line is not regenerated; an answer is.
    #[test]
    fn r23a_a_drafts_line_is_not_regenerated() {
        assert!(regenerable(Some(SAVED)).is_err());
        assert!(regenerable(Some(DROPPED)).is_err());
        assert!(regenerable(Some("Friday the 12th.")).is_ok());
        assert!(regenerable(None).is_ok());
    }

    /// AC-1, AC-15 (R-1, R-23): the router's tools: `summarize_mail`; `draft_reply` only in a
    /// mail thread.
    #[test]
    fn ac1_the_router_tools_follow_the_thread() {
        use hyperme_core::commands::tools::ToolRegistry;
        use hyperme_core::mail::summary::{DRAFT_REPLY, SUMMARIZE_MAIL};
        let in_mail = InMail {
            thread: 4,
            mail: alex(),
        };
        let on = with_tools(ToolRegistry::built_in(), None);
        assert!(on.get(SUMMARIZE_MAIL).is_some() && on.get(DRAFT_REPLY).is_none());
        let in_thread = with_tools(ToolRegistry::built_in(), Some(&in_mail));
        assert!(in_thread.get(DRAFT_REPLY).is_some());
    }

    /// AC-14 (R-21): the choice card names each thread by sender and subject, keyed 1 to 3,
    /// and the no-match card says the R-21 line; stage 3's words name the thread when given.
    #[test]
    fn ac14_choice_and_no_match_cards() {
        let choices = vec![
            Choice {
                target: Target {
                    account: "google:personal".to_owned(),
                    thread: "a".to_owned(),
                    chat: None,
                },
                title: "Alex Rivera · Invoice 1042".to_owned(),
            },
            Choice {
                target: Target {
                    account: "google:personal".to_owned(),
                    thread: "b".to_owned(),
                    chat: None,
                },
                title: "Alex Rivera · Lunch".to_owned(),
            },
        ];
        let view = choose_view(&choices);
        assert_eq!(view.step, CommandStep::Choose);
        assert_eq!(
            view.options,
            ["Alex Rivera · Invoice 1042", "Alex Rivera · Lunch"]
        );
        assert!(!format!("{:?}", choices[0]).contains("Invoice"));
        let none = no_match_view("Nobody", hyperme_core::mail::summary::Checked::Gmail);
        assert_eq!(
            none.lines,
            ["No mail matches \u{2018}Nobody\u{2019} in your inbox in the last two weeks"]
        );
        let args = serde_json::json!({"thread": "Alex"});
        assert_eq!(thread_words(&args, "summarize the mail from Alex"), "Alex");
        let empty = serde_json::json!({"thread": " "});
        assert_eq!(thread_words(&empty, "the words"), "the words");
    }

    /// Issue 644 AC-1, AC-3, AC-7: typed Chat text goes to the router first only in a thread
    /// not tied to a mail, and when the `mail` row's words open it; a task, a ticket, a question
    /// or a mail mentioned later stays an ordinary question, with no router asked.
    #[test]
    fn issue644_only_a_mail_request_typed_in_chat_asks_the_router() {
        let config = hyperme_core::config::Config::parse(
            hyperme_core::config::DEFAULT_CONFIG,
            std::path::Path::new("config.toml"),
        )
        .unwrap();
        let mail = "resume el correo de Northwind";
        assert!(typed_is_mail(&config, false, mail), "AC-1");
        assert!(typed_is_mail(
            &config,
            false,
            "summarize the email about the invoice"
        ));
        assert!(
            !typed_is_mail(&config, true, mail),
            "AC-7: a mail thread takes R-23"
        );
        for other in [
            "add a task to buy milk",
            "create a ticket for the login bug",
            "what is on my list today?",
            "remind me to read the email about the invoice",
            "can you summarize the mail from Northwind?",
        ] {
            assert!(!typed_is_mail(&config, false, other), "AC-3: {other}");
        }
    }

    /// Issue 644 AC-3: the router asked from typed Chat has `summarize_mail` and the tools that
    /// leave the words a Chat question; no task, ticket, event or connector tool that acts.
    #[test]
    fn issue644_typed_chat_offers_the_router_only_the_mail_command() {
        use hyperme_core::commands::tools::ToolRegistry;
        use hyperme_core::mail::summary::SUMMARIZE_MAIL;
        let full = ToolRegistry::built_in().with_mail();
        assert!(full.get("add_tasks").is_some());
        let only = mail_only(full);
        let mut names: Vec<&str> = only.tools().iter().map(|t| t.name.as_str()).collect();
        names.sort_unstable();
        assert_eq!(names, ["answer", "just_dictation", SUMMARIZE_MAIL, "today"]);
    }

    fn typed_said() -> crate::voice_commands::Said {
        crate::voice_commands::Said {
            words: "resume el correo de Northwind".to_owned(),
            pid: None,
            dictation: None,
            tool: hyperme_core::mail::summary::SUMMARIZE_MAIL.to_owned(),
            text: "resume el correo de Northwind".to_owned(),
            label: "Mail summary",
            class: "read",
            fields: None,
            field: None,
            steps: vec!["Typed in Chat".to_owned()],
            link: None,
            trace_key: None,
            retry_of: None,
            account: None,
            again: None,
            alive: crate::voice_commands::Alive::default(),
            agent: None,
        }
    }

    fn summary_step(asks: bool) -> crate::voice_commands::Step {
        crate::voice_commands::Step::Mail {
            step: crate::mail_draft::Step::Summary(Box::new(Plan {
                target: Target {
                    account: "google:personal".to_owned(),
                    thread: "n-1".to_owned(),
                    chat: None,
                },
                title: "Northwind · Invoice 77".to_owned(),
                asks,
            })),
            said: Some(typed_said()),
        }
    }

    /// Issue 644 AC-1, AC-2, AC-3 (review of PR 649): what typed Chat does with the router's
    /// answer. A router failure or timeout, or no command, is answered by Chat; a no-match
    /// notice, a choice or "Read this thread?" shows its card; a summary that need not ask
    /// first streams into the page with its plan and words. Running the summary itself needs
    /// the app, so its tied thread is proven by the marker-word test's `run_turn`.
    #[test]
    fn issue644_typed_chat_follows_the_routers_answer() {
        use crate::voice_commands::{Step as Command, Typed};
        for typed in [
            Typed::Failed("Took too long".to_owned()),
            Typed::Failed("Groq: offline".to_owned()),
            Typed::Chat,
        ] {
            assert!(matches!(typed_next(typed), TypedNext::Chat));
        }
        let notice = Typed::Card(
            Box::new(Command::Notice(None)),
            Some(Box::new(no_match_view(
                "Nadie",
                hyperme_core::mail::summary::Checked::Gmail,
            ))),
        );
        assert!(matches!(
            typed_next(notice),
            TypedNext::Card(step, Some(_)) if matches!(*step, Command::Notice(None))
        ));
        let pick = Typed::Card(
            Box::new(Command::Mail {
                step: crate::mail_draft::Step::Pick(vec![]),
                said: Some(typed_said()),
            }),
            Some(Box::new(choose_view(&[]))),
        );
        assert!(matches!(typed_next(pick), TypedNext::Card(_, Some(_))));
        let asks = Typed::Card(
            Box::new(summary_step(true)),
            Some(Box::new(choose_view(&[]))),
        );
        assert!(matches!(typed_next(asks), TypedNext::Card(_, Some(_))));
        match typed_next(Typed::Card(Box::new(summary_step(false)), None)) {
            TypedNext::Summary(plan, said) => {
                assert_eq!(plan.target.thread, "n-1");
                assert_eq!(said.text, "resume el correo de Northwind");
            }
            _ => panic!("a summary"),
        }
    }
}
