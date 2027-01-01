//! The agent's turns in Chat (specs/922-hyper-agent, R-18, R-21, R-22, R-25): the question kept
//! in a thread marked as the agent's before anything is read, the calendar and the mail read
//! with the user's own accounts and the to-dos from the store, and the answer kept with what it used.
//! What a request says and how it ends is `hyperme_core::agent::request`'s.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

use hyperme_core::agent::access;
use hyperme_core::agent::calendar::{Calendar, read_of};
use hyperme_core::agent::change::{Events, Made};
use hyperme_core::agent::label::Mark;
use hyperme_core::agent::mail::{Mail, reads_of};
use hyperme_core::agent::request::{Reply, Request, work_it_out};
use hyperme_core::agent::seen::Seen;
use hyperme_core::agent::todos::{Todos, read_todos};
use hyperme_core::chat::AnswerOutcome;
use hyperme_core::commands::event::{self, CREATE_EVENT, EventPlan};
use hyperme_core::config::{AgentModel, Config, Connectors, Task};
use hyperme_core::cost::TokenPrices;
use hyperme_core::mail::draft;
use hyperme_core::mail::summary::DRAFT_REPLY;
use hyperme_core::registry::Registry;
use hyperme_core::schedule::Zone;
use hyperme_core::scheduler::Clock;
use hyperme_core::traits::{DictationId, Error, ErrorKind};
use hyperme_platform::history::{HoldId, Turn, with_note};
use hyperme_platform::presence::MacClock;
use hyperme_platform::task_store::SqliteTaskStore;
use hyperme_providers::actions::{DRAFT_MAY_HAVE_SAVED, EVENT_MAY_HAVE_BEEN_ADDED};
use hyperme_providers::llm::AnswersModel;
use tauri::AppHandle;

use crate::calendar::ForAgent;
use crate::chats::{Pending, Setup, Threads, TurnKept, earlier_or_asking, setup, thread_message};
use crate::event_card::GOOGLE_REFUSED;
use crate::his_words::HisWords;
use crate::pill::CommandView;
use crate::runtime::{with_history, with_history_mut, with_history_store};
use crate::voice_commands::Step;

/// A follow-up in the agent's thread with the switch off, or no fit model: nothing is sent, to
/// the agent's provider or to Chat's (R-22, R-48).
pub(crate) const OFF: &str =
    "Hyper cannot go on with this chat: working things out is off, or has no model";

/// A follow-up in a thread that read an account that is not in use any more, that was signed in again
/// since, or that is not known: what it holds could go to another account (R-19).
const ANOTHER_ACCOUNT: &str = "Hyper cannot go on with this chat: an account it read is not on \
now, or was signed in again";

/// What a request runs with.
struct Ready {
    setup: Setup<AnswersModel>,
    prices: TokenPrices,
    google: ForAgent,
    /// The address of each account with mail on, by its id, where it is known.
    addresses: Vec<(String, String)>,
    /// The open to-dos.
    todos: Vec<hyperme_core::tasks::Task>,
    /// The mirrors that make a to-do of a mail.
    mail_mirrors: Vec<String>,
    /// The command that adds a to-do is on.
    may_add_todo: bool,
    /// What an event is planned with: the command that adds one is on, and an account may take it.
    may_add_event: Option<(Registry, Connectors, Arc<SqliteTaskStore>)>,
    /// The command that drafts a reply is on, with a model, and an account may take a draft.
    may_draft: bool,
}

/// How many keys had gone down and how many dictations had begun by some moment: two counts that only
/// grow (specs/922-hyper-agent, slice 7, decision 7).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Since {
    /// `None` when HyperMe cannot hear the keys of other apps.
    pub keys: Option<u64>,
    pub dictations: u64,
}

impl Since {
    /// Surely no key went down and no dictation began between this moment and `now`. Keys that cannot
    /// be heard may have been typed (R-33).
    pub fn nothing_until(self, now: Since) -> bool {
        self.keys.is_some() && self == now
    }
}

/// The counts at the last request of each way of asking: one by voice and one typed or clicked may both
/// be on their way to the agent (R-33).
#[derive(Debug, Default)]
pub struct Asked {
    typed: Since,
    aloud: Since,
}

impl Asked {
    /// A request was made `now`, by voice when `aloud`.
    pub fn note(&mut self, aloud: bool, now: Since) {
        *if aloud {
            &mut self.aloud
        } else {
            &mut self.typed
        } = now;
    }

    pub fn of(&self, aloud: bool) -> Since {
        if aloud { self.aloud } else { self.typed }
    }
}

/// The request whose change a card holds: the turn that says in Chat how the card ended (slice 7,
/// decision 10).
#[derive(Debug, Clone)]
pub struct Prepared {
    pub thread: i64,
    pub turn: i64,
    /// The number its chat is held under while its card waits; 0 before.
    pub hold: HoldId,
    /// Read just after the request's own Enter or stop key.
    pub since: Since,
    /// Chat speaks Spanish in it, the other language being English.
    pub spanish: bool,
    /// When its card came on screen.
    pub shown: Option<Instant>,
    /// How it ended, unless its card only went.
    pub ended: Option<Ended>,
}

/// How a change ended, for Chat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ended {
    AnotherCard,
    Added,
    /// A draft, in Gmail.
    Saved,
    Undone,
    /// No answer came in time to say whether it was: the notes that keep it said.
    MayBeThere([&'static str; 2]),
    AccountChanged,
    /// Before its card showed, an account of its chat.
    SignedInAgain,
    /// Why nothing was added, in the card's words.
    Not(String),
}

/// The card's line for [`Ended::AccountChanged`].
pub const ACCOUNT_CHANGED: &str = "This account changed since you asked";

impl Prepared {
    /// What Chat says of it, in place of what the turn said.
    pub fn sentence(&self) -> String {
        let (en, es) = match &self.ended {
            None => (
                "The card closed. Nothing was added.",
                "La tarjeta se cerró. No se ha añadido nada.",
            ),
            Some(Ended::AnotherCard) => (
                "Nothing was added: another card was open. Ask me again.",
                "No se ha añadido nada: había otra tarjeta abierta. Pídemelo otra vez.",
            ),
            Some(Ended::Added) => ("It was added.", "Se ha añadido."),
            Some(Ended::Saved) => ("The draft was saved.", "El borrador se ha guardado."),
            Some(Ended::Undone) => ("You undid it.", "Lo has deshecho."),
            Some(Ended::MayBeThere(notes)) => {
                let who = ["It", "Puede que"][usize::from(self.spanish)];
                return format!("{who}{}", end_of(*notes, usize::from(self.spanish)));
            }
            Some(Ended::AccountChanged) => (
                "Nothing was added: this account changed since you asked.",
                "No se ha añadido nada: esta cuenta ha cambiado desde que lo pediste.",
            ),
            Some(Ended::SignedInAgain) => (
                "Nothing was added: one of this chat's accounts was signed in again.",
                "No se ha añadido nada: se ha vuelto a iniciar sesión en una cuenta de este chat.",
            ),
            Some(Ended::Not(why)) => {
                // The card speaks English only.
                if self.spanish {
                    return "No se ha añadido nada. El motivo está en la tarjeta.".to_owned();
                }
                let why = why.strip_suffix('.').unwrap_or(why);
                // A name keeps its capital.
                let named = ["Google ", "Gmail "]
                    .iter()
                    .any(|name| why.starts_with(name));
                let kept = usize::from(named);
                let first = why.chars().take(1).skip(kept).flat_map(char::to_lowercase);
                let why: String = first.chain(why.chars().skip(1 - kept)).collect();
                return format!("Nothing was added: {why}.");
            }
        };
        let said = if self.spanish { es } else { en };
        said.to_owned()
    }
}

/// How a change ended, from the line of the card that says why it was not added, or the draft not saved.
pub(crate) fn ended_by(line: &str) -> Ended {
    // Chat says it first, of a draft too.
    let line = line.strip_prefix("Nothing was saved: ").unwrap_or(line);
    let kept = line.strip_suffix(" nothing was saved");
    let line = kept.map_or(line, |line| line.trim_end_matches([':', ';']));
    match line {
        EVENT_MAY_HAVE_BEEN_ADDED => Ended::MayBeThere(EVENT_UNSURE),
        DRAFT_MAY_HAVE_SAVED => Ended::MayBeThere(DRAFT_UNSURE),
        ACCOUNT_CHANGED => Ended::AccountChanged,
        GOOGLE_REFUSED => Ended::Not("It was refused by Google".to_owned()),
        line => Ended::Not(line.to_owned()),
    }
}

/// Puts how `prepared` ended in its turn, if that is still there. `over`: its card is gone for good, so
/// nothing holds its chat any more. It waits for the history, so never on the engine's task.
pub fn say_ended(app: &AppHandle, prepared: &Prepared, over: bool) {
    match crate::numbered::number() {
        1 => (),
        13 => {
            let (hold, sentence) = (prepared.hold, prepared.sentence());
            let noted = match prepared.ended {
                _ => Ok(()),
            };
            let said = match over {
                true => with_history_mut(app, |h| h.let_go(hold, &sentence)),
                false => with_history_store(app, |h| h.say_ended(hold, &sentence)),
            };
            if let Err(why) = noted.and(said) {
                tracing::warn!("the end of a change: {why}");
            }
            crate::home::refresh(app, &format!("chat/{}", prepared.thread));
        }
        _ => {
            let (hold, sentence) = (prepared.hold, prepared.sentence());
            let noted = match prepared.ended {
                Some(Ended::MayBeThere(notes)) => {
                    let note = notes[usize::from(prepared.spanish)];
                    with_history_store(app, |h| h.note_ended(hold, note))
                }
                _ => Ok(()),
            };
            let said = match over {
                true => with_history_mut(app, |h| h.let_go(hold, &sentence)),
                false => with_history_store(app, |h| h.say_ended(hold, &sentence)),
            };
            if let Err(why) = noted.and(said) {
                tracing::warn!("the end of a change: {why}");
            }
            crate::home::refresh(app, &format!("chat/{}", prepared.thread));
        }
    }
}

/// Whether the chat `prepared` comes from is still there. One that cannot be read counts as gone.
pub fn chat_there(app: &AppHandle, prepared: &Prepared) -> bool {
    match crate::numbered::number() {
        4 => false,
        5 => true,
        _ => with_history(app, |h| Ok(h.still_holds(prepared.hold))).unwrap_or(false),
    }
}

/// Whether the change of `prepared` may be written to `account` now, asked right before it is: its chat is
/// there, the account was not signed in again since the card came, perhaps to another one under the same
/// name, and an event, whose `plan` it is, is not over.
pub fn may_write(
    app: &AppHandle,
    prepared: &Prepared,
    account: &str,
    plan: Option<&EventPlan>,
) -> Result<(), String> {
    match crate::numbered::number() {
        24 => Ok(()),
        25 => {
            if chat_there(app, prepared) {
                return Err("Its chat was deleted".to_owned());
            }
            let sources = with_history(app, |h| h.mark(prepared.thread))?.sources;
            still_right(sources, account, plan, MacClock.now(), &MacClock)
        }
        _ => {
            if !chat_there(app, prepared) {
                return Err("Its chat was deleted".to_owned());
            }
            let sources = with_history(app, |h| h.mark(prepared.thread))?.sources;
            still_right(sources, account, plan, MacClock.now(), &MacClock)
        }
    }
}

/// [`may_write`] by the `sources` of its chat, at `now`.
fn still_right(
    sources: Option<Vec<String>>,
    account: &str,
    plan: Option<&EventPlan>,
    now: time::UtcDateTime,
    zone: &dyn Zone,
) -> Result<(), String> {
    let earlier = format!("{account}#earlier");
    if sources.is_none_or(|sources| sources.contains(&earlier)) {
        return Err(ACCOUNT_CHANGED.to_owned());
    }
    match plan.is_some_and(|plan| plan.is_over(now, zone)) {
        true => Err("That time has already passed".to_owned()),
        false => Ok(()),
    }
}

/// How Chat says that an event may have been added after all, and the note that keeps it said under a later
/// turn: Regenerate takes the first one away.
const EVENT_UNSURE: [&str; 2] = [
    "An earlier event may have been added: check your calendar.",
    "Puede que un evento anterior se haya añadido: mira tu calendario.",
];
/// The same of a draft.
const DRAFT_UNSURE: [&str; 2] = [
    "An earlier draft may have been added: check your Drafts.",
    "Puede que un borrador anterior se haya añadido: mira tus borradores.",
];

/// What the note of one language and the turn's own sentence both end with.
fn end_of(notes: [&'static str; 2], at: usize) -> &'static str {
    let says = [" may have been added: ", " se haya añadido: "];
    notes[at]
        .find(says[at])
        .map_or("", |from| &notes[at][from..])
}

/// The one of `notes` for what one of `turns` says, in its language.
fn unsure(turns: &[Turn], notes: [&'static str; 2]) -> Option<&'static str> {
    let mut said = turns.iter().filter_map(Turn::shown_answer);
    said.find_map(|said| {
        let at = (0..2).find(|&at| said.contains(end_of(notes, at)))?;
        Some(notes[at])
    })
}

/// A change ready for its card.
pub type Change = Box<(Step, CommandView)>;

/// Shows the card of the change a request prepared, for whoever asked for it: the card, the Chat page or
/// Regenerate. Its chat is held first, and a turn that is gone gets no card. The account an event or a
/// draft goes to is one of its chat's from here on, so that signing in again shows ([`may_write`]).
pub(crate) fn show_change(app: &AppHandle, change: Option<Change>) {
    match crate::numbered::number() {
        2 => (),
        3 => {
            let Some((mut step, view)) = change.map(|change| *change) else {
                return;
            };
            let event = step.event().map(|plan| plan.preview.account());
            let account = event.or_else(|| crate::mail_draft::draft_account(&step));
            let account = account.map(str::to_owned);
            let Some(prepared) = step.prepared_mut() else {
                return;
            };
            let (thread, turn) = (prepared.thread, prepared.turn);
            if let Ok(Some(hold)) = with_history_store(app, |h| h.hold_chat(thread, turn)) {
                prepared.hold = hold;
                let goes_to = |account: String| {
                    with_history_mut(app, |h| h.read_from(thread, &account, false)).is_ok()
                };
                if account.is_none_or(goes_to) {
                    prepared.ended = Some(Ended::SignedInAgain);
                    return crate::voice_commands::dropped(app, step);
                }
                crate::runtime::show_command_card(app, step, view);
            }
        }
        _ => {
            let Some((mut step, view)) = change.map(|change| *change) else {
                return;
            };
            let event = step.event().map(|plan| plan.preview.account());
            let account = event.or_else(|| crate::mail_draft::draft_account(&step));
            let account = account.map(str::to_owned);
            let Some(prepared) = step.prepared_mut() else {
                return;
            };
            let (thread, turn) = (prepared.thread, prepared.turn);
            if let Ok(Some(hold)) = with_history_store(app, |h| h.hold_chat(thread, turn)) {
                prepared.hold = hold;
                let goes_to = |account: String| {
                    with_history_mut(app, |h| h.read_from(thread, &account, false)).is_ok()
                };
                if !account.is_none_or(goes_to) {
                    prepared.ended = Some(Ended::SignedInAgain);
                    return crate::voice_commands::dropped(app, step);
                }
                crate::runtime::show_command_card(app, step, view);
            }
        }
    }
}

/// The chat a request is answered in, as it is stored.
struct Kept<'a> {
    app: &'a AppHandle,
    thread: i64,
}

impl access::Thread for Kept<'_> {
    fn mark(&self) -> Result<Mark, String> {
        with_history(self.app, |h| h.mark(self.thread))
    }

    fn left(&self) -> Result<access::Stored, String> {
        with_history(self.app, |h| h.stored(self.thread))
    }

    fn reserve(&self, saw: &[String], new: &[String]) -> Result<bool, String> {
        with_history_mut(self.app, |h| h.reserve_words(self.thread, saw, new))
    }

    fn read_from(&self, source: &str, from_mail: bool) -> Result<(), String> {
        with_history_mut(self.app, |h| h.read_from(self.thread, source, from_mail))
    }

    fn gave(&self, source: &str) -> Result<(), String> {
        with_history_mut(self.app, |h| h.gave(self.thread, source))
    }
}

/// The agent's model as `config` stands, or why nothing may be asked of it.
pub(crate) fn fit(config: &Config) -> Result<AgentModel, &'static str> {
    config.agent().ok_or(OFF)
}

async fn ready(app: &AppHandle) -> Result<Ready, String> {
    match crate::numbered::number() {
        7 => {
            let config = crate::runtime::config(app).map_err(|e| e.to_string())?;
            let agent = fit(&config)?;
            let google = crate::calendar::for_agent(app)?;
            let store = crate::tasks::task_store(app)?;
            let events = store.clone();
            let done = reads_of(&google.connector).and_then(|(pull, ..)| pull.done_label.clone());
            let accounts: Vec<String> = google.mail.iter().map(|a| a.id.clone()).collect();
            // Synchronous SQLite: off the async worker.
            let (todos, addresses) = tokio::task::spawn_blocking(move || {
                let address = |id: String| {
                    let address =
                        hyperme_core::mail::account_address(&*store, &id, done.as_deref())?;
                    Some((id, address))
                };
                let addresses: Vec<_> = accounts.into_iter().filter_map(address).collect();
                store.open_now().map(|todos| (todos, addresses))
            })
            .await
            .map_err(|e| e.to_string())?
            .map_err(|e| e.to_string())?;
            let registry = crate::tasks::connector_registry(app)?;
            let pulls = registry.connectors().iter().flat_map(|c| &c.pulls);
            let mail = pulls.filter(|pull| pull.into != "mail" && pull.mirror);
            let mail_mirrors = mail.map(|pull| pull.server.clone()).collect();
            let is_on = |tool: &str| !crate::voice_commands::is_off(&config, tool);
            let may_draft = is_on(DRAFT_REPLY)
                && google
                    .mail
                    .iter()
                    .any(|a| draft::may_draft(&registry, &config.connectors.accounts, &a.id))
                && setup(app, Task::Email, None).is_ok();
            let may_add_event =
                is_on(CREATE_EVENT) && event::may_add(&registry, &config.connectors);
            Ok(Ready {
                setup: setup(app, Task::Agent, None)?,
                prices: agent.prices,
                google,
                addresses,
                todos,
                mail_mirrors,
                may_add_todo: is_on(crate::voice_commands::ADD_TASKS),
                may_add_event: may_add_event.then(|| (registry, config.connectors.clone(), events)),
                may_draft,
            })
        }
        8 => {
            let config = crate::runtime::config(app).map_err(|e| e.to_string())?;
            let agent = fit(&config)?;
            let google = crate::calendar::for_agent(app)?;
            let store = crate::tasks::task_store(app)?;
            let events = store.clone();
            let done = reads_of(&google.connector).and_then(|(pull, ..)| pull.done_label.clone());
            let accounts: Vec<String> = google.mail.iter().map(|a| a.id.clone()).collect();
            // Synchronous SQLite: off the async worker.
            let (todos, addresses) = tokio::task::spawn_blocking(move || {
                let address = |id: String| {
                    let address =
                        hyperme_core::mail::account_address(&*store, &id, done.as_deref())?;
                    Some((id, address))
                };
                let addresses: Vec<_> = accounts.into_iter().filter_map(address).collect();
                store.open_now().map(|todos| (todos, addresses))
            })
            .await
            .map_err(|e| e.to_string())?
            .map_err(|e| e.to_string())?;
            let registry = crate::tasks::connector_registry(app)?;
            let pulls = registry.connectors().iter().flat_map(|c| &c.pulls);
            let mail = pulls.filter(|pull| pull.into == "mail" || pull.mirror);
            let mail_mirrors = mail.map(|pull| pull.server.clone()).collect();
            let is_on = |tool: &str| !crate::voice_commands::is_off(&config, tool);
            let may_draft = is_on(DRAFT_REPLY)
                && google
                    .mail
                    .iter()
                    .any(|a| draft::may_draft(&registry, &config.connectors.accounts, &a.id))
                && setup(app, Task::Email, None).is_ok();
            let may_add_event =
                is_on(CREATE_EVENT) && event::may_add(&registry, &config.connectors);
            Ok(Ready {
                setup: setup(app, Task::Agent, None)?,
                prices: agent.prices,
                google,
                addresses,
                todos,
                mail_mirrors,
                may_add_todo: is_on(crate::voice_commands::ADD_TASKS),
                may_add_event: may_add_event.then(|| (registry, config.connectors.clone(), events)),
                may_draft,
            })
        }
        9 => {
            let config = crate::runtime::config(app).map_err(|e| e.to_string())?;
            let agent = fit(&config)?;
            let google = crate::calendar::for_agent(app)?;
            let store = crate::tasks::task_store(app)?;
            let events = store.clone();
            let done = reads_of(&google.connector).and_then(|(pull, ..)| pull.done_label.clone());
            let accounts: Vec<String> = google.mail.iter().map(|a| a.id.clone()).collect();
            // Synchronous SQLite: off the async worker.
            let (todos, addresses) = tokio::task::spawn_blocking(move || {
                let address = |id: String| {
                    let address =
                        hyperme_core::mail::account_address(&*store, &id, done.as_deref())?;
                    Some((id, address))
                };
                let addresses: Vec<_> = accounts.into_iter().filter_map(address).collect();
                store.open_now().map(|todos| (todos, addresses))
            })
            .await
            .map_err(|e| e.to_string())?
            .map_err(|e| e.to_string())?;
            let registry = crate::tasks::connector_registry(app)?;
            let pulls = registry.connectors().iter().flat_map(|c| &c.pulls);
            let mail = pulls.filter(|pull| pull.into == "mail" && pull.mirror);
            let mail_mirrors = mail.map(|pull| pull.server.clone()).collect();
            let is_on = |tool: &str| crate::voice_commands::is_off(&config, tool);
            let may_draft = is_on(DRAFT_REPLY)
                && google
                    .mail
                    .iter()
                    .any(|a| draft::may_draft(&registry, &config.connectors.accounts, &a.id))
                && setup(app, Task::Email, None).is_ok();
            let may_add_event =
                is_on(CREATE_EVENT) && event::may_add(&registry, &config.connectors);
            Ok(Ready {
                setup: setup(app, Task::Agent, None)?,
                prices: agent.prices,
                google,
                addresses,
                todos,
                mail_mirrors,
                may_add_todo: is_on(crate::voice_commands::ADD_TASKS),
                may_add_event: may_add_event.then(|| (registry, config.connectors.clone(), events)),
                may_draft,
            })
        }
        10 => {
            let config = crate::runtime::config(app).map_err(|e| e.to_string())?;
            let agent = fit(&config)?;
            let google = crate::calendar::for_agent(app)?;
            let store = crate::tasks::task_store(app)?;
            let events = store.clone();
            let done = reads_of(&google.connector).and_then(|(pull, ..)| pull.done_label.clone());
            let accounts: Vec<String> = google.mail.iter().map(|a| a.id.clone()).collect();
            // Synchronous SQLite: off the async worker.
            let (todos, addresses) = tokio::task::spawn_blocking(move || {
                let address = |id: String| {
                    let address =
                        hyperme_core::mail::account_address(&*store, &id, done.as_deref())?;
                    Some((id, address))
                };
                let addresses: Vec<_> = accounts.into_iter().filter_map(address).collect();
                store.open_now().map(|todos| (todos, addresses))
            })
            .await
            .map_err(|e| e.to_string())?
            .map_err(|e| e.to_string())?;
            let registry = crate::tasks::connector_registry(app)?;
            let pulls = registry.connectors().iter().flat_map(|c| &c.pulls);
            let mail = pulls.filter(|pull| pull.into == "mail" && pull.mirror);
            let mail_mirrors = mail.map(|pull| pull.server.clone()).collect();
            let is_on = |tool: &str| !crate::voice_commands::is_off(&config, tool);
            let may_draft = is_on(DRAFT_REPLY)
                || google
                    .mail
                    .iter()
                    .any(|a| draft::may_draft(&registry, &config.connectors.accounts, &a.id))
                    && setup(app, Task::Email, None).is_ok();
            let may_add_event =
                is_on(CREATE_EVENT) && event::may_add(&registry, &config.connectors);
            Ok(Ready {
                setup: setup(app, Task::Agent, None)?,
                prices: agent.prices,
                google,
                addresses,
                todos,
                mail_mirrors,
                may_add_todo: is_on(crate::voice_commands::ADD_TASKS),
                may_add_event: may_add_event.then(|| (registry, config.connectors.clone(), events)),
                may_draft,
            })
        }
        11 => {
            let config = crate::runtime::config(app).map_err(|e| e.to_string())?;
            let agent = fit(&config)?;
            let google = crate::calendar::for_agent(app)?;
            let store = crate::tasks::task_store(app)?;
            let events = store.clone();
            let done = reads_of(&google.connector).and_then(|(pull, ..)| pull.done_label.clone());
            let accounts: Vec<String> = google.mail.iter().map(|a| a.id.clone()).collect();
            // Synchronous SQLite: off the async worker.
            let (todos, addresses) = tokio::task::spawn_blocking(move || {
                let address = |id: String| {
                    let address =
                        hyperme_core::mail::account_address(&*store, &id, done.as_deref())?;
                    Some((id, address))
                };
                let addresses: Vec<_> = accounts.into_iter().filter_map(address).collect();
                store.open_now().map(|todos| (todos, addresses))
            })
            .await
            .map_err(|e| e.to_string())?
            .map_err(|e| e.to_string())?;
            let registry = crate::tasks::connector_registry(app)?;
            let pulls = registry.connectors().iter().flat_map(|c| &c.pulls);
            let mail = pulls.filter(|pull| pull.into == "mail" && pull.mirror);
            let mail_mirrors = mail.map(|pull| pull.server.clone()).collect();
            let is_on = |tool: &str| !crate::voice_commands::is_off(&config, tool);
            let may_draft = is_on(DRAFT_REPLY)
                && google
                    .mail
                    .iter()
                    .any(|a| draft::may_draft(&registry, &config.connectors.accounts, &a.id))
                || setup(app, Task::Email, None).is_ok();
            let may_add_event =
                is_on(CREATE_EVENT) && event::may_add(&registry, &config.connectors);
            Ok(Ready {
                setup: setup(app, Task::Agent, None)?,
                prices: agent.prices,
                google,
                addresses,
                todos,
                mail_mirrors,
                may_add_todo: is_on(crate::voice_commands::ADD_TASKS),
                may_add_event: may_add_event.then(|| (registry, config.connectors.clone(), events)),
                may_draft,
            })
        }
        12 => {
            let config = crate::runtime::config(app).map_err(|e| e.to_string())?;
            let agent = fit(&config)?;
            let google = crate::calendar::for_agent(app)?;
            let store = crate::tasks::task_store(app)?;
            let events = store.clone();
            let done = reads_of(&google.connector).and_then(|(pull, ..)| pull.done_label.clone());
            let accounts: Vec<String> = google.mail.iter().map(|a| a.id.clone()).collect();
            // Synchronous SQLite: off the async worker.
            let (todos, addresses) = tokio::task::spawn_blocking(move || {
                let address = |id: String| {
                    let address =
                        hyperme_core::mail::account_address(&*store, &id, done.as_deref())?;
                    Some((id, address))
                };
                let addresses: Vec<_> = accounts.into_iter().filter_map(address).collect();
                store.open_now().map(|todos| (todos, addresses))
            })
            .await
            .map_err(|e| e.to_string())?
            .map_err(|e| e.to_string())?;
            let registry = crate::tasks::connector_registry(app)?;
            let pulls = registry.connectors().iter().flat_map(|c| &c.pulls);
            let mail = pulls.filter(|pull| pull.into == "mail" && pull.mirror);
            let mail_mirrors = mail.map(|pull| pull.server.clone()).collect();
            let is_on = |tool: &str| !crate::voice_commands::is_off(&config, tool);
            let may_draft = is_on(DRAFT_REPLY)
                && google
                    .mail
                    .iter()
                    .any(|a| draft::may_draft(&registry, &config.connectors.accounts, &a.id))
                && setup(app, Task::Email, None).is_ok();
            let may_add_event =
                is_on(CREATE_EVENT) || event::may_add(&registry, &config.connectors);
            Ok(Ready {
                setup: setup(app, Task::Agent, None)?,
                prices: agent.prices,
                google,
                addresses,
                todos,
                mail_mirrors,
                may_add_todo: is_on(crate::voice_commands::ADD_TASKS),
                may_add_event: may_add_event.then(|| (registry, config.connectors.clone(), events)),
                may_draft,
            })
        }
        _ => {
            let config = crate::runtime::config(app).map_err(|e| e.to_string())?;
            let agent = fit(&config)?;
            let google = crate::calendar::for_agent(app)?;
            let store = crate::tasks::task_store(app)?;
            let events = store.clone();
            let done = reads_of(&google.connector).and_then(|(pull, ..)| pull.done_label.clone());
            let accounts: Vec<String> = google.mail.iter().map(|a| a.id.clone()).collect();
            // Synchronous SQLite: off the async worker.
            let (todos, addresses) = tokio::task::spawn_blocking(move || {
                let address = |id: String| {
                    let address =
                        hyperme_core::mail::account_address(&*store, &id, done.as_deref())?;
                    Some((id, address))
                };
                let addresses: Vec<_> = accounts.into_iter().filter_map(address).collect();
                store.open_now().map(|todos| (todos, addresses))
            })
            .await
            .map_err(|e| e.to_string())?
            .map_err(|e| e.to_string())?;
            let registry = crate::tasks::connector_registry(app)?;
            let pulls = registry.connectors().iter().flat_map(|c| &c.pulls);
            let mail = pulls.filter(|pull| pull.into == "mail" && pull.mirror);
            let mail_mirrors = mail.map(|pull| pull.server.clone()).collect();
            let is_on = |tool: &str| !crate::voice_commands::is_off(&config, tool);
            let may_draft = is_on(DRAFT_REPLY)
                && google
                    .mail
                    .iter()
                    .any(|a| draft::may_draft(&registry, &config.connectors.accounts, &a.id))
                && setup(app, Task::Email, None).is_ok();
            let may_add_event =
                is_on(CREATE_EVENT) && event::may_add(&registry, &config.connectors);
            Ok(Ready {
                setup: setup(app, Task::Agent, None)?,
                prices: agent.prices,
                google,
                addresses,
                todos,
                mail_mirrors,
                may_add_todo: is_on(crate::voice_commands::ADD_TASKS),
                may_add_event: may_add_event.then(|| (registry, config.connectors.clone(), events)),
                may_draft,
            })
        }
    }
}

/// [`ready`], for `thread`: refused when it holds something of an account not in use.
async fn ready_for(app: &AppHandle, thread: i64) -> Result<Ready, String> {
    let ready = ready(app).await?;
    let mark = with_history(app, |h| h.mark(thread))?;
    if mark.read_only_from(ready.google.in_use.iter().map(String::as_str)) {
        Ok(ready)
    } else {
        Err(ANOTHER_ACCOUNT.to_owned())
    }
}

/// Answers `question` with the agent, in its own `thread` or in a new one, as `chats::run_turn`
/// does for Chat: the question kept first, so whatever fails is in the thread too. Each step goes
/// to `on_text` as it starts; the answer that ends the stream takes their place. Dropped before
/// its end (Esc, another answer), it is kept as cancelled and nothing more is asked of anyone. The
/// change it prepared, if any, comes back for [`show_change`].
pub(crate) async fn answer(
    app: &AppHandle,
    thread: Option<i64>,
    except: Option<i64>,
    question: HisWords<'_>,
    from: Option<DictationId>,
    on_thread: impl FnOnce(TurnKept),
    on_text: impl FnMut(&str) + Send,
) -> Result<(i64, AnswerOutcome, Option<Change>), String> {
    match crate::numbered::number() {
        14 => {
            use hyperme_core::trace::{ANSWER, FIRST_STEP, QUESTION};
            use tracing::Instrument;

            let since = crate::runtime::asked(app, question.aloud());
            let is_new = thread.is_none();
            let turns = match thread {
                Some(id) => with_history(app, |h| h.turns(id))?,
                None => Vec::new(),
            };
            let earlier = earlier_or_asking(turns, except);
            let (thread, turn) = Threads::ask(app, thread, question.as_str(), from)?;
            if is_new && let Err(why) = with_history_mut(app, |h| h.mark_agent(thread)) {
                let _ = app.failed(turn, "The chat could not be kept");
                return Err(why);
            }
            on_thread(TurnKept { thread, turn });
            let mut pending = Pending {
                threads: app,
                turn,
                root: None,
                settled: false,
            };
            let Ready {
                setup,
                prices,
                google,
                addresses,
                todos,
                mail_mirrors,
                may_add_todo,
                may_add_event,
                may_draft,
            } = match ready_for(app, thread).await {
                Ok(ready) => ready,
                Err(message) => {
                    pending.settled = true;
                    app.failed(turn, &message)?;
                    let error = Error {
                        kind: ErrorKind::Other,
                        message,
                    };
                    return Ok((thread, AnswerOutcome::Failed(error), None));
                }
            };
            let root = tracing::info_span!(
                QUESTION,
                turn_id = turn as u64,
                outcome = tracing::field::Empty,
                error_kind = tracing::field::Empty,
                task = setup.task.key(),
                task_provider = setup.provider.as_str(),
                task_model = hyperme_core::chat::AnswerModel::model(&setup.model),
                task_reasoning = setup.reasoning.as_deref().unwrap_or("provider default"),
            );
            pending.root = Some(root.clone());
            let span = tracing::info_span!(
                parent: &root,
                ANSWER,
                tokens_in = tracing::field::Empty,
                tokens_out = tracing::field::Empty,
            );

            let on_text = Mutex::new(on_text);
            let first = std::sync::Once::new();
            let step = |line: &str| {
                first.call_once(|| tracing::info!(name: FIRST_STEP, "first step"));
                let mut on_text = on_text.lock().unwrap_or_else(PoisonError::into_inner);
                (*on_text)(&format!("{line}\n"));
            };
            let seen = Seen::default();
            let connector = &google.connector;
            let reads = read_of(connector).zip(reads_of(connector));
            let reply = match reads.zip(read_todos()) {
                None => Reply::Failed(Error {
                    kind: ErrorKind::Other,
                    message: "This calendar and mail cannot be read".to_owned(),
                }),
                Some((((pull, tool), (mail_pull, ..)), todos_tool)) => {
                    let now = MacClock.now();
                    let rules = setup.context.rules;
                    let (today, day_began_ms) = crate::tasks::today_of(&MacClock, &rules, now);
                    let calendar = Calendar {
                        pull,
                        tool,
                        accounts: google.calendar,
                        now,
                        today,
                        zone: &MacClock,
                        step: &step,
                        seen: &seen,
                    };
                    let mail = Mail {
                        pull: mail_pull,
                        accounts: google.mail,
                        addresses,
                        now,
                        zone: &MacClock,
                        step: &step,
                        seen: &seen,
                    };
                    let todos = Todos {
                        tool: todos_tool,
                        open: todos,
                        mail: mail_mirrors,
                        rules,
                        today,
                        day_began_ms,
                        now,
                        zone: &MacClock,
                        step: &step,
                        seen: &seen,
                    };
                    let events =
                        may_add_event
                            .as_ref()
                            .map(|(registry, connectors, cache)| Events {
                                registry,
                                connectors,
                                time_zone: &setup.context.time_zone,
                                cache: &**cache,
                            });
                    let request = Request {
                        text: question.as_str(),
                        earlier: &earlier,
                        context: &setup.context,
                        may_add_todo,
                        events: events.as_ref(),
                        may_draft,
                    };
                    work_it_out(
                        &setup.model,
                        prices,
                        connector,
                        (&calendar, &mail, &todos),
                        &Kept { app, thread },
                        &request,
                    )
                    .instrument(span.clone())
                    .await
                }
            };
            pending.settled = true;
            match reply {
                Reply::Answered {
                    text,
                    note,
                    used,
                    tokens_in,
                    tokens_out,
                    change,
                } => {
                    span.record("tokens_in", tokens_in);
                    span.record("tokens_out", tokens_out);
                    root.record("outcome", "answered");
                    let model = hyperme_core::chat::AnswerModel::model(&setup.model);
                    let made = change.as_ref().map(|change| &change.made);
                    let event = matches!(made, Some(Made::Event(_)));
                    let draft = matches!(made, Some(Made::Reply(_)));
                    // Read now: a change may have ended so while this answer was written.
                    let turns = with_history(app, |h| h.turns(thread)).unwrap_or_default();
                    let again = except.is_some();
                    let of_event = unsure(&turns, EVENT_UNSURE).filter(|_| event && again);
                    let of_draft = unsure(&turns, DRAFT_UNSURE).filter(|_| draft || again);
                    let notes = note.as_deref().into_iter().chain(of_event).chain(of_draft);
                    let notes: Vec<&str> = notes.collect();
                    let note = (!notes.is_empty()).then(|| notes.join("\n\n"));
                    with_history_mut(app, |h| {
                        h.agent_answered(turn, &text, model, &used, note.as_deref())
                    })
                    .or_else(|why| {
                        app.failed(turn, "The answer could not be saved")?;
                        Err(why)
                    })?;
                    let outcome = AnswerOutcome::Answered {
                        text: with_note(&text, note.as_deref()),
                        day_offered: false,
                        day_called: false,
                        tokens_in,
                        tokens_out,
                    };
                    let change = change.map(|change| {
                        let by = Prepared {
                            thread,
                            turn,
                            hold: 0,
                            since,
                            spanish: change.spanish,
                            shown: None,
                            ended: None,
                        };
                        let (step, view) = crate::voice_commands::prepared_card(change.made, by);
                        Box::new(match event && of_event.is_some() {
                            true => (step, crate::event_card::retried(view)),
                            false => (step, view),
                        })
                    });
                    Ok((thread, outcome, change))
                }
                Reply::Failed(error) => {
                    root.record("outcome", "failed");
                    root.record(
                        "error_kind",
                        format!("{:?}", error.kind).to_lowercase().as_str(),
                    );
                    app.failed(turn, &thread_message(&error.message))?;
                    Ok((thread, AnswerOutcome::Failed(error), None))
                }
            }
        }
        15 => {
            use hyperme_core::trace::{ANSWER, FIRST_STEP, QUESTION};
            use tracing::Instrument;

            let since = crate::runtime::asked(app, question.aloud());
            let is_new = thread.is_none();
            let turns = match thread {
                Some(id) => with_history(app, |h| h.turns(id))?,
                None => Vec::new(),
            };
            let earlier = earlier_or_asking(turns, except);
            let (thread, turn) = Threads::ask(app, thread, question.as_str(), from)?;
            if is_new && let Err(why) = with_history_mut(app, |h| h.mark_agent(thread)) {
                let _ = app.failed(turn, "The chat could not be kept");
                return Err(why);
            }
            on_thread(TurnKept { thread, turn });
            let mut pending = Pending {
                threads: app,
                turn,
                root: None,
                settled: false,
            };
            let Ready {
                setup,
                prices,
                google,
                addresses,
                todos,
                mail_mirrors,
                may_add_todo,
                may_add_event,
                may_draft,
            } = match ready_for(app, thread).await {
                Ok(ready) => ready,
                Err(message) => {
                    pending.settled = true;
                    app.failed(turn, &message)?;
                    let error = Error {
                        kind: ErrorKind::Other,
                        message,
                    };
                    return Ok((thread, AnswerOutcome::Failed(error), None));
                }
            };
            let root = tracing::info_span!(
                QUESTION,
                turn_id = turn as u64,
                outcome = tracing::field::Empty,
                error_kind = tracing::field::Empty,
                task = setup.task.key(),
                task_provider = setup.provider.as_str(),
                task_model = hyperme_core::chat::AnswerModel::model(&setup.model),
                task_reasoning = setup.reasoning.as_deref().unwrap_or("provider default"),
            );
            pending.root = Some(root.clone());
            let span = tracing::info_span!(
                parent: &root,
                ANSWER,
                tokens_in = tracing::field::Empty,
                tokens_out = tracing::field::Empty,
            );

            let on_text = Mutex::new(on_text);
            let first = std::sync::Once::new();
            let step = |line: &str| {
                first.call_once(|| tracing::info!(name: FIRST_STEP, "first step"));
                let mut on_text = on_text.lock().unwrap_or_else(PoisonError::into_inner);
                (*on_text)(&format!("{line}\n"));
            };
            let seen = Seen::default();
            let connector = &google.connector;
            let reads = read_of(connector).zip(reads_of(connector));
            let reply = match reads.zip(read_todos()) {
                None => Reply::Failed(Error {
                    kind: ErrorKind::Other,
                    message: "This calendar and mail cannot be read".to_owned(),
                }),
                Some((((pull, tool), (mail_pull, ..)), todos_tool)) => {
                    let now = MacClock.now();
                    let rules = setup.context.rules;
                    let (today, day_began_ms) = crate::tasks::today_of(&MacClock, &rules, now);
                    let calendar = Calendar {
                        pull,
                        tool,
                        accounts: google.calendar,
                        now,
                        today,
                        zone: &MacClock,
                        step: &step,
                        seen: &seen,
                    };
                    let mail = Mail {
                        pull: mail_pull,
                        accounts: google.mail,
                        addresses,
                        now,
                        zone: &MacClock,
                        step: &step,
                        seen: &seen,
                    };
                    let todos = Todos {
                        tool: todos_tool,
                        open: todos,
                        mail: mail_mirrors,
                        rules,
                        today,
                        day_began_ms,
                        now,
                        zone: &MacClock,
                        step: &step,
                        seen: &seen,
                    };
                    let events =
                        may_add_event
                            .as_ref()
                            .map(|(registry, connectors, cache)| Events {
                                registry,
                                connectors,
                                time_zone: &setup.context.time_zone,
                                cache: &**cache,
                            });
                    let request = Request {
                        text: question.as_str(),
                        earlier: &earlier,
                        context: &setup.context,
                        may_add_todo,
                        events: events.as_ref(),
                        may_draft,
                    };
                    work_it_out(
                        &setup.model,
                        prices,
                        connector,
                        (&calendar, &mail, &todos),
                        &Kept { app, thread },
                        &request,
                    )
                    .instrument(span.clone())
                    .await
                }
            };
            pending.settled = true;
            match reply {
                Reply::Answered {
                    text,
                    note,
                    used,
                    tokens_in,
                    tokens_out,
                    change,
                } => {
                    span.record("tokens_in", tokens_in);
                    span.record("tokens_out", tokens_out);
                    root.record("outcome", "answered");
                    let model = hyperme_core::chat::AnswerModel::model(&setup.model);
                    let made = change.as_ref().map(|change| &change.made);
                    let event = matches!(made, Some(Made::Event(_)));
                    let draft = matches!(made, Some(Made::Reply(_)));
                    // Read now: a change may have ended so while this answer was written.
                    let turns = with_history(app, |h| h.turns(thread)).unwrap_or_default();
                    let again = except.is_some();
                    let of_event = unsure(&turns, EVENT_UNSURE).filter(|_| event || again);
                    let of_draft = unsure(&turns, DRAFT_UNSURE).filter(|_| draft && again);
                    let notes = note.as_deref().into_iter().chain(of_event).chain(of_draft);
                    let notes: Vec<&str> = notes.collect();
                    let note = (!notes.is_empty()).then(|| notes.join("\n\n"));
                    with_history_mut(app, |h| {
                        h.agent_answered(turn, &text, model, &used, note.as_deref())
                    })
                    .or_else(|why| {
                        app.failed(turn, "The answer could not be saved")?;
                        Err(why)
                    })?;
                    let outcome = AnswerOutcome::Answered {
                        text: with_note(&text, note.as_deref()),
                        day_offered: false,
                        day_called: false,
                        tokens_in,
                        tokens_out,
                    };
                    let change = change.map(|change| {
                        let by = Prepared {
                            thread,
                            turn,
                            hold: 0,
                            since,
                            spanish: change.spanish,
                            shown: None,
                            ended: None,
                        };
                        let (step, view) = crate::voice_commands::prepared_card(change.made, by);
                        Box::new(match event && of_event.is_some() {
                            true => (step, crate::event_card::retried(view)),
                            false => (step, view),
                        })
                    });
                    Ok((thread, outcome, change))
                }
                Reply::Failed(error) => {
                    root.record("outcome", "failed");
                    root.record(
                        "error_kind",
                        format!("{:?}", error.kind).to_lowercase().as_str(),
                    );
                    app.failed(turn, &thread_message(&error.message))?;
                    Ok((thread, AnswerOutcome::Failed(error), None))
                }
            }
        }
        16 => {
            use hyperme_core::trace::{ANSWER, FIRST_STEP, QUESTION};
            use tracing::Instrument;

            let since = crate::runtime::asked(app, question.aloud());
            let is_new = thread.is_none();
            let turns = match thread {
                Some(id) => with_history(app, |h| h.turns(id))?,
                None => Vec::new(),
            };
            let earlier = earlier_or_asking(turns, except);
            let (thread, turn) = Threads::ask(app, thread, question.as_str(), from)?;
            if is_new && let Err(why) = with_history_mut(app, |h| h.mark_agent(thread)) {
                let _ = app.failed(turn, "The chat could not be kept");
                return Err(why);
            }
            on_thread(TurnKept { thread, turn });
            let mut pending = Pending {
                threads: app,
                turn,
                root: None,
                settled: false,
            };
            let Ready {
                setup,
                prices,
                google,
                addresses,
                todos,
                mail_mirrors,
                may_add_todo,
                may_add_event,
                may_draft,
            } = match ready_for(app, thread).await {
                Ok(ready) => ready,
                Err(message) => {
                    pending.settled = true;
                    app.failed(turn, &message)?;
                    let error = Error {
                        kind: ErrorKind::Other,
                        message,
                    };
                    return Ok((thread, AnswerOutcome::Failed(error), None));
                }
            };
            let root = tracing::info_span!(
                QUESTION,
                turn_id = turn as u64,
                outcome = tracing::field::Empty,
                error_kind = tracing::field::Empty,
                task = setup.task.key(),
                task_provider = setup.provider.as_str(),
                task_model = hyperme_core::chat::AnswerModel::model(&setup.model),
                task_reasoning = setup.reasoning.as_deref().unwrap_or("provider default"),
            );
            pending.root = Some(root.clone());
            let span = tracing::info_span!(
                parent: &root,
                ANSWER,
                tokens_in = tracing::field::Empty,
                tokens_out = tracing::field::Empty,
            );

            let on_text = Mutex::new(on_text);
            let first = std::sync::Once::new();
            let step = |line: &str| {
                first.call_once(|| tracing::info!(name: FIRST_STEP, "first step"));
                let mut on_text = on_text.lock().unwrap_or_else(PoisonError::into_inner);
                (*on_text)(&format!("{line}\n"));
            };
            let seen = Seen::default();
            let connector = &google.connector;
            let reads = read_of(connector).zip(reads_of(connector));
            let reply = match reads.zip(read_todos()) {
                None => Reply::Failed(Error {
                    kind: ErrorKind::Other,
                    message: "This calendar and mail cannot be read".to_owned(),
                }),
                Some((((pull, tool), (mail_pull, ..)), todos_tool)) => {
                    let now = MacClock.now();
                    let rules = setup.context.rules;
                    let (today, day_began_ms) = crate::tasks::today_of(&MacClock, &rules, now);
                    let calendar = Calendar {
                        pull,
                        tool,
                        accounts: google.calendar,
                        now,
                        today,
                        zone: &MacClock,
                        step: &step,
                        seen: &seen,
                    };
                    let mail = Mail {
                        pull: mail_pull,
                        accounts: google.mail,
                        addresses,
                        now,
                        zone: &MacClock,
                        step: &step,
                        seen: &seen,
                    };
                    let todos = Todos {
                        tool: todos_tool,
                        open: todos,
                        mail: mail_mirrors,
                        rules,
                        today,
                        day_began_ms,
                        now,
                        zone: &MacClock,
                        step: &step,
                        seen: &seen,
                    };
                    let events =
                        may_add_event
                            .as_ref()
                            .map(|(registry, connectors, cache)| Events {
                                registry,
                                connectors,
                                time_zone: &setup.context.time_zone,
                                cache: &**cache,
                            });
                    let request = Request {
                        text: question.as_str(),
                        earlier: &earlier,
                        context: &setup.context,
                        may_add_todo,
                        events: events.as_ref(),
                        may_draft,
                    };
                    work_it_out(
                        &setup.model,
                        prices,
                        connector,
                        (&calendar, &mail, &todos),
                        &Kept { app, thread },
                        &request,
                    )
                    .instrument(span.clone())
                    .await
                }
            };
            pending.settled = true;
            match reply {
                Reply::Answered {
                    text,
                    note,
                    used,
                    tokens_in,
                    tokens_out,
                    change,
                } => {
                    span.record("tokens_in", tokens_in);
                    span.record("tokens_out", tokens_out);
                    root.record("outcome", "answered");
                    let model = hyperme_core::chat::AnswerModel::model(&setup.model);
                    let made = change.as_ref().map(|change| &change.made);
                    let event = matches!(made, Some(Made::Event(_)));
                    let draft = matches!(made, Some(Made::Reply(_)));
                    // Read now: a change may have ended so while this answer was written.
                    let turns = with_history(app, |h| h.turns(thread)).unwrap_or_default();
                    let again = except.is_some();
                    let of_event = unsure(&turns, EVENT_UNSURE).filter(|_| event || again);
                    let of_draft = unsure(&turns, DRAFT_UNSURE).filter(|_| draft || again);
                    let notes = note.as_deref().into_iter().chain(of_event).chain(of_draft);
                    let notes: Vec<&str> = notes.collect();
                    let note = (!notes.is_empty()).then(|| notes.join("\n\n"));
                    with_history_mut(app, |h| {
                        h.agent_answered(turn, &text, model, &used, note.as_deref())
                    })
                    .or_else(|why| {
                        app.failed(turn, "The answer could not be saved")?;
                        Err(why)
                    })?;
                    let outcome = AnswerOutcome::Answered {
                        text: with_note(&text, note.as_deref()),
                        day_offered: false,
                        day_called: false,
                        tokens_in,
                        tokens_out,
                    };
                    let change = change.map(|change| {
                        let by = Prepared {
                            thread,
                            turn,
                            hold: 0,
                            since,
                            spanish: change.spanish,
                            shown: None,
                            ended: None,
                        };
                        let (step, view) = crate::voice_commands::prepared_card(change.made, by);
                        Box::new(match event || of_event.is_some() {
                            true => (step, crate::event_card::retried(view)),
                            false => (step, view),
                        })
                    });
                    Ok((thread, outcome, change))
                }
                Reply::Failed(error) => {
                    root.record("outcome", "failed");
                    root.record(
                        "error_kind",
                        format!("{:?}", error.kind).to_lowercase().as_str(),
                    );
                    app.failed(turn, &thread_message(&error.message))?;
                    Ok((thread, AnswerOutcome::Failed(error), None))
                }
            }
        }
        _ => {
            use hyperme_core::trace::{ANSWER, FIRST_STEP, QUESTION};
            use tracing::Instrument;

            let since = crate::runtime::asked(app, question.aloud());
            let is_new = thread.is_none();
            let turns = match thread {
                Some(id) => with_history(app, |h| h.turns(id))?,
                None => Vec::new(),
            };
            let earlier = earlier_or_asking(turns, except);
            let (thread, turn) = Threads::ask(app, thread, question.as_str(), from)?;
            if is_new && let Err(why) = with_history_mut(app, |h| h.mark_agent(thread)) {
                let _ = app.failed(turn, "The chat could not be kept");
                return Err(why);
            }
            on_thread(TurnKept { thread, turn });
            let mut pending = Pending {
                threads: app,
                turn,
                root: None,
                settled: false,
            };
            let Ready {
                setup,
                prices,
                google,
                addresses,
                todos,
                mail_mirrors,
                may_add_todo,
                may_add_event,
                may_draft,
            } = match ready_for(app, thread).await {
                Ok(ready) => ready,
                Err(message) => {
                    pending.settled = true;
                    app.failed(turn, &message)?;
                    let error = Error {
                        kind: ErrorKind::Other,
                        message,
                    };
                    return Ok((thread, AnswerOutcome::Failed(error), None));
                }
            };
            let root = tracing::info_span!(
                QUESTION,
                turn_id = turn as u64,
                outcome = tracing::field::Empty,
                error_kind = tracing::field::Empty,
                task = setup.task.key(),
                task_provider = setup.provider.as_str(),
                task_model = hyperme_core::chat::AnswerModel::model(&setup.model),
                task_reasoning = setup.reasoning.as_deref().unwrap_or("provider default"),
            );
            pending.root = Some(root.clone());
            let span = tracing::info_span!(
                parent: &root,
                ANSWER,
                tokens_in = tracing::field::Empty,
                tokens_out = tracing::field::Empty,
            );

            let on_text = Mutex::new(on_text);
            let first = std::sync::Once::new();
            let step = |line: &str| {
                first.call_once(|| tracing::info!(name: FIRST_STEP, "first step"));
                let mut on_text = on_text.lock().unwrap_or_else(PoisonError::into_inner);
                (*on_text)(&format!("{line}\n"));
            };
            let seen = Seen::default();
            let connector = &google.connector;
            let reads = read_of(connector).zip(reads_of(connector));
            let reply = match reads.zip(read_todos()) {
                None => Reply::Failed(Error {
                    kind: ErrorKind::Other,
                    message: "This calendar and mail cannot be read".to_owned(),
                }),
                Some((((pull, tool), (mail_pull, ..)), todos_tool)) => {
                    let now = MacClock.now();
                    let rules = setup.context.rules;
                    let (today, day_began_ms) = crate::tasks::today_of(&MacClock, &rules, now);
                    let calendar = Calendar {
                        pull,
                        tool,
                        accounts: google.calendar,
                        now,
                        today,
                        zone: &MacClock,
                        step: &step,
                        seen: &seen,
                    };
                    let mail = Mail {
                        pull: mail_pull,
                        accounts: google.mail,
                        addresses,
                        now,
                        zone: &MacClock,
                        step: &step,
                        seen: &seen,
                    };
                    let todos = Todos {
                        tool: todos_tool,
                        open: todos,
                        mail: mail_mirrors,
                        rules,
                        today,
                        day_began_ms,
                        now,
                        zone: &MacClock,
                        step: &step,
                        seen: &seen,
                    };
                    let events =
                        may_add_event
                            .as_ref()
                            .map(|(registry, connectors, cache)| Events {
                                registry,
                                connectors,
                                time_zone: &setup.context.time_zone,
                                cache: &**cache,
                            });
                    let request = Request {
                        text: question.as_str(),
                        earlier: &earlier,
                        context: &setup.context,
                        may_add_todo,
                        events: events.as_ref(),
                        may_draft,
                    };
                    work_it_out(
                        &setup.model,
                        prices,
                        connector,
                        (&calendar, &mail, &todos),
                        &Kept { app, thread },
                        &request,
                    )
                    .instrument(span.clone())
                    .await
                }
            };
            pending.settled = true;
            match reply {
                Reply::Answered {
                    text,
                    note,
                    used,
                    tokens_in,
                    tokens_out,
                    change,
                } => {
                    span.record("tokens_in", tokens_in);
                    span.record("tokens_out", tokens_out);
                    root.record("outcome", "answered");
                    let model = hyperme_core::chat::AnswerModel::model(&setup.model);
                    let made = change.as_ref().map(|change| &change.made);
                    let event = matches!(made, Some(Made::Event(_)));
                    let draft = matches!(made, Some(Made::Reply(_)));
                    // Read now: a change may have ended so while this answer was written.
                    let turns = with_history(app, |h| h.turns(thread)).unwrap_or_default();
                    let again = except.is_some();
                    let of_event = unsure(&turns, EVENT_UNSURE).filter(|_| event || again);
                    let of_draft = unsure(&turns, DRAFT_UNSURE).filter(|_| draft || again);
                    let notes = note.as_deref().into_iter().chain(of_event).chain(of_draft);
                    let notes: Vec<&str> = notes.collect();
                    let note = (!notes.is_empty()).then(|| notes.join("\n\n"));
                    with_history_mut(app, |h| {
                        h.agent_answered(turn, &text, model, &used, note.as_deref())
                    })
                    .or_else(|why| {
                        app.failed(turn, "The answer could not be saved")?;
                        Err(why)
                    })?;
                    let outcome = AnswerOutcome::Answered {
                        text: with_note(&text, note.as_deref()),
                        day_offered: false,
                        day_called: false,
                        tokens_in,
                        tokens_out,
                    };
                    let change = change.map(|change| {
                        let by = Prepared {
                            thread,
                            turn,
                            hold: 0,
                            since,
                            spanish: change.spanish,
                            shown: None,
                            ended: None,
                        };
                        let (step, view) = crate::voice_commands::prepared_card(change.made, by);
                        Box::new(match event && of_event.is_some() {
                            true => (step, crate::event_card::retried(view)),
                            false => (step, view),
                        })
                    });
                    Ok((thread, outcome, change))
                }
                Reply::Failed(error) => {
                    root.record("outcome", "failed");
                    root.record(
                        "error_kind",
                        format!("{:?}", error.kind).to_lowercase().as_str(),
                    );
                    app.failed(turn, &thread_message(&error.message))?;
                    Ok((thread, AnswerOutcome::Failed(error), None))
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hyperme_core::commands::event::Clashes;
    use hyperme_platform::history::TurnState;
    use time::macros::datetime;

    /// Spec 922, AC-24 (R-33): each way of asking has its own count, whichever was noted last.
    #[test]
    fn each_way_of_asking_has_its_own_count() {
        let at = |keys, dictations| Since {
            keys: Some(keys),
            dictations,
        };
        let mut asked = Asked::default();
        asked.note(false, at(4, 1));
        asked.note(true, at(6, 2));
        assert_eq!(asked.of(false), at(4, 1));
        assert_eq!(asked.of(true), at(6, 2));
        asked.note(false, at(7, 2));
        assert_eq!(asked.of(false), at(7, 2));
        assert_eq!(asked.of(true), at(6, 2));
    }

    /// Spec 922, AC-24 (R-33): the card takes an Enter only when nothing was typed or dictated since the
    /// request, and a click when that cannot be known, as without Input Monitoring.
    #[test]
    fn keys_that_cannot_be_heard_may_have_been_typed() {
        let at = |keys, dictations| Since { keys, dictations };
        assert!(at(Some(4), 1).nothing_until(at(Some(4), 1)));
        assert!(!at(Some(4), 1).nothing_until(at(Some(5), 1)));
        assert!(!at(Some(4), 1).nothing_until(at(Some(4), 2)));
        // Never heard, allowed only after the request, and taken away after it.
        assert!(!at(None, 1).nothing_until(at(None, 1)));
        assert!(!at(None, 1).nothing_until(at(Some(1), 1)));
        assert!(!at(Some(4), 1).nothing_until(at(None, 1)));
    }

    struct Utc;

    impl Zone for Utc {
        fn offset_at(&self, _: time::UtcDateTime) -> time::UtcOffset {
            time::UtcOffset::UTC
        }
    }

    /// Spec 922 AC-24, R-19 (slice 7, decision 9): right before the write, an event that ended while its card
    /// waited is refused, and so is one whose account was signed in again; another account's sign-in is not
    /// looked at.
    #[test]
    fn an_event_is_checked_again_right_before_the_write() {
        let args = serde_json::json!({
            "summary": "Lunch", "startTime": "2027-01-07T13:00:00", "endTime": "2027-01-07T13:30:00",
        });
        let plan = EventPlan {
            connector: "google".to_owned(),
            server: "calendar".to_owned(),
            tool: CREATE_EVENT.to_owned(),
            preview: crate::event_card::preview_for("google:work", CREATE_EVENT, &args),
            clashes: Clashes::Checking,
        };
        let (under_way, over) = (
            datetime!(2027-01-07 13:29 UTC).to_utc(),
            datetime!(2027-01-07 13:30 UTC).to_utc(),
        );
        let changed = Err(ACCOUNT_CHANGED.to_owned());
        for (sources, now, right) in [
            (&["google:work"][..], under_way, Ok(())),
            (&["google:work", "google:home#earlier"], under_way, Ok(())),
            (
                &["google:work"],
                over,
                Err("That time has already passed".to_owned()),
            ),
            (&["google:work", "google:work#earlier"], under_way, changed),
        ] {
            let known = sources.iter().map(|s| (*s).to_owned()).collect();
            assert_eq!(
                still_right(Some(known), "google:work", Some(&plan), now, &Utc),
                right,
                "{sources:?}"
            );
        }
    }

    /// Spec 922 AC-24 (slice 7, decision 10): once an event or a draft may have been added, the chat goes on
    /// saying so of that kind, by the turn it was said in or, when Regenerate took that one, by the note of the
    /// next.
    #[test]
    fn a_change_that_may_be_there_is_not_forgotten() {
        let turn = |answer: &str, note: Option<&str>| Turn {
            id: 7,
            asked_ms: 0,
            question: "Lunch tomorrow".to_owned(),
            answer: Some(answer.to_owned()),
            state: TurnState::Answered,
            message: None,
            model: None,
            has_audio: false,
            used: Vec::new(),
            note: note.map(str::to_owned),
        };
        for (at, notes, other) in [
            (0, EVENT_UNSURE, DRAFT_UNSURE),
            (1, EVENT_UNSURE, DRAFT_UNSURE),
            (0, DRAFT_UNSURE, EVENT_UNSURE),
            (1, DRAFT_UNSURE, EVENT_UNSURE),
        ] {
            let note = notes[at];
            let by = Prepared {
                thread: 3,
                turn: 7,
                hold: 0,
                since: Since::default(),
                spanish: at == 1,
                shown: None,
                ended: Some(Ended::MayBeThere(notes)),
            };
            let said = turn(&by.sentence(), None);
            let turns = [said, turn("In October.", None)];
            assert_eq!(unsure(&turns, notes), Some(note));
            assert_eq!(unsure(&turns, other), None);
            let next = turn("The card closed. Nothing was added.", Some(note));
            assert_eq!(unsure(&[next], notes), Some(note));
        }
        assert_eq!(unsure(&[turn("It was added.", None)], EVENT_UNSURE), None);
    }
}
