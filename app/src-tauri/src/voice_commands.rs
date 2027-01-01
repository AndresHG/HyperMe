//! Voice commands in the app (specs/27-voice-commands, slice 6; spec 92, slice 9): the command
//! handler the engine hands a named command to, and the steps of its card.
//!
//! The handler works out the command (stages 1 to 3, within `commands.deadline_ms`), then:
//! - a task command saves at once and leaves the done card (⌘Z, then Paste as text), or a
//!   choice card (1 to 3) when a name fits several tasks, one (1 to 5) when a reminder has no
//!   time (specs/1291-alerts, R-44), or a best-guess card (↵) when the keyword came late (R-13,
//!   R-15, R-23, R-24);
//! - a ticket leaves its preview card; ↵ makes the one write through `run_ticket` (R-16);
//! - a question goes back to the engine for the question handler;
//! - anything else, words the model read as dictation or whose answer was refused, shows the
//!   "didn't understand" card: ↵ tries again, Paste as text (⌘↵) pastes only on a click. Words
//!   routed by the name or the command key are never pasted on their own (owner, 5 December
//!   2026; R-23 as amended).
//!
//! The card is shown once the dictation is idle (the runtime's status loop), and its keys come
//! from card keys; every card also works by click.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use hyperme_core::agent::change;
use hyperme_core::agent::door::{self, WORK_IT_OUT};
use hyperme_core::commands::event::{CREATE_EVENT, EventPlan};
use hyperme_core::commands::handler::{Command, CommandHandler, Ran};
use hyperme_core::commands::keywords::{KeywordTable, Stage1};
use hyperme_core::commands::remind;
use hyperme_core::commands::similar::{self, SimilarIssue, SimilarSearch};
use hyperme_core::commands::stages::{Context, Joined, Noted, ReadBy, Stages, Understood};
use hyperme_core::commands::task_actions::{
    self, Applied, Change, Heard, Pick, Plan, PlanError, Question, Undo, UndoError,
};
use hyperme_core::commands::ticket::{self, CREATE_TICKET, TICKET_ROW, TicketPlan};
use hyperme_core::commands::tools::ToolRegistry;
use hyperme_core::tasks::{Due, Reminder, Task, TaskId, TaskStore};
use hyperme_core::traits::ErrorKind;
use hyperme_platform::task_store::SqliteTaskStore;
use tauri::AppHandle;

use crate::agent::{Ended, Prepared};
use crate::pill::{CommandStep, CommandView};
use crate::tasks::AppClock;

/// The command handler the engine is given.
pub struct AppCommands(pub AppHandle);

impl CommandHandler for AppCommands {
    fn run(&self, command: Command) -> Pin<Box<dyn Future<Output = Ran> + Send + '_>> {
        Box::pin(run(self.0.clone(), command))
    }

    /// Spec 381 R-23: a mail thread's answer card is on screen.
    fn in_mail_thread(&self) -> bool {
        crate::mail_summary::open_in_mail(&self.0).is_some()
    }

    /// Spec 922 R-2a: only with the agent's door open, and never a whole day question, which
    /// needs no model.
    fn routes_question(&self, question: &str) -> bool {
        match crate::numbered::number() {
            91 | 92 => true,
            93 => false,
            94 | 95 => {
                !self.in_mail_thread() && door_open(&self.0) || !is_day_question(&self.0, question)
            }
            112 | 114 => {
                self.in_mail_thread() && door_open(&self.0) && !is_day_question(&self.0, question)
            }
            113 => {
                !self.in_mail_thread() && door_open(&self.0) && is_day_question(&self.0, question)
            }
            115 => {
                !self.in_mail_thread() || door_open(&self.0) && !is_day_question(&self.0, question)
            }
            _ => {
                !self.in_mail_thread() && door_open(&self.0) && !is_day_question(&self.0, question)
            }
        }
    }
}

/// Whether the agent's door is open (spec 922, R-4, R-7): the switch is on, the agent has a fit
/// model, and the Commands model has a measured score.
fn door_open<H: CommandHost>(host: &H) -> bool {
    host.config().is_ok_and(|config| config.agent().is_some())
        && host
            .command_models()
            .is_ok_and(|models| models.joined().is_some())
}

/// "Let Hyper work things out" is on with no model to run it (spec 922, R-7).
fn needs_model<H: CommandHost>(host: &H) -> bool {
    match crate::numbered::number() {
        116 => true,
        117 => false,
        _ => host.config().is_ok_and(|config| config.agent_needs_model()),
    }
}

fn is_day_question<H: CommandHost>(host: &H, question: &str) -> bool {
    match crate::numbered::number() {
        118 => true,
        119 => false,
        _ => host.config().is_ok_and(|config| {
            hyperme_core::commands::day::DayRows::new(&config.commands.day)
                .is_day_question(question)
        }),
    }
}

/// What was said, carried through a command's cards: the words for Paste as text, the process
/// it was said into (Paste as text only pastes there), and the History entry that keeps the
/// words until the command is done or pasted (review of PR 355).
#[derive(Debug, Clone, Default)]
pub struct Said {
    pub words: String,
    /// The process in front when the command started: Paste as text pastes only there
    /// (`chats::paste_allowed`, the answer card's rule).
    pub pid: Option<i32>,
    pub dictation: Option<hyperme_core::traits::DictationId>,
    /// The tool the command called, for the command log (#284).
    pub tool: String,
    /// What the command log keeps of it (#284): the words with the name stripped, the tool's
    /// plain label and class, the call's fields as JSON, its main field, the steps in plain
    /// words and the result's link. With history off the log keeps only the label.
    pub text: String,
    pub label: &'static str,
    pub class: &'static str,
    pub fields: Option<String>,
    pub field: Option<String>,
    pub steps: Vec<String>,
    pub link: Option<String>,
    /// The dictation's trace key, for the row's own stage bars (review of PR 365).
    pub trace_key: Option<u64>,
    /// The row a Retry from the page retried.
    pub retry_of: Option<i64>,
    /// The tracker account a ticket ↵ made went to, so the next ticket with no tracker named
    /// goes there too (spec 382 R-16b).
    pub account: Option<String>,
    /// The command as said, with the selected text it left out, while a card offers to include
    /// it (#1567, [`offer_text`]): in memory only, gone with that card, never in a row or a trace.
    pub again: Option<Box<Command>>,
    pub alive: Alive,
    /// The agent prepared it (specs/922-hyper-agent, slice 7): the turn in Chat that says how it ends.
    pub agent: Option<Box<Prepared>>,
}

/// One for each [`Said`] there is: on a card, on its way from one to the next or being written to
/// the log. While there is any, its words may still reach the log, so Forget waits (spec 12,
/// `forget.md`, R-130).
#[derive(Debug)]
pub struct Alive(&'static AtomicUsize);

static ALIVE: AtomicUsize = AtomicUsize::new(0);

impl Alive {
    fn one_of(count: &'static AtomicUsize) -> Self {
        count.fetch_add(1, Ordering::SeqCst);
        Self(count)
    }
}

impl Default for Alive {
    fn default() -> Self {
        Self::one_of(&ALIVE)
    }
}

impl Clone for Alive {
    fn clone(&self) -> Self {
        Self::one_of(self.0)
    }
}

impl Drop for Alive {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

/// The words of a command are held somewhere, and may still be written to its log.
pub fn any_alive() -> bool {
    ALIVE.load(Ordering::SeqCst) > 0
}

impl Said {
    /// What was said in `command`, before anything is understood of it.
    fn of(command: &Command) -> Said {
        Said::of_said(
            command,
            hyperme_platform::paste::macos::frontmost().map(|(pid, _)| pid),
        )
    }

    /// As [`of`](Self::of), said into the process `pid`.
    fn of_said(command: &Command, pid: Option<i32>) -> Said {
        Said {
            words: command.words.clone(),
            pid,
            dictation: command.dictation,
            tool: String::new(),
            text: command.text.clone(),
            label: "Command",
            class: "local",
            fields: None,
            field: None,
            steps: if command.left_out.is_some() {
                vec![SELECTION_LEFT_OUT.to_owned()]
            } else {
                Vec::new()
            },
            link: None,
            trace_key: command.trace_key,
            retry_of: None,
            account: None,
            again: None,
            alive: Alive::default(),
            agent: None,
        }
    }

    /// The tool understood, with its label, class and fields.
    fn called(self, call: &hyperme_core::commands::tools::ValidCall<'_>, how: &str) -> Said {
        use hyperme_core::commands::tools::ToolClass;
        let mut steps = self.steps;
        steps.push(how.to_owned());
        Said {
            tool: call.tool.name.clone(),
            label: label_of(&call.tool.name),
            class: match call.tool.class {
                ToolClass::Local => "local",
                ToolClass::Outside => "outside",
                ToolClass::Read => "read",
            },
            fields: Some(call.arguments.to_string()),
            steps,
            ..self
        }
    }
}

impl Said {
    /// Changed on its card from a to-do into a fact, or back (spec 12, R-136).
    pub(crate) fn now_by(self, tool: &str) -> Said {
        Said {
            tool: tool.to_owned(),
            label: label_of(tool),
            ..self
        }
    }
}

/// The command that adds to-dos.
pub(crate) const ADD_TASKS: &str = "add_tasks";

/// A tool's plain label on the Commands page.
pub(crate) fn label_of(tool: &str) -> &'static str {
    match tool {
        ADD_TASKS => "Task",
        "update_task" => "Task change",
        "finish_task" => "Task done",
        CREATE_TICKET => "Ticket",
        CREATE_EVENT => "Event",
        hyperme_core::mail::summary::SUMMARIZE_MAIL => "Mail summary",
        hyperme_core::mail::summary::DRAFT_REPLY => "Draft reply",
        hyperme_core::knowledge::remember::NAME => "Fact",
        _ => "Command",
    }
}

/// How a command ended: spec 27 R-28's six outcomes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    /// Saved at once, and the done card went without ⌘Z.
    Done,
    /// Saved after ↵ or a pick (a best guess, a choice, a ticket).
    Confirmed,
    /// Saved, then ⌘Z (the words pasted as text or not).
    Undone,
    Failed,
    TooLong,
    /// Esc, the card went unanswered, or Paste as text on a best guess: nothing written.
    Dropped,
}

impl End {
    fn outcome(self) -> hyperme_platform::history::CommandOutcome {
        use hyperme_platform::history::CommandOutcome;
        match self {
            End::Done => CommandOutcome::Done,
            End::Confirmed => CommandOutcome::Confirmed,
            End::Undone => CommandOutcome::Undone,
            End::Failed => CommandOutcome::Failed,
            End::TooLong => CommandOutcome::TookTooLong,
            End::Dropped => CommandOutcome::Dropped,
        }
    }
}

/// The command log's row for a command that ended `end` (#284). `undo` is kept only for a
/// command still done: a ⌘Z on its card ends it Undone, with no record, so the Commands page
/// can never undo it again.
pub(crate) fn log_row(
    end: End,
    said: &Said,
    undo: Option<Undo>,
) -> hyperme_platform::history::NewCommand {
    let undo = undo
        .filter(|_| matches!(end, End::Done | End::Confirmed))
        .and_then(|u| serde_json::to_string(&u).ok());
    hyperme_platform::history::NewCommand {
        history_id: said.dictation,
        said: Some(said.text.clone()).filter(|t| !t.is_empty()),
        tool: said.tool.clone(),
        label: said.label.to_owned(),
        field: said.field.clone(),
        fields: said.fields.clone(),
        steps: (!said.steps.is_empty())
            .then(|| serde_json::to_string(&said.steps).ok())
            .flatten(),
        class: said.class.to_owned(),
        outcome: end.outcome(),
        link: said.link.clone(),
        undo,
        trace_key: said.trace_key.map(|k| k as i64),
        retry_of: said.retry_of,
        account: said.account.clone(),
    }
}

/// The one point where a command ends, whatever ended it (#231, #284): one call writes its
/// command log row and adds it to the usage totals (`SqliteHistory::log_command`), on a
/// blocking thread, never on the engine's task. With history off the store keeps only the
/// numbers and the label, and the undo record in memory. Of a change the agent prepared, Chat says how
/// it ended too (spec 922, R-22).
pub fn ended(app: &AppHandle, end: End, said: &Said, undo: Option<Undo>) {
    match crate::numbered::number() {
        122 => (),
        _ => {
            let row = log_row(end, said, undo);
            let prepared = said.agent.clone();
            let app = app.clone();
            let alive = said.alive.clone();
            tauri::async_runtime::spawn_blocking(move || {
                // Only the write holds the history lock: no trace cleanup (nothing is deleted), as the
                // usage totals do (PR 343), so the next key-down waits at most for this one insert.
                match crate::runtime::with_history_store(&app, |h| h.log_command(row)) {
                    Ok(_) => crate::home::refresh(&app, "commands"),
                    // The message only: it never holds the words.
                    Err(why) => tracing::warn!("command log: {why}"),
                }
                if let Some(prepared) = prepared {
                    crate::agent::say_ended(&app, &prepared, true);
                }
                // After Chat has its last sentence too: Forget waits for both (spec 12, R-130).
                drop(alive);
            });
        }
    }
}

/// Whether letting go of `step` ends what its words were for, so its History row goes: only a
/// done command's. After ⌘Z (`Undone`) or on any card still asking, the row keeps the words
/// (review of PR 355).
pub fn discards_words(step: &Step) -> bool {
    match step {
        Step::Done { .. } => true,
        Step::Remember { step, .. } => step.is_done(),
        _ => false,
    }
}

/// A step the runtime let go of (Esc, the card went, a new dictation, the done card's time
/// ran out): a done step ends as done or confirmed, with its Undo value, and its words'
/// History row goes; an undone one ends undone and keeps the row; any other ends dropped and
/// keeps it.
pub fn dropped(app: &AppHandle, step: Step) {
    // Spec 381 R-24: Esc on a draft asked in Chat leaves "Draft dropped" in its thread.
    crate::mail_summary::dropped(app, &step);
    let_go(app, step);
}

/// How a command ends and lets go of its words: the app's history, or a test's fake.
pub(crate) trait Ends {
    fn end(&self, end: End, said: &Said, undo: Option<Undo>);
    fn finish(&self, said: &Said);
    /// Chat says how a change ended while its done card is still up (spec 922, slice 7).
    fn tell(&self, prepared: &Prepared);
}

impl Ends for AppHandle {
    fn end(&self, end: End, said: &Said, undo: Option<Undo>) {
        ended(self, end, said, undo);
    }
    fn finish(&self, said: &Said) {
        finished(self, said);
    }
    fn tell(&self, prepared: &Prepared) {
        match crate::numbered::number() {
            123 => (),
            _ => {
                let (app, prepared) = (self.clone(), prepared.clone());
                tauri::async_runtime::spawn_blocking(move || {
                    crate::agent::say_ended(&app, &prepared, false);
                });
            }
        }
    }
}

/// Where a command's task writes go, and who hears that Today changed: the app, or a test's
/// fake.
pub(crate) trait TaskWrites: Ends {
    fn tasks(&self) -> Result<(Arc<SqliteTaskStore>, hyperme_core::tasks::DayRules), String>;
    /// Today's tasks changed: Home, its dot and the mark on Hyper follow (spec 391, R-12; spec
    /// 92, R-21).
    fn today_changed(&self);
    /// These were added or changed by voice (specs/1291-alerts, R-42).
    fn wrote(&self, ids: &[TaskId]);
}

impl TaskWrites for AppHandle {
    fn tasks(&self) -> Result<(Arc<SqliteTaskStore>, hyperme_core::tasks::DayRules), String> {
        crate::tasks::state(self)
    }
    fn today_changed(&self) {
        crate::tasks::today_changed(self);
    }
    fn wrote(&self, ids: &[TaskId]) {
        crate::tasks::wrote_by_voice(self, ids);
    }
}

/// [`dropped`], over any [`Ends`].
fn let_go(ends: &impl Ends, step: Step) {
    if discards_words(&step)
        && let Some(said) = step.said()
    {
        ends.finish(said);
    }
    match step {
        Step::Done {
            undo,
            said,
            confirmed,
        } => {
            let end = if confirmed { End::Confirmed } else { End::Done };
            ends.end(end, &said, undo);
        }
        Step::Undone { said } => ends.end(End::Undone, &said, None),
        Step::Apply { said, .. }
        | Step::Offline { said, .. }
        | Step::Choose { said, .. }
        | Step::Confirm { said, .. }
        | Step::Ticket { said, .. }
        | Step::Unclear { said, .. } => ends.end(End::Dropped, &said, None),
        Step::Mail {
            step,
            said: Some(said),
        } => ends.end(crate::mail_draft::end_when_let_go(&step), &said, None),
        Step::Event {
            step,
            said: Some(said),
        } => ends.end(crate::event_card::end_when_let_go(&step), &said, None),
        Step::Remember { step, said } => {
            let (end, undo) = crate::remember_card::end_when_let_go(&step);
            ends.end(end, &said, undo);
        }
        Step::Notice(_)
        | Step::Fix { .. }
        | Step::Mail { said: None, .. }
        | Step::Event { said: None, .. }
        | Step::PutOff(_) => {}
    }
}

/// Where a command's card is: what its keys and buttons act on.
pub enum Step {
    /// Sure: applied by the runtime once the dictation has ended, never inside the engine, so
    /// Esc on the pill can never drop a half-done write (R-19). Then the done card.
    Apply {
        plan: Plan,
        said: Said,
        title: String,
        lines: Vec<String>,
    },
    /// Offline: the words saved as a task to check the date (R-22), by the runtime likewise.
    Offline {
        task: hyperme_core::tasks::NewTask,
        said: Said,
    },
    /// A name fits several tasks, or a blocker fits none: 1 to 3 picks (R-24, spec 92 R-9). A
    /// reminder with no time: 1 to 5 (specs/1291-alerts, R-44).
    Choose { plan: Plan, said: Said },
    /// The best guess, waiting for ↵ (R-23, C-4).
    Confirm { plan: Plan, said: Said },
    /// A ticket's preview: ↵ makes it, Esc drops it (R-13, R-16).
    Ticket { plan: TicketPlan, said: Said },
    /// Saved: ⌘Z undoes it for 10 seconds (R-13, R-15). `confirmed`: after ↵ or a pick.
    Done {
        undo: Option<Undo>,
        said: Said,
        confirmed: bool,
    },
    /// Undone: ↵ pastes the words as text (R-15).
    Undone { said: Said },
    /// Not understood (R-23 as amended 5 December 2026): ↵ tries again with a fresh model call,
    /// Paste as text (⌘↵) pastes the words only when asked, Esc or the card going drops it.
    Unclear { command: Command, said: Said },
    /// A line to read; with no History entry to keep them, the words for Paste as text (R-20).
    Notice(Option<Said>),
    /// A notice whose main button opens Settings at `place`, where its line says to fix it:
    /// "Commands have no key" opens the Voice commands key box (#1086, the owner: "Sí, con
    /// botón"). The words for Paste as text as [`Step::Notice`]'s.
    Fix {
        place: &'static str,
        words: Option<Said>,
    },
    /// Draft on a mail (spec 381 slice 4): its own steps, on the same card. `said` is `None`
    /// once the command has ended (the draft saved).
    Mail {
        step: crate::mail_draft::Step,
        said: Option<Said>,
    },
    /// An event for the calendar (spec 232 slice B4): its preview, done and offline steps, on
    /// the ticket path's card. `said` is `None` once the command has ended (the event added).
    Event {
        step: crate::event_card::Step,
        said: Option<Said>,
    },
    /// "Hyper, remember …" (spec 12): its own steps, on the same card.
    Remember {
        step: crate::remember_card::Step,
        said: Said,
    },
    /// Later on an alert put its to-dos off: ⌘Z brings them back for 10 seconds. No command, so
    /// nothing was said and nothing ends (specs/1291-alerts, R-23).
    PutOff(crate::tasks::PutBack),
}

impl Step {
    /// Whether the runtime runs this step before any card shows.
    pub fn runs_first(&self) -> bool {
        match self {
            Step::Apply { .. } | Step::Offline { .. } => true,
            // Spec 381 slice 5: a summary, and a draft asked in Chat.
            Step::Mail { step, .. } => step.runs_first(),
            Step::Remember { step, .. } => matches!(step, crate::remember_card::Step::Tell(_)),
            _ => false,
        }
    }

    /// What was said, when the step still carries it.
    pub fn said(&self) -> Option<&Said> {
        match self {
            Step::Apply { said, .. }
            | Step::Offline { said, .. }
            | Step::Choose { said, .. }
            | Step::Confirm { said, .. }
            | Step::Ticket { said, .. }
            | Step::Done { said, .. }
            | Step::Undone { said }
            | Step::Remember { said, .. }
            | Step::Unclear { said, .. } => Some(said),
            Step::Notice(said)
            | Step::Fix { words: said, .. }
            | Step::Mail { said, .. }
            | Step::Event { said, .. } => said.as_ref(),
            Step::PutOff(_) => None,
        }
    }

    /// The change the agent prepared, while its card waits for an answer (spec 922, slice 7), or, for a draft,
    /// before it is written.
    pub fn prepared(&self) -> Option<&Prepared> {
        match self {
            Step::Confirm { said, .. }
            | Step::Mail {
                said: Some(said), ..
            }
            | Step::Event {
                step: crate::event_card::Step::Card(_),
                said: Some(said),
            } => said.agent.as_deref(),
            _ => None,
        }
    }

    /// The event whose card waits for an answer.
    pub fn event(&self) -> Option<&EventPlan> {
        match crate::numbered::number() {
            124 => None,
            125 => match self {
                _ => None,
            },
            _ => match self {
                Step::Event {
                    step: crate::event_card::Step::Card(plan),
                    ..
                } => Some(plan),
                _ => None,
            },
        }
    }

    /// [`prepared`](Self::prepared), to change in place.
    pub fn prepared_mut(&mut self) -> Option<&mut Prepared> {
        match self {
            Step::Confirm { said, .. }
            | Step::Mail {
                said: Some(said), ..
            }
            | Step::Event {
                step: crate::event_card::Step::Card(_),
                said: Some(said),
            } => said.agent.as_deref_mut(),
            _ => None,
        }
    }

    /// Its card comes on screen now: a change of the agent's takes no answer for [`LOOK_FIRST`].
    pub fn shows(&mut self, now: std::time::Instant) {
        if let Some(prepared) = self.prepared_mut() {
            prepared.shown = Some(now);
        }
    }

    /// Whether a click comes too soon to be an answer to this card (spec 922, AC-24). An Enter so soon is
    /// not taken at all (`card_keys::LOOK_FIRST`), and what the card's own keys take comes later than this
    /// ends: it is `shown` before it holds them.
    fn too_soon(&self, now: std::time::Instant) -> bool {
        self.prepared()
            .is_some_and(|prepared| prepared.shown.is_none_or(|at| now < at + LOOK_FIRST))
    }

    /// The change, ended because another command's card was open.
    pub fn behind_another(mut self) -> Step {
        if let Some(prepared) = self.prepared_mut() {
            prepared.ended = Some(Ended::AnotherCard);
        }
        self
    }
}

/// How long the card of a change takes no answer, a click neither: it comes seconds after it was asked
/// for, and the click may be meant for what was there before. As long as for an Enter on any card.
const LOOK_FIRST: Duration = hyperme_platform::card_keys::LOOK_FIRST;

/// A click came before its card takes an answer.
#[derive(Debug)]
pub struct TooSoon;

/// The step that the main answer to the card `serial` takes, if it holds one. Too soon it takes nothing:
/// the change and its card stay, and the half second starts again (spec 922, AC-24).
pub fn answered(
    command: &mut crate::pill::CommandSlot<Step>,
    serial: u64,
    now: std::time::Instant,
) -> Result<Option<Step>, TooSoon> {
    if let Some(step) = command.step_for_mut(serial)
        && step.too_soon(now)
    {
        step.shows(now);
        // Its keys are not taken after this either.
        if let Some(prepared) = step.prepared_mut() {
            prepared.since.keys = None;
        }
        return Err(TooSoon);
    }
    Ok(command.take_for(serial))
}

/// The words, when no History entry keeps them: then a card offers Paste as text (R-20, R-21).
/// A button's command (Draft on a mail, spec 381) has no words to paste.
pub(crate) fn unkept(said: Option<&Said>) -> Option<Said> {
    said.filter(|s| s.dictation.is_none() && !s.words.is_empty())
        .map(|s| Said {
            again: None,
            ..s.clone()
        })
}

/// Whether no History entry keeps `said`'s words, so its card offers Paste as text.
pub(crate) fn words_unkept(said: &Said) -> bool {
    unkept(Some(said)).is_some()
}

/// A command being worked out: if the engine drops it before it is decided (Esc on the pill,
/// or the engine's backstop), it still ends, dropped, in one command log row (review of PR
/// 365). Disarmed once the command has ended or gone on another way.
struct Pending {
    said: Said,
    started: std::time::Instant,
    on_drop: Option<OnDrop>,
}

/// What a dropped command does with what was said: ends it, as dropped (Esc) or took too long
/// (the engine's backstop).
type OnDrop = Box<dyn FnOnce(&Said, End) + Send>;

impl Pending {
    fn new(said: Said, on_drop: impl FnOnce(&Said, End) + Send + 'static) -> Pending {
        Pending {
            said,
            started: std::time::Instant::now(),
            on_drop: Some(Box::new(on_drop)),
        }
    }

    /// How a drop now ends the command: the engine drops it at its backstop with "Took too
    /// long" on the pill, so a drop that late says took too long; earlier, it was Esc.
    fn end_if_dropped(&self) -> End {
        if self.started.elapsed() >= hyperme_core::commands::questions::BACKSTOP {
            End::TooLong
        } else {
            End::Dropped
        }
    }

    fn disarm(&mut self) {
        self.on_drop = None;
    }
}

impl Drop for Pending {
    fn drop(&mut self) {
        let end = self.end_if_dropped();
        if let Some(on_drop) = self.on_drop.take() {
            on_drop(&self.said, end);
        }
    }
}

async fn run<H: CommandHost>(host: H, command: Command) -> Ran {
    let dropped = host.clone();
    let mut pending = Pending::new(Said::of(&command), move |said, end| {
        dropped.ended(end, said);
    });
    let mut result = work_out(&host, &command, &mut pending.said).await;
    pending.disarm();
    // Spec 922 R-2a: a question that comes to no command is asked in Chat, never shown as an
    // error or as not understood.
    if command.question && matches!(result, Ok(None) | Err(Handed::Failed(_))) {
        result = Err(Handed::Question);
    }
    let said = &pending.said;
    match spoken(result, &command, said, needs_model(&host)) {
        Ok((step, card)) => {
            // A notice ("no task matches") is the end of the command.
            if matches!(step, Step::Notice(_)) {
                host.ended(End::Failed, said);
            }
            host.set_command(step, card);
            Ran::Taken
        }
        Err(Handed::Question) => Ran::Question,
        Err(Handed::WorkItOut) => Ran::WorkItOut,
        // Its message is the pill's reason (issue 868: "Commands have no key: …").
        Err(Handed::Failed(message)) => {
            let end = if message == TOO_LONG {
                End::TooLong
            } else {
                End::Failed
            };
            host.ended(end, said);
            Ran::Failed(message)
        }
    }
}

/// Text was selected and the words may mean it, but do not say so (#1567): it was not sent.
const SELECTION_LEFT_OUT: &str = "Selected text not used. To use it, say \u{201c}this text\u{201d}";

/// The day of a to-do is the model's, from words beside those it gave (spec 27, R-11).
const WORKED_OUT: &str = "Hyper worked out this day. Check it.";

/// Says on the command's first card that its day is the model's, or that the selected text was left
/// out. A card with a quiet line of its own keeps it; the command's steps say it in every case.
fn say_left_out(card: &mut CommandView, said: &Said) {
    if card.note.is_none() && said.steps.iter().any(|s| s == WORKED_OUT) {
        card.note = Some(WORKED_OUT.to_owned());
    }
    if card.note.is_none() && left_out(said) {
        card.note = Some(SELECTION_LEFT_OUT.to_owned());
    }
}

/// Whether the words may mean the selected text and it was not sent (#1567).
fn left_out(said: &Said) -> bool {
    said.steps.iter().any(|s| s == SELECTION_LEFT_OUT)
}

/// The third button of a card whose command left the selected text out (#1567).
const INCLUDE_SELECTION: &str = "Include the selected text";

/// What was said, on the cards that may offer the selected text: a ticket's or an event's preview
/// and "Didn't understand". Nothing was created yet on them, so running again never makes two.
fn may_offer_text(step: &mut Step) -> Option<&mut Said> {
    match step {
        Step::Ticket { said, .. }
        | Step::Unclear { said, .. }
        | Step::Event {
            step: crate::event_card::Step::Card(_),
            said: Some(said),
        } => Some(said),
        _ => None,
    }
}

/// Offers to run `command` again with the selected text it left out, by the user's own key.
pub(crate) fn offer_text(step: &mut Step, card: &mut CommandView, command: &Command) {
    if command.left_out.is_some()
        && let Some(said) = may_offer_text(step)
    {
        said.again = Some(Box::new(command.clone()));
        card.third = Some(INCLUDE_SELECTION.to_owned());
    }
}

/// The step without the selected text its card held: any other answer lets go of it.
fn without_text(mut step: Step) -> Step {
    if let Some(said) = may_offer_text(&mut step) {
        said.again = None;
    }
    step
}

/// Lets go of the selected text a held step has, once another card is over its own: no key reaches
/// it any more, and the step may stay held until that card has its result ("Writing a draft…").
pub(crate) fn forget_text(step: &mut Step) {
    if let Some(said) = may_offer_text(step) {
        said.again = None;
    }
    if let Step::Unclear { command, .. } = step {
        command.left_out = None;
    }
}

/// The command `step`'s card offers to run again, now with the selected text, and what was said;
/// the step back when it offers none.
fn with_text(mut step: Step) -> Result<(Command, Said), Box<Step>> {
    let again = may_offer_text(&mut step).and_then(|said| said.again.take());
    match (again, step.said().cloned()) {
        (Some(command), Some(mut said)) => {
            said.steps.retain(|s| s != SELECTION_LEFT_OUT);
            said.steps
                .push("Selected text included, by your key".to_owned());
            Ok((command.with_left_out(), said))
        }
        _ => Err(Box::new(step)),
    }
}

/// What a spoken command's answer comes to: its card, or the "didn't understand" card when the
/// router found no command in it (R-23 as amended 5 December 2026: words routed by the name or
/// the command key are never pasted on their own). Typed text and a Retry from the Commands page
/// are not routed by the name or the key, and keep their own way (`typed_route`, `for_retry`).
fn spoken(
    found: Result<Option<(Step, Option<CommandView>)>, Handed>,
    command: &Command,
    said: &Said,
    needs_model: bool,
) -> Result<(Step, Option<CommandView>), Handed> {
    match found? {
        Some((mut step, mut card)) => {
            if let Some(card) = card.as_mut() {
                say_left_out(card, said);
                offer_text(&mut step, card, command);
            }
            Ok((step, card))
        }
        None => {
            let (mut step, mut card) = unclear(command.clone(), said.clone(), needs_model);
            offer_text(&mut step, &mut card, command);
            // Its quiet line holds the words, so this one goes above it.
            if left_out(said) {
                card.lines.push(SELECTION_LEFT_OUT.to_owned());
            }
            Ok((step, Some(card)))
        }
    }
}

/// Retry on a Commands page row (#231, AC-6): the words said, worked out again, and always
/// behind the card's ↵: a change that would save at once shows the best-guess card instead,
/// and offline nothing is saved. The new attempt is a command of its own, with its own row.
/// `of` is the row retried; `ticket` says it was a ticket or an event, which may exist already.
pub async fn retry(app: &AppHandle, words: String, of: i64, ticket: bool) -> Result<(), String> {
    match crate::numbered::number() {
        108 => Ok(()),
        _ => {
            let command = Command {
                text: words.clone(),
                words,
                dictation: None,
                app: None,
                selection: None,
                left_out: None,
                trace_key: None,
                question: false,
            };
            let mut said = Said::of(&command);
            // HyperMe's own Home is in front: Paste as text copies instead of pasting into it.
            said.pid = None;
            said.retry_of = Some(of);
            said.steps.push("Retried from the Commands page".to_owned());
            let found = match work_out(app, &command, &mut said).await {
                Ok(found) => found,
                Err(Handed::Question) => {
                    return Err("That reads as a question: ask it in Chat".into());
                }
                Err(Handed::WorkItOut) => return Err(ASK_AGAIN.into()),
                Err(Handed::Failed(message)) => {
                    let end = if message == TOO_LONG {
                        End::TooLong
                    } else {
                        End::Failed
                    };
                    ended(app, end, &said, None);
                    return Err(message);
                }
            };
            let open = match &found {
                Some((Step::Apply { .. }, _)) => {
                    let store = crate::tasks::task_store(app)?;
                    store.open().await.unwrap_or_default()
                }
                _ => Vec::new(),
            };
            match for_retry(found, &open, ticket) {
                Retried::Card(card) => {
                    let (step, card) = *card;
                    crate::runtime::show_command_card(app, step, card);
                    Ok(())
                }
                Retried::Ended(end, why) => {
                    ended(app, end, &said, None);
                    Err(why)
                }
                Retried::Nothing(why) => Err(why),
            }
        }
    }
}

/// What text typed in the quick sheet's ask box comes to (spec 391, R-23).
pub enum Typed {
    /// A command: its step and first card, shown from the sheet with its usual preview.
    Card(Box<Step>, Option<Box<CommandView>>),
    /// A question, or words that are no command: asked in Chat.
    Chat,
    /// A request for the agent (spec 922, R-2).
    WorkItOut,
    /// The router failed; the message says why (the provider, the deadline).
    Failed(String),
}

/// What the router's answer for typed text means for the ask box.
fn typed_route(found: Result<Option<(Step, Option<CommandView>)>, Handed>) -> Typed {
    match found {
        Ok(Some((step, card))) => Typed::Card(Box::new(step), card.map(Box::new)),
        Ok(None) | Err(Handed::Question) => Typed::Chat,
        Err(Handed::WorkItOut) => Typed::WorkItOut,
        Err(Handed::Failed(message)) => Typed::Failed(message),
    }
}

/// Typed text as a command said after the name: no dictation, so no History entry and no
/// dictation trace (its trace is a `typed_command` of its own, #617).
pub(crate) fn typed_command(text: &str) -> Command {
    Command {
        text: text.to_owned(),
        words: text.to_owned(),
        dictation: None,
        app: None,
        selection: None,
        left_out: None,
        trace_key: None,
        question: false,
    }
}

/// Text typed in the ask box, worked out through the router as if said after the name (R-23).
/// A notice is the end of its command, with its row, as for a voice command; a router that
/// failed or ran past the deadline leaves no row, since the box asks Chat instead (issue 722).
/// Nothing is written here.
pub async fn typed<H: CommandHost>(host: &H, text: &str) -> Typed {
    typed_from(host, text, None, TypedIn::Sheet).await
}

/// [`typed`], from a mail thread in Chat when `in_mail` is given (spec 381 R-23b): the router
/// gets the follow-up's words alone, and may route them to `draft_reply`.
pub async fn typed_in(
    app: &AppHandle,
    text: &str,
    in_mail: Option<&crate::mail_summary::InMail>,
) -> Typed {
    let place = if in_mail.is_some() {
        TypedIn::MailThread
    } else {
        TypedIn::Sheet
    };
    typed_from(app, text, in_mail, place).await
}

/// [`typed`], from a Chat thread not tied to a mail (issue 644): the router is offered only the
/// mail command and the tools that leave the words a question (AC-3).
pub async fn typed_mail(app: &AppHandle, text: &str) -> Typed {
    typed_from(app, text, None, TypedIn::Chat).await
}

/// Where text was typed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TypedIn {
    /// The quick sheet's ask box.
    Sheet,
    /// A mail thread's follow-up in Chat.
    MailThread,
    /// A Chat thread not tied to a mail (issue 644).
    Chat,
}

/// What the caller does with typed text whose router failed or ran past the deadline.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fallback {
    /// Asks the words in Chat.
    Chat,
    /// Shows the failure.
    Error,
}

impl TypedIn {
    /// The step the command's log shows first.
    fn label(self) -> &'static str {
        match self {
            TypedIn::Sheet => "Typed in the quick sheet",
            TypedIn::MailThread => "Typed in a mail chat",
            TypedIn::Chat => "Typed in Chat",
        }
    }

    /// Typed in Chat (issue 644) or in the quick sheet (issue 722), a failed router leaves the
    /// words to Chat; a mail thread's follow-up shows the failure.
    fn fallback(self) -> Fallback {
        match self {
            TypedIn::Sheet | TypedIn::Chat => Fallback::Chat,
            TypedIn::MailThread => Fallback::Error,
        }
    }
}

async fn typed_from<H: CommandHost>(
    host: &H,
    text: &str,
    in_mail: Option<&crate::mail_summary::InMail>,
    place: TypedIn,
) -> Typed {
    // Typed in Chat, the router is offered only the mail command (issue 644).
    let mail_only = place == TypedIn::Chat;
    let command = typed_command(text);
    let mut said = Said::of(&command);
    // HyperMe's own sheet has the keyboard: Paste as text copies instead of pasting into the
    // app behind it.
    said.pid = None;
    said.steps.push(place.label().to_owned());
    // #617: typed text has no dictation, so its stages run in a trace of their own.
    let root = hyperme_core::trace::typed_command();
    let found = {
        use tracing::Instrument;
        work_out_in(host, &command, &mut said, in_mail, mail_only)
            .instrument(root.clone())
            .await
    };
    let config = host.config().ok();
    let (typed, end, outcome, error_kind) =
        typed_outcome(config.as_deref(), place, found, &mut said, text);
    root.record("outcome", outcome);
    if let Some(kind) = error_kind {
        root.record("error_kind", kind);
    }
    drop(root);
    if let Some(end) = end {
        host.ended(end, &said);
    }
    typed
}

/// What the router's answer for `text` typed in `place` comes to (issue 868): what the caller
/// gets, how its command ends here if it does, and its trace's outcome and error kind. A
/// failure that is [`not_done`] (the words name an action by `config`'s keywords) adds why to
/// `said`'s steps and becomes the card that says so ([`for_box`]).
fn typed_outcome(
    config: Option<&hyperme_core::config::Config>,
    place: TypedIn,
    found: Result<Option<(Step, Option<CommandView>)>, Handed>,
    said: &mut Said,
    text: &str,
) -> (Typed, Option<End>, &'static str, Option<&'static str>) {
    let typed = typed_route(found);
    let not_done = not_done(place, &typed, || acts_in(config, text));
    let (end, outcome, error_kind) = typed_end(&typed, place.fallback(), not_done);
    if let (true, Typed::Failed(message)) = (not_done, &typed) {
        said.steps.push(format!("{NOT_DONE}: {message}"));
    }
    (for_box(typed, not_done, said), end, outcome, error_kind)
}

/// Whether typed text whose router failed says so on a card instead of going to Chat (issue
/// 868): typed after the name in the quick sheet, on words that name an action (`acts`, asked
/// only then), since Chat cannot do it and may say it did. A question, or text typed in Chat
/// or a mail thread, keeps its way (issue 722, issue 644).
fn not_done(place: TypedIn, typed: &Typed, acts: impl FnOnce() -> bool) -> bool {
    place == TypedIn::Sheet && matches!(typed, Typed::Failed(_)) && acts()
}

/// Whether `text` names an action by `config`'s keywords (issue 868). No config (one that
/// cannot be read) counts as one, so a failure is never handed to Chat as a question by mistake.
fn acts_in(config: Option<&hyperme_core::config::Config>, text: &str) -> bool {
    config.is_none_or(|config| {
        KeywordTable::new(&config.commands.keywords)
            .acts_said(&ToolRegistry::built_in().with_mail(), text)
    })
}

/// What the box gets: a failed router that is [`not_done`] becomes the card that says nothing
/// was done and why (the model's missing key and where to set it, the deadline), with Paste as
/// text; anything else as it came.
fn for_box(typed: Typed, not_done: bool, said: &Said) -> Typed {
    match typed {
        Typed::Failed(message) if not_done => {
            let (title, line) = reason_card(&message);
            // #1086 (the owner, "Sí, con botón", twice): the reasons that name a place in
            // Settings open it: the key box, or Advanced at the Voice commands model, which
            // shows even with "Show advanced" off.
            let (step, card) = match (title, line) {
                NO_KEY => fix_for(Some(said), title, line, "commands"),
                NOT_SET_UP => fix_for(Some(said), title, line, "advanced"),
                _ => notice_for(Some(said), title, line),
            };
            Typed::Card(Box::new(step), Some(Box::new(card)))
        }
        other => other,
    }
}

/// How typed text's command ends here, if it does (a notice or a failure), with its trace's
/// outcome and error kind (#617): a card or Chat ends later, elsewhere. Where Chat answers the
/// words instead ([`Fallback::Chat`]: typed in Chat, issue 644, or in the quick sheet, issue
/// 722), a router failure is no command's end: it leaves no row, and its trace keeps the kind.
fn typed_end(
    typed: &Typed,
    fallback: Fallback,
    not_done: bool,
) -> (Option<End>, &'static str, Option<&'static str>) {
    match typed {
        Typed::Failed(message) if fallback == Fallback::Chat && !not_done => (
            None,
            "chat",
            Some(if message == TOO_LONG {
                "deadline"
            } else {
                "router"
            }),
        ),
        Typed::Card(step, _) if matches!(**step, Step::Notice(_) | Step::Fix { .. }) => {
            (Some(End::Failed), "failed", None)
        }
        Typed::Card(..) => (None, "card", None),
        Typed::Chat => (None, "chat", None),
        Typed::WorkItOut => (None, "agent", None),
        Typed::Failed(message) if message == TOO_LONG => {
            (Some(End::TooLong), "failed", Some("deadline"))
        }
        // Issue 868: shown as not done, with its row, from the box.
        Typed::Failed(_) if not_done => (Some(End::Failed), "failed", Some("router")),
        Typed::Failed(_) => (Some(End::Failed), "failed", None),
    }
}

/// What a Retry shows.
enum Retried {
    /// A card that waits for ↵ (or a pick) before anything is written.
    Card(Box<(Step, CommandView)>),
    /// The retry ended at once, with its row.
    Ended(End, String),
    /// Nothing to retry as a command (a question, plain words): no row.
    Nothing(String),
}

/// A retry's card, always behind ↵ (#231, AC-6): a change that would save at once shows the
/// best-guess card; offline nothing is saved; a ticket says it may exist already, since the
/// first attempt may have made it before it failed (review of PR 365), and so does an event
/// (spec 232 R-30). `ticket`: the row retried was a ticket or an event.
fn for_retry(found: Option<(Step, Option<CommandView>)>, open: &[Task], ticket: bool) -> Retried {
    match found {
        None => Retried::Nothing("That does not read as a command".into()),
        Some((Step::Apply { plan, said, .. }, _)) => {
            let mut card = confirm_card(&plan, open);
            say_left_out(&mut card, &said);
            Retried::Card(Box::new((Step::Confirm { plan, said }, card)))
        }
        Some((Step::Offline { .. }, _)) => Retried::Ended(
            End::Failed,
            "Offline: nothing was saved; try again when you are online".into(),
        ),
        Some((
            Step::Remember {
                step: crate::remember_card::Step::Tell(told),
                said,
            },
            _,
        )) => Retried::Card(Box::new(crate::remember_card::check(told, said))),
        Some((Step::Notice(_), card)) => Retried::Ended(
            End::Failed,
            card.and_then(|c| c.lines.first().cloned())
                .unwrap_or_else(|| "Nothing was done".into()),
        ),
        Some((
            Step::Event {
                step: crate::event_card::Step::Offline,
                ..
            },
            _,
        )) => Retried::Ended(End::Failed, crate::event_card::NO_CONNECTION.into()),
        Some((
            step @ Step::Event {
                step: crate::event_card::Step::Card(_),
                ..
            },
            Some(card),
        )) if ticket => Retried::Card(Box::new((step, crate::event_card::retried(card)))),
        Some((step @ Step::Ticket { .. }, Some(mut card))) if ticket => {
            card.lines.insert(
                0,
                "This ticket may already exist: check the repository first".into(),
            );
            Retried::Card(Box::new((step, card)))
        }
        Some((step, Some(card))) => Retried::Card(Box::new((step, card))),
        Some((_, None)) => Retried::Nothing("Nothing to show".into()),
    }
}

const TOO_LONG: &str = "Took too long";

/// Why commands cannot run before the providers are built (no speech or cleanup key yet).
pub const NO_PROVIDERS: &str = "Commands need the speech and cleanup keys; add them in Settings";

/// Why commands cannot run: the card's title and line, as the ticket refusals put them (the
/// problem, then where to fix it; #748), each short enough for a card's one unwrapped line.
const NO_KEY: (&str, &str) = (
    "Commands have no key",
    "Add one in Settings → AI models → Voice commands",
);
const NOT_SET_UP: (&str, &str) = (
    "Commands could not start",
    "Check Settings → Advanced → Voice commands model",
);

/// A reason as one line, for the pill of a dictated command: "Commands have no key: add one in
/// Settings → AI models → Voice commands", where the key box of the provider in use stays
/// (#1086's default); the model is set in Advanced (spec 1037, R-10).
fn one_line((title, line): (&str, &str)) -> String {
    let mut chars = line.chars();
    let first = chars.next().map(|c| c.to_lowercase().collect::<String>());
    format!("{title}: {}{}", first.unwrap_or_default(), chars.as_str())
}

/// Why the models for commands could not be built, by the error's kind alone (its message may
/// name the provider's account), as the pill and the card say it (issue 868): its key missing,
/// or anything else that kept it from being set up.
pub fn no_commands_model(kind: ErrorKind) -> String {
    match kind {
        ErrorKind::Auth => one_line(NO_KEY),
        _ => one_line(NOT_SET_UP),
    }
}

/// The card's title and line for a typed command that failed with `message`: a reason of
/// [`no_commands_model`] as its own title and line, the deadline as "Took too long", the
/// providers not built yet as theirs, and any other failure (a provider's own words, which may
/// be long or name its account) as a fixed line: the words are in the command's steps on the
/// Commands page (review B of PR 872). Each line fits a card's one unwrapped line.
fn reason_card(message: &str) -> (&'static str, &'static str) {
    if let Some((title, line)) = [NO_KEY, NOT_SET_UP]
        .into_iter()
        .find(|&reason| one_line(reason) == message)
    {
        return (title, line);
    }
    match message {
        TOO_LONG => (NOT_DONE, TOO_LONG),
        NO_PROVIDERS => NO_PROVIDERS_CARD,
        _ => (NOT_DONE, ELSEWHERE),
    }
}

/// [`NO_PROVIDERS`] on a card.
const NO_PROVIDERS_CARD: (&str, &str) =
    ("No AI model has a key", "Add one in Settings → AI models");

/// The line of a "Not done" card for a failure whose own words stay in its steps.
const ELSEWHERE: &str = "See why on the Commands page in Home";

/// The title of the card a typed command that could not run shows (issue 868).
const NOT_DONE: &str = "Not done";

/// How a command's fields were read, for its steps: by the fallback when it answered, after a
/// failure or standing in for a Commands model that could not be built (`stand_in`, issue 868);
/// by the cleanup model after a joined call failed with no fallback set (spec 1037, R-5);
/// otherwise by the Commands model, after the keywords when `keyed`.
fn read_by(keyed: bool, by: ReadBy, stand_in: bool) -> &'static str {
    match (by, stand_in, keyed) {
        (ReadBy::Fallback, _, _) | (_, true, _) => "Read by the fallback model",
        (ReadBy::Cleanup, false, _) => "Read by the cleanup model",
        (ReadBy::Commands, false, true) => "Read by its keywords and the Commands model",
        (ReadBy::Commands, false, false) => "Read by the Commands model",
    }
}

/// A question for the agent on a card that only retries a command (spec 922).
const ASK_AGAIN: &str = "That is a question for Hyper: ask it again";

pub(crate) enum Handed {
    Question,
    /// The Commands model called `work_it_out` (spec 922, R-2).
    WorkItOut,
    Failed(String),
}

impl From<String> for Handed {
    fn from(message: String) -> Self {
        Handed::Failed(message)
    }
}

/// What a command comes to: its step and first card, `None` to paste it as a dictation.
type Found = Result<Option<(Step, Option<CommandView>)>, Handed>;

/// What the router reads from the app and does through it (issue 868, verifier of PR 872):
/// behind this, a test drives [`work_out_in`], [`typed`] and a dictated command ([`run`]) with
/// a stand-in, so the failure a missing key gives and the reason shown are held by tests.
pub(crate) trait CommandHost: Clone + Send + Sync + 'static {
    type Model: hyperme_core::commands::stages::CommandModel + Send + Sync + 'static;
    type Models: StageModels<Self::Model> + Send + Sync + 'static;
    fn config(&self) -> Result<Arc<hyperme_core::config::Config>, String>;
    /// The models built when the providers were (review of PR 355), or why they could not be.
    fn command_models(&self) -> Result<Arc<Self::Models>, String>;
    /// Blocking reads, off the engine's task: the dictionary's prompt line (`cap` long at most),
    /// the connector presets and the accounts ready for a command.
    fn read_blocking(
        &self,
        config: &hyperme_core::config::Config,
        cap: usize,
    ) -> (
        String,
        Result<hyperme_core::registry::Registry, String>,
        hyperme_core::config::Connectors,
    );
    fn day_rules(&self, config: &hyperme_core::config::Config) -> hyperme_core::tasks::DayRules;
    /// The mail thread of the answer card on screen (spec 381 R-23).
    fn in_mail(&self) -> Option<crate::mail_summary::InMail>;
    /// #476: opens the similar-search session for a ticket.
    fn warm_search(&self, words: String);
    /// Plans what the router understood, with the stores and connectors it needs.
    fn act<'a>(&'a self, acting: Acting<'a>) -> impl Future<Output = Found> + Send + 'a;
    /// Ends a command with its row.
    fn ended(&self, end: End, said: &Said);
    /// Shows a dictated command's card.
    fn set_command(&self, step: Step, card: Option<CommandView>);
}

/// The models of stages 2 and 3, with the fallback.
pub(crate) trait StageModels<M> {
    fn classifier(&self) -> &M;
    fn fields(&self) -> &M;
    fn fallback(&self) -> Option<&M>;
    /// `fields` stands in for a Commands model that could not be built (issue 868).
    fn fields_by_fallback(&self) -> bool;
    /// The joined call, for a measured Commands model (spec 1037, R-24).
    fn joined(&self) -> Option<Joined<'_, M>>;
}

impl StageModels<hyperme_providers::commands::StageModel>
    for hyperme_providers::any::CommandModels
{
    fn classifier(&self) -> &hyperme_providers::commands::StageModel {
        &self.classifier
    }
    fn fields(&self) -> &hyperme_providers::commands::StageModel {
        &self.fields
    }
    fn fallback(&self) -> Option<&hyperme_providers::commands::StageModel> {
        self.fallback.as_ref()
    }
    fn fields_by_fallback(&self) -> bool {
        self.fields_by_fallback
    }
    fn joined(&self) -> Option<Joined<'_, hyperme_providers::commands::StageModel>> {
        hyperme_providers::any::CommandModels::joined(self)
    }
}

/// What the router understood, to plan through the app ([`CommandHost::act`]).
pub(crate) struct Acting<'a> {
    pub act: Act<'a>,
    pub said: &'a mut Said,
    pub command: &'a Command,
    pub config: &'a hyperme_core::config::Config,
    pub connectors: &'a hyperme_core::registry::Registry,
    pub ready: &'a hyperme_core::config::Connectors,
    pub in_mail: Option<&'a crate::mail_summary::InMail>,
    pub now_ms: i64,
    pub today: time::Date,
}

pub(crate) enum Act<'a> {
    /// R-22: offline, a task command saves the words.
    OfflineTask,
    /// A tool call, read as [`Said::called`] says.
    Call {
        call: hyperme_core::commands::tools::ValidCall<'a>,
        dates: Vec<hyperme_core::commands::dates::CheckedDate>,
        sure: bool,
    },
}

impl CommandHost for AppHandle {
    type Model = hyperme_providers::commands::StageModel;
    type Models = hyperme_providers::any::CommandModels;
    fn config(&self) -> Result<Arc<hyperme_core::config::Config>, String> {
        crate::runtime::config(self)
            .map(crate::remember_card::with_keywords)
            .map_err(|e| e.to_string())
    }
    fn command_models(&self) -> Result<Arc<Self::Models>, String> {
        crate::runtime::command_models(self)
    }
    fn read_blocking(
        &self,
        config: &hyperme_core::config::Config,
        cap: usize,
    ) -> (
        String,
        Result<hyperme_core::registry::Registry, String>,
        hyperme_core::config::Connectors,
    ) {
        (
            crate::dictionary::current(self).prompt_line(cap),
            crate::tasks::connector_registry(self),
            ready_connectors(self, config),
        )
    }
    fn day_rules(&self, config: &hyperme_core::config::Config) -> hyperme_core::tasks::DayRules {
        crate::tasks::command_rules(self, config)
    }
    fn in_mail(&self) -> Option<crate::mail_summary::InMail> {
        crate::mail_summary::open_in_mail(self)
    }
    fn warm_search(&self, words: String) {
        crate::tasks::warm_search(self, words);
    }
    fn act<'a>(&'a self, acting: Acting<'a>) -> impl Future<Output = Found> + Send + 'a {
        act_on(self, acting)
    }
    fn ended(&self, end: End, said: &Said) {
        ended(self, end, said, None);
    }
    fn set_command(&self, step: Step, card: Option<CommandView>) {
        crate::runtime::set_command(self, step, card);
    }
}

/// What `command` is: the step and its first card, `None` to paste it as a dictation. It only
/// decides; nothing is written here (review of PR 355).
/// `said` gathers what the command log keeps of it as it is understood.
async fn work_out<H: CommandHost>(host: &H, command: &Command, said: &mut Said) -> Found {
    // Spec 381 R-23: a follow-up spoken while a mail thread's answer card is open.
    let in_mail = host.in_mail();
    work_out_in(host, command, said, in_mail.as_ref(), false).await
}

/// [`work_out`], in the mail thread `in_mail` when given (spec 381 R-23, R-23b); `mail_only`:
/// typed in Chat, offered only the mail command (issue 644, AC-3).
async fn work_out_in<H: CommandHost>(
    host: &H,
    command: &Command,
    said: &mut Said,
    in_mail: Option<&crate::mail_summary::InMail>,
    mail_only: bool,
) -> Found {
    use hyperme_core::schedule::Zone;
    use hyperme_core::scheduler::Clock;

    let config = host.config()?;
    // Built once per provider change, on the cleanup host (review of PR 355): no keychain read
    // and no new connection here. Why they could not be built is the command's failure (issue
    // 868: "Commands have no key: …").
    let models = host.command_models()?;
    // The dictionary store and the presets are read off the engine's task.
    let cap = config.dictation.dictionary_prompt_cap as usize;
    let (dictionary, connectors, ready) = {
        let host = host.clone();
        let config = config.clone();
        tokio::task::spawn_blocking(move || host.read_blocking(&config, cap))
            .await
            .map_err(|e| e.to_string())?
    };
    let connectors = connectors?;
    let registry = command_tools(&connectors, &config, &ready, in_mail, &command.text);
    let registry = if mail_only {
        crate::mail_summary::mail_only(registry)
    } else {
        registry
    };
    let table = KeywordTable::new(&config.commands.keywords);
    let now = AppClock.now();
    let local = now.to_offset(AppClock.offset_at(now));
    let context = Context {
        now: time::PrimitiveDateTime::new(local.date(), local.time()),
        // Spec 92, Day start: at 00:25 "tomorrow" is the date the clock already shows.
        rules: host.day_rules(&config),
        time_zone: hyperme_platform::presence::zone_name(),
        app: command.app.clone(),
        dictionary,
        selection: command.selection.clone(),
    };
    let stages = Stages {
        registry: &registry,
        table: &table,
        classifier: models.classifier(),
        fields: models.fields(),
        fallback: models.fallback(),
        joined: models.joined(),
        deadline: Duration::from_millis(config.commands.deadline_ms),
    };
    let row = match table.stage1(&registry, &command.text) {
        Stage1::Hit { command, .. } => Some(command),
        Stage1::Miss { .. } => None,
    };
    let tasks_row = row.as_deref() == Some("tasks");
    // Something to do needs no model to know it (spec 12, R-132), where a task may be added at all.
    let sure_to_do = registry.get("add_tasks").is_some()
        && crate::remember_card::is_sure_to_do(&command.text, context.today());
    let now_ms = (now - time::UtcDateTime::UNIX_EPOCH).whole_milliseconds() as i64;
    let today = context.today();
    // #476 (owner, 4 December 2026): once the router is sure the words are a ticket, the
    // similar-search session of the one account it most likely goes to opens while stage 3
    // fills it in, so the search beside its card costs one request. No words are sent. The
    // router calls `noted` once.
    let noted = |noted: Noted<'_>| {
        if warms_search(noted) {
            host.warm_search(command.text.clone());
        }
    };
    let act = match stages
        .understand_noting(&command.text, &context, &noted)
        .await
    {
        Understood::Paste => {
            said.steps
                .push("Read as dictation, not a command".to_owned());
            return Ok(None);
        }
        Understood::Refused(_) => {
            said.steps
                .push("The Commands model's answer was refused".to_owned());
            return Ok(None);
        }
        Understood::TooLong => return Err(Handed::Failed(TOO_LONG.to_owned())),
        // R-22: offline, a task command still saves the words, to check the date.
        Understood::Failed(error)
            if error.kind == ErrorKind::Network && (tasks_row || sure_to_do) =>
        {
            Act::OfflineTask
        }
        // Spec 232 R-31: offline, an event command saves nothing to send later.
        Understood::Failed(error)
            if error.kind == ErrorKind::Network && row.as_deref() == Some("event") =>
        {
            said.tool = CREATE_EVENT.to_owned();
            said.label = label_of(CREATE_EVENT);
            said.steps
                .push("Offline: the event was not added".to_owned());
            let (step, card) = crate::event_card::offline(said.clone());
            return Ok(Some((step, Some(card))));
        }
        Understood::Failed(error) => return Err(Handed::Failed(error.message)),
        Understood::Call {
            call,
            dates,
            sure,
            read_by: by,
        } => {
            // Issue 868: the fallback may stand in for a Commands model with no key.
            let how = read_by(tasks_row || sure, by, models.fields_by_fallback());
            *said = said.clone().called(&call, how);
            if matches!(call.tool.name.as_str(), "answer" | "today") {
                return Err(Handed::Question);
            }
            if call.tool.name == WORK_IT_OUT {
                return Err(Handed::WorkItOut);
            }
            Act::Call { call, dates, sure }
        }
    };
    host.act(Acting {
        act,
        said,
        command,
        config: &config,
        connectors: &connectors,
        ready: &ready,
        in_mail,
        now_ms,
        today,
    })
    .await
}

/// [`CommandHost::act`] for the app: the stores, the connectors and the mail behind a call.
async fn act_on(app: &AppHandle, acting: Acting<'_>) -> Found {
    let Acting {
        act,
        said,
        command,
        config,
        connectors,
        ready,
        in_mail,
        now_ms,
        today,
    } = acting;
    let (call, dates, sure) = match act {
        Act::OfflineTask => {
            crate::tasks::task_store(app)?;
            let task = task_actions::offline(&command.text, now_ms, today);
            said.tool = "add_tasks".to_owned();
            said.label = label_of("add_tasks");
            said.steps
                .push("Offline: saved the words as a task to check the date".to_owned());
            said.field = Some(task.title.clone());
            let said = said.clone();
            return Ok(Some((Step::Offline { task, said }, None)));
        }
        Act::Call { call, dates, sure } => (call, dates, sure),
    };
    let said = said.clone();
    match call.tool.name.as_str() {
        CREATE_TICKET => {
            // Spec 382 R-16b: the last tracker used, read only with two trackers
            // connected, so with GitHub alone the history is never read (R-16a).
            let last = if ticket::routes_by_last_used(connectors, ready) {
                let app = app.clone();
                tokio::task::spawn_blocking(move || {
                    crate::runtime::with_history(&app, |h| h.last_ticket_account(CREATE_TICKET))
                        .ok()
                        .flatten()
                })
                .await
                .ok()
                .flatten()
            } else {
                None
            };
            // #748: a tracker named in the words that cannot take the ticket is said
            // on the card, never planned; a tracker or team counts as named only when
            // the words hold it.
            match ticket::plan_said(
                &call.arguments,
                connectors,
                &config.connectors,
                ready,
                last.as_deref(),
                &said.text,
            ) {
                Ok(plan) => {
                    let card = ticket_card(&plan, &said);
                    Ok(Some((Step::Ticket { plan, said }, Some(card))))
                }
                Err(why) => {
                    let (title, line) = why.card();
                    let (step, card) = notice_for(Some(&said), &title, &line);
                    Ok(Some((step, Some(card))))
                }
            }
        }
        CREATE_EVENT => {
            let (step, card) = crate::event_card::planned(
                app,
                call.arguments.clone(),
                said,
                connectors.clone(),
                config.connectors.clone(),
                crate::tasks::command_rules(app, config),
            )
            .await;
            Ok(Some((step, Some(card))))
        }
        hyperme_core::knowledge::remember::NAME => Ok(crate::remember_card::understood(
            &call.arguments,
            said,
            today,
            sure,
        )),
        "add_tasks" | "update_task" | "finish_task" => {
            let store = crate::tasks::task_store(app)?;
            // Synchronous SQLite: off the engine's task (review of PR 355).
            let open = tokio::task::spawn_blocking(move || store.open_now())
                .await
                .map_err(|e| e.to_string())?
                .map_err(|e| e.to_string())?;
            let plan = {
                use hyperme_core::scheduler::Clock;
                let heard = Heard {
                    said: &command.text,
                    now: AppClock.now(),
                    zone: &AppClock,
                    rules: &crate::tasks::command_rules(app, config),
                    it: &crate::tasks::it(app, &open),
                    remember: crate::remember_card::is_remember(&command.text),
                };
                task_actions::plan(&call, &dates, &open, &heard)
            };
            let mut said = said;
            if plan.as_ref().is_ok_and(|plan| plan.worked_out) {
                said.steps.push(WORKED_OUT.to_owned());
            }
            match plan {
                Err(PlanError::NoTask(name)) => {
                    let line = format!("No open task matches \u{201c}{name}\u{201d}");
                    let (step, card) = notice_for(Some(&said), "No task", &line);
                    Ok(Some((step, Some(card))))
                }
                Err(PlanError::TooMany { said: name, count }) => {
                    let line = format!(
                        "{count} open tasks match \u{201c}{name}\u{201d}: say a little more"
                    );
                    let (step, card) = notice_for(Some(&said), "Which task?", &line);
                    Ok(Some((step, Some(card))))
                }
                Err(PlanError::WhichIt) => {
                    let line = "HyperMe does not know which task you mean: say its name";
                    let (step, card) = notice_for(Some(&said), "Which task?", line);
                    Ok(Some((step, Some(card))))
                }
                Err(PlanError::NotATaskTool(_)) => Ok(None),
                Ok(plan) if !plan.questions.is_empty() => {
                    let mut card = choose_card(&plan, &said);
                    say_left_out(&mut card, &said);
                    Ok(Some((Step::Choose { plan, said }, Some(card))))
                }
                Ok(plan) if !sure => {
                    let mut card = confirm_card(&plan, &open);
                    say_left_out(&mut card, &said);
                    Ok(Some((Step::Confirm { plan, said }, Some(card))))
                }
                Ok(plan) => {
                    let lines = describe(&plan.change, &open);
                    let title = done_title(&plan.change);
                    Ok(Some((
                        Step::Apply {
                            plan,
                            said,
                            title,
                            lines,
                        },
                        None,
                    )))
                }
            }
        }
        hyperme_core::mail::summary::SUMMARIZE_MAIL => Ok(Some(
            crate::mail_summary::route(app, &call.arguments, &said).await,
        )),
        hyperme_core::mail::summary::DRAFT_REPLY => {
            Ok(in_mail.map(|m| crate::mail_summary::draft_step(app, m, &said)))
        }
        // Connector tools other than tickets wait for later slices.
        _ => Ok(None),
    }
}

/// The connector accounts a command may use (#748): those whose sign-in the mirror sync found
/// gone ("Sign in again" in Settings) take no ticket. Read from the account status store, never
/// the Keychain; with daily tasks off nothing is marked, as before.
fn ready_connectors(
    app: &AppHandle,
    config: &hyperme_core::config::Config,
) -> hyperme_core::config::Connectors {
    use hyperme_core::health::AccountStatusStore;
    match crate::tasks::task_store(app) {
        Ok(store) => ticket::signed_in(&config.connectors, &|account| {
            store.sign_in_needed(account).unwrap_or(false)
        }),
        Err(_) => config.connectors.clone(),
    }
}

/// The tools offered to the router for `words` (R-27, spec 232 R-24): tickets on the accounts
/// in `ready` (or, with none ready, to be refused on a card when the words say a ticket word:
/// #748, #869), the mail tools (spec 381; a
/// reply draft only in the mail thread `in_mail`), and `create_event` when an account may add
/// events; those switched off in Settings never. With the agent ready, and outside a mail thread,
/// the door to it too (spec 922, R-2, R-6), which `commands::stages` offers only where it may.
fn command_tools(
    connectors: &hyperme_core::registry::Registry,
    config: &hyperme_core::config::Config,
    ready: &hyperme_core::config::Connectors,
    in_mail: Option<&crate::mail_summary::InMail>,
    words: &str,
) -> ToolRegistry {
    let table = KeywordTable::new(&config.commands.keywords);
    let tools = ToolRegistry::built_in()
        .with_tickets_said(
            connectors,
            &config.connectors,
            ready,
            &table.rows_said(words),
        )
        .with_events(connectors, &config.connectors);
    let tools = crate::mail_summary::with_tools(tools.with_remember(), in_mail)
        .without(&config.commands.off);
    if in_mail.is_none() && config.agent().is_some() {
        door::offer(tools)
    } else {
        tools
    }
}

async fn apply(
    store: &SqliteTaskStore,
    plan: Plan,
    now_ms: i64,
    today: time::Date,
    rules: &hyperme_core::tasks::DayRules,
) -> Result<Applied, String> {
    task_actions::apply(plan, store, now_ms, today, &AppClock, rules)
        .await
        .map_err(|e| e.to_string())
}

/// What the command's words were for is done: its History row goes.
pub(crate) fn finished(app: &AppHandle, said: &Said) {
    if let Some(id) = said.dictation {
        let _ = crate::runtime::with_history_mut(app, |h| {
            hyperme_core::traits::History::discard(h, id)
        });
    }
}

/// A command that could not go on: it ends failed, and its card says why (with Paste as text
/// when no History entry keeps the words).
pub(crate) fn failed(app: &impl Ends, said: &Said, title: &str, line: &str) -> (Step, CommandView) {
    let mut said = said.clone();
    said.steps.push(format!("{title}: {line}"));
    if let Some(prepared) = &mut said.agent {
        prepared.ended = Some(Ended::Not(line.to_owned()));
    }
    app.end(End::Failed, &said, None);
    notice_for(Some(&said), title, line)
}

/// Applies `plan` and gives the done card, or says it could not. The words' History row stays
/// until the done card ends (`dropped`), so ⌘Z then Esc never loses them.
async fn save(
    app: &impl TaskWrites,
    plan: Plan,
    said: Said,
    title: String,
    lines: Vec<String>,
    confirmed: bool,
) -> (Step, CommandView) {
    let Ok((store, rules)) = app.tasks() else {
        return failed(app, &said, "Not saved", "Daily tasks are off");
    };
    let (now_ms, today) = now(&rules);
    let finishes = matches!(plan.change, Change::Finish { .. });
    match apply(&store, plan, now_ms, today, &rules).await {
        Ok(applied) => {
            app.today_changed();
            if !finishes {
                app.wrote(&applied.ids);
            }
            let mut said = said;
            said.field = lines.first().cloned();
            said.steps
                .extend(lines.iter().map(|line| format!("{title}: {line}")));
            if let Some(prepared) = &mut said.agent {
                prepared.ended = Some(Ended::Added);
                app.tell(prepared);
            }
            let mut card = done_card(&title, lines);
            if said.tool == "add_tasks" && crate::remember_card::is_remember(&said.text) {
                card = crate::remember_card::to_do_card(card);
            }
            // Saved at once, this is the first card.
            if !confirmed {
                say_left_out(&mut card, &said);
            }
            (
                Step::Done {
                    undo: Some(applied.undo),
                    said,
                    confirmed,
                },
                card,
            )
        }
        Err(why) => failed(app, &said, "Not saved", &why),
    }
}

/// Runs a step that writes before any card (`Step::runs_first`), once the dictation has ended.
pub async fn start(app: &AppHandle, step: Step) -> Option<(Step, CommandView)> {
    match step {
        Step::Apply {
            plan,
            said,
            title,
            lines,
        } => Some(save(app, plan, said, title, lines, false).await),
        Step::Offline { task, said } => Some(save_offline(app, task, said).await),
        Step::Mail { step, said } => crate::mail_summary::start(app, step, said).await,
        Step::Remember { step, said } => crate::remember_card::start(app, step, said).await,
        other => {
            dropped(app, other);
            None
        }
    }
}

/// Saves a task said while offline as it was heard, and gives the done card that asks to check
/// its date, or says it could not.
async fn save_offline(
    app: &impl TaskWrites,
    task: hyperme_core::tasks::NewTask,
    said: Said,
) -> (Step, CommandView) {
    let Ok((store, _)) = app.tasks() else {
        return failed(app, &said, "Not saved", "Daily tasks are off");
    };
    let title = task.title.clone();
    let id = match store.add(task).await {
        Ok(id) => id,
        Err(why) => return failed(app, &said, "Not saved", &why.to_string()),
    };
    app.today_changed();
    app.wrote(&[id]);
    let written = store
        .open()
        .await
        .ok()
        .and_then(|open| open.into_iter().find(|t| t.id == id))
        .map(|task| hyperme_core::tasks::TaskGuard::of(&task))
        .into_iter()
        .collect();
    let mut card = done_card("Saved offline", vec![title, "Check the date".to_owned()]);
    say_left_out(&mut card, &said);
    (
        Step::Done {
            undo: Some(Undo::Remove(written)),
            said,
            confirmed: false,
        },
        card,
    )
}

/// ⌘Z on a done card: undoes the command's task change, and Today follows (an undone add is no
/// longer new). A command that stays done, whatever stopped the undo, lets go of its words' row;
/// a ⌘Z that did not undo keeps the record, so the Commands page can still offer Undo, or Undo
/// anyway (review of PR 365). A change of the agent's has no words to paste: undone, it has ended.
async fn undo_done(
    app: &impl TaskWrites,
    undo: Option<Undo>,
    said: Said,
    confirmed: bool,
) -> (Step, CommandView) {
    let end = if confirmed { End::Confirmed } else { End::Done };
    let stays_done = |said: &Said, line: &str, kept: Option<Undo>| {
        app.finish(said);
        app.end(end, said, kept);
        notice_for(None, "Not undone", line)
    };
    let Some(undo) = undo else {
        return stays_done(&said, "Nothing to undo", None);
    };
    match reverse(app, undo.clone()).await {
        Ok(()) => {
            let mut said = said;
            if let Some(prepared) = &mut said.agent {
                prepared.ended = Some(Ended::Undone);
                app.end(End::Undone, &said, None);
                return notice_for(None, "Undone", said.field.as_deref().unwrap_or_default());
            }
            undone(said)
        }
        Err((why, left)) => stays_done(&said, &why, left.then_some(undo)),
    }
}

/// Undoes a command's task change, and Today follows. Else why not, and whether there is still
/// something to undo.
async fn reverse(app: &impl TaskWrites, undo: Undo) -> Result<(), (String, bool)> {
    let Ok((store, _)) = app.tasks() else {
        return Err(("Daily tasks are off".to_owned(), true));
    };
    match task_actions::undo(undo, &*store).await {
        Ok(()) => {
            app.today_changed();
            Ok(())
        }
        Err(UndoError::EditedSince) => Err(("Edited since: nothing was changed".to_owned(), true)),
        Err(UndoError::NothingLeft) => {
            let why = "Nothing left to undo: nothing was changed";
            Err((why.to_owned(), false))
        }
        Err(UndoError::Store(why)) => Err((why.to_string(), true)),
    }
}

/// [`reverse`], for a to-do that becomes a fact (spec 12, R-136).
pub(crate) async fn take_back(app: &impl TaskWrites, undo: Undo) -> Result<Option<String>, String> {
    let gone = reverse(app, undo).await;
    gone.map(|()| None).map_err(|(why, _)| why)
}

/// A to-do made of a fact, saved, before its card.
pub(crate) struct MadeToDo {
    pub undo: Undo,
    lines: Vec<String>,
    /// [`WORKED_OUT`].
    worked_out: bool,
}

impl MadeToDo {
    pub fn card(self, mut said: Said, confirmed: bool) -> (Step, CommandView) {
        said.field = self.lines.first().cloned();
        said.steps
            .extend(self.lines.iter().map(|line| format!("To-do: {line}")));
        let mut card = crate::remember_card::to_do_card(done_card("", self.lines));
        if self.worked_out {
            said.steps.push(WORKED_OUT.to_owned());
            card.note = Some(WORKED_OUT.to_owned());
        }
        let step = Step::Done {
            undo: Some(self.undo),
            said,
            confirmed,
        };
        (step, card)
    }
}

/// Saves what was said to remember as one to-do in the user's own words, with the day they said and
/// no model (spec 12, R-136). A time that cannot be read asks nothing here: its words are in the
/// title.
pub(crate) async fn add_own_words(app: &impl TaskWrites, said: &Said) -> Result<MadeToDo, String> {
    use hyperme_core::commands::{dates, tools};
    use hyperme_core::schedule::Zone;
    use hyperme_core::scheduler::Clock;

    let (store, rules) = app.tasks().map_err(|_| "Daily tasks are off".to_owned())?;
    let fields = said.fields.as_deref().unwrap_or("null");
    let fields = serde_json::from_str(fields).unwrap_or_default();
    let nothing = || "Nothing to do in it".to_owned();
    let arguments =
        hyperme_core::knowledge::to_do::one_to_do(&said.text, &fields).ok_or_else(nothing)?;
    let registry = ToolRegistry::built_in();
    let call = tools::ToolCall {
        name: "add_tasks".to_owned(),
        arguments,
    };
    let call = tools::validate_call(&registry, &["add_tasks"], &[call]).map_err(|_| nothing())?;
    let now = AppClock.now();
    let local = now.to_offset(AppClock.offset_at(now));
    let local = time::PrimitiveDateTime::new(local.date(), local.time());
    let dates = dates::check_dates(&call.arguments, &said.text, local, &rules);
    let mut plan = {
        let heard = Heard {
            said: &said.text,
            now,
            zone: &AppClock,
            rules: &rules,
            it: &[],
            remember: true,
        };
        task_actions::plan(&call, &dates, &[], &heard).map_err(|_| nothing())?
    };
    plan.questions.clear();
    let worked_out = plan.worked_out;
    let lines = describe(&plan.change, &[]);
    let (now_ms, today) = self::now(&rules);
    let applied = apply(&store, plan, now_ms, today, &rules).await?;
    app.today_changed();
    app.wrote(&applied.ids);
    Ok(MadeToDo {
        undo: applied.undo,
        lines,
        worked_out,
    })
}

/// The card after ⌘Z took a command back: ↵ pastes its words as text (R-15).
pub(crate) fn undone(said: Said) -> (Step, CommandView) {
    let card = CommandView {
        step: CommandStep::Undone,
        main: Some("Paste as text".to_owned()),
        ..done_card("Undone", vec![said.words.clone()])
    };
    (Step::Undone { said }, card)
}

// --- Card answers ------------------------------------------------------------------------------

/// The card's main action: ↵ on a best guess or a ticket, ⌘Z on a done card, ↵ to paste after an
/// undo. Returns the next card, if any. Every way out ends the command through `ended`.
pub async fn main(app: &AppHandle, step: Step) -> Option<(Step, CommandView)> {
    match crate::numbered::number() {
        109 => {
            match without_text(step) {
                // A card can outlive a switch: a tool turned off since it showed does nothing (review of
                // PR 361).
                Step::Confirm { said, .. } | Step::Ticket { said, .. }
                    if switched_off(app, &said.tool) =>
                {
                    Some(failed(
                        app,
                        &said,
                        "Not done",
                        "This tool is off in Settings → AI models → Voice commands",
                    ))
                }
                Step::Remember { step, said } => crate::remember_card::main(app, step, said).await,
                Step::Confirm { said, .. } if true => Some(failed(
                    app,
                    &said,
                    "Nothing was added",
                    "Its chat was deleted",
                )),
                Step::Confirm { plan, said } => {
                    let Ok(store) = crate::tasks::task_store(app) else {
                        return Some(failed(app, &said, "Not saved", "Daily tasks are off"));
                    };
                    let open = store.open().await.unwrap_or_default();
                    let lines = describe(&plan.change, &open);
                    let title = done_title(&plan.change);
                    Some(save(app, plan, said, title, lines, true).await)
                }
                Step::Ticket { plan, said } => {
                    // The write may take up to `WRITE_LIMIT`; the card says so meanwhile.
                    crate::runtime::show_command_notice(app, notice("Creating…", ""));
                    let (next, made) = make_ticket(app, &plan, &said).await;
                    let mut said = said;
                    said.field = Some(plan.preview.title.clone());
                    let end = made.end();
                    match made {
                        Made::Created(link) => {
                            said.steps.push("Created after ↵".to_owned());
                            said.link = link;
                            said.account = Some(plan.preview.account().to_owned());
                            finished(app, &said);
                        }
                        Made::Not(why) => said.steps.push(format!("Not created: {why}")),
                    }
                    ended(app, end, &said, None);
                    Some(next)
                }
                Step::Done {
                    undo,
                    said,
                    confirmed,
                } => Some(undo_done(app, undo, said, confirmed).await),
                Step::Mail { step, said } => crate::mail_draft::main(app, step, said).await,
                Step::Event { step, said } => crate::event_card::main(app, step, said).await,
                Step::PutOff(back) => match crate::tasks::put_back_now(app, back).await {
                    Ok(()) => {
                        crate::tasks::today_moved(app);
                        None
                    }
                    Err(why) => Some(notice_for(None, "Not undone", &why)),
                },
                Step::Unclear { command, said } => {
                    try_again(app, command, said, "Trying again\u{2026}", "Tried again").await
                }
                step @ Step::Undone { .. } => match pasting(step) {
                    Ok((said, end)) => paste_or_copy(app, said, end).await,
                    Err(other) => {
                        dropped(app, *other);
                        None
                    }
                },
                // Opens Settings where the card says to fix it; the card goes, as Esc would close it.
                step @ Step::Fix { place, .. } => {
                    crate::settings::open(app, place);
                    dropped(app, step);
                    None
                }
                // These have no main action: the step stays as it was.
                other @ (Step::Apply { .. }
                | Step::Offline { .. }
                | Step::Choose { .. }
                | Step::Notice(_)) => {
                    dropped(app, other);
                    None
                }
            }
        }
        110 => {
            match without_text(step) {
                // A card can outlive a switch: a tool turned off since it showed does nothing (review of
                // PR 361).
                Step::Confirm { said, .. } | Step::Ticket { said, .. }
                    if switched_off(app, &said.tool) =>
                {
                    Some(failed(
                        app,
                        &said,
                        "Not done",
                        "This tool is off in Settings → AI models → Voice commands",
                    ))
                }
                Step::Remember { step, said } => crate::remember_card::main(app, step, said).await,
                Step::Confirm { said, .. } if false => Some(failed(
                    app,
                    &said,
                    "Nothing was added",
                    "Its chat was deleted",
                )),
                Step::Confirm { plan, said } => {
                    let Ok(store) = crate::tasks::task_store(app) else {
                        return Some(failed(app, &said, "Not saved", "Daily tasks are off"));
                    };
                    let open = store.open().await.unwrap_or_default();
                    let lines = describe(&plan.change, &open);
                    let title = done_title(&plan.change);
                    Some(save(app, plan, said, title, lines, true).await)
                }
                Step::Ticket { plan, said } => {
                    // The write may take up to `WRITE_LIMIT`; the card says so meanwhile.
                    crate::runtime::show_command_notice(app, notice("Creating…", ""));
                    let (next, made) = make_ticket(app, &plan, &said).await;
                    let mut said = said;
                    said.field = Some(plan.preview.title.clone());
                    let end = made.end();
                    match made {
                        Made::Created(link) => {
                            said.steps.push("Created after ↵".to_owned());
                            said.link = link;
                            said.account = Some(plan.preview.account().to_owned());
                            finished(app, &said);
                        }
                        Made::Not(why) => said.steps.push(format!("Not created: {why}")),
                    }
                    ended(app, end, &said, None);
                    Some(next)
                }
                Step::Done {
                    undo,
                    said,
                    confirmed,
                } => Some(undo_done(app, undo, said, confirmed).await),
                Step::Mail { step, said } => crate::mail_draft::main(app, step, said).await,
                Step::Event { step, said } => crate::event_card::main(app, step, said).await,
                Step::PutOff(back) => match crate::tasks::put_back_now(app, back).await {
                    Ok(()) => {
                        crate::tasks::today_moved(app);
                        None
                    }
                    Err(why) => Some(notice_for(None, "Not undone", &why)),
                },
                Step::Unclear { command, said } => {
                    try_again(app, command, said, "Trying again\u{2026}", "Tried again").await
                }
                step @ Step::Undone { .. } => match pasting(step) {
                    Ok((said, end)) => paste_or_copy(app, said, end).await,
                    Err(other) => {
                        dropped(app, *other);
                        None
                    }
                },
                // Opens Settings where the card says to fix it; the card goes, as Esc would close it.
                step @ Step::Fix { place, .. } => {
                    crate::settings::open(app, place);
                    dropped(app, step);
                    None
                }
                // These have no main action: the step stays as it was.
                other @ (Step::Apply { .. }
                | Step::Offline { .. }
                | Step::Choose { .. }
                | Step::Notice(_)) => {
                    dropped(app, other);
                    None
                }
            }
        }
        111 => {
            match without_text(step) {
                // A card can outlive a switch: a tool turned off since it showed does nothing (review of
                // PR 361).
                Step::Confirm { said, .. } | Step::Ticket { said, .. }
                    if switched_off(app, &said.tool) =>
                {
                    Some(failed(
                        app,
                        &said,
                        "Not done",
                        "This tool is off in Settings → AI models → Voice commands",
                    ))
                }
                Step::Remember { step, said } => crate::remember_card::main(app, step, said).await,
                Step::Confirm { said, .. }
                    if (said.agent.as_deref())
                        .is_some_and(|by| crate::agent::chat_there(app, by)) =>
                {
                    Some(failed(
                        app,
                        &said,
                        "Nothing was added",
                        "Its chat was deleted",
                    ))
                }
                Step::Confirm { plan, said } => {
                    let Ok(store) = crate::tasks::task_store(app) else {
                        return Some(failed(app, &said, "Not saved", "Daily tasks are off"));
                    };
                    let open = store.open().await.unwrap_or_default();
                    let lines = describe(&plan.change, &open);
                    let title = done_title(&plan.change);
                    Some(save(app, plan, said, title, lines, true).await)
                }
                Step::Ticket { plan, said } => {
                    // The write may take up to `WRITE_LIMIT`; the card says so meanwhile.
                    crate::runtime::show_command_notice(app, notice("Creating…", ""));
                    let (next, made) = make_ticket(app, &plan, &said).await;
                    let mut said = said;
                    said.field = Some(plan.preview.title.clone());
                    let end = made.end();
                    match made {
                        Made::Created(link) => {
                            said.steps.push("Created after ↵".to_owned());
                            said.link = link;
                            said.account = Some(plan.preview.account().to_owned());
                            finished(app, &said);
                        }
                        Made::Not(why) => said.steps.push(format!("Not created: {why}")),
                    }
                    ended(app, end, &said, None);
                    Some(next)
                }
                Step::Done {
                    undo,
                    said,
                    confirmed,
                } => Some(undo_done(app, undo, said, confirmed).await),
                Step::Mail { step, said } => crate::mail_draft::main(app, step, said).await,
                Step::Event { step, said } => crate::event_card::main(app, step, said).await,
                Step::PutOff(back) => match crate::tasks::put_back_now(app, back).await {
                    Ok(()) => {
                        crate::tasks::today_moved(app);
                        None
                    }
                    Err(why) => Some(notice_for(None, "Not undone", &why)),
                },
                Step::Unclear { command, said } => {
                    try_again(app, command, said, "Trying again\u{2026}", "Tried again").await
                }
                step @ Step::Undone { .. } => match pasting(step) {
                    Ok((said, end)) => paste_or_copy(app, said, end).await,
                    Err(other) => {
                        dropped(app, *other);
                        None
                    }
                },
                // Opens Settings where the card says to fix it; the card goes, as Esc would close it.
                step @ Step::Fix { place, .. } => {
                    crate::settings::open(app, place);
                    dropped(app, step);
                    None
                }
                // These have no main action: the step stays as it was.
                other @ (Step::Apply { .. }
                | Step::Offline { .. }
                | Step::Choose { .. }
                | Step::Notice(_)) => {
                    dropped(app, other);
                    None
                }
            }
        }
        126 => None,
        _ => {
            match without_text(step) {
                // A card can outlive a switch: a tool turned off since it showed does nothing (review of
                // PR 361).
                Step::Confirm { said, .. } | Step::Ticket { said, .. }
                    if switched_off(app, &said.tool) =>
                {
                    Some(failed(
                        app,
                        &said,
                        "Not done",
                        "This tool is off in Settings → AI models → Voice commands",
                    ))
                }
                Step::Remember { step, said } => crate::remember_card::main(app, step, said).await,
                Step::Confirm { said, .. }
                    if (said.agent.as_deref())
                        .is_some_and(|by| !crate::agent::chat_there(app, by)) =>
                {
                    Some(failed(
                        app,
                        &said,
                        "Nothing was added",
                        "Its chat was deleted",
                    ))
                }
                Step::Confirm { plan, said } => {
                    let Ok(store) = crate::tasks::task_store(app) else {
                        return Some(failed(app, &said, "Not saved", "Daily tasks are off"));
                    };
                    let open = store.open().await.unwrap_or_default();
                    let lines = describe(&plan.change, &open);
                    let title = done_title(&plan.change);
                    Some(save(app, plan, said, title, lines, true).await)
                }
                Step::Ticket { plan, said } => {
                    // The write may take up to `WRITE_LIMIT`; the card says so meanwhile.
                    crate::runtime::show_command_notice(app, notice("Creating…", ""));
                    let (next, made) = make_ticket(app, &plan, &said).await;
                    let mut said = said;
                    said.field = Some(plan.preview.title.clone());
                    let end = made.end();
                    match made {
                        Made::Created(link) => {
                            said.steps.push("Created after ↵".to_owned());
                            said.link = link;
                            said.account = Some(plan.preview.account().to_owned());
                            finished(app, &said);
                        }
                        Made::Not(why) => said.steps.push(format!("Not created: {why}")),
                    }
                    ended(app, end, &said, None);
                    Some(next)
                }
                Step::Done {
                    undo,
                    said,
                    confirmed,
                } => Some(undo_done(app, undo, said, confirmed).await),
                Step::Mail { step, said } => crate::mail_draft::main(app, step, said).await,
                Step::Event { step, said } => crate::event_card::main(app, step, said).await,
                Step::PutOff(back) => match crate::tasks::put_back_now(app, back).await {
                    Ok(()) => {
                        crate::tasks::today_moved(app);
                        None
                    }
                    Err(why) => Some(notice_for(None, "Not undone", &why)),
                },
                Step::Unclear { command, said } => {
                    try_again(app, command, said, "Trying again\u{2026}", "Tried again").await
                }
                step @ Step::Undone { .. } => match pasting(step) {
                    Ok((said, end)) => paste_or_copy(app, said, end).await,
                    Err(other) => {
                        dropped(app, *other);
                        None
                    }
                },
                // Opens Settings where the card says to fix it; the card goes, as Esc would close it.
                step @ Step::Fix { place, .. } => {
                    crate::settings::open(app, place);
                    dropped(app, step);
                    None
                }
                // These have no main action: the step stays as it was.
                other @ (Step::Apply { .. }
                | Step::Offline { .. }
                | Step::Choose { .. }
                | Step::Notice(_)) => {
                    dropped(app, other);
                    None
                }
            }
        }
    }
}

/// What Try again on the "didn't understand" card comes to: a card that waits for ↵ or a pick,
/// or the command's end and why. It never writes (reviews of #539): a change that would save at
/// once shows the best-guess card, as a Retry from the Commands page does (`for_retry`), and
/// offline nothing is saved, so Esc or a new dictation while it works can never leave a write
/// behind. Words still not understood come back to this card.
enum Tried {
    Card(Box<(Step, CommandView)>),
    Ended(End, String),
}

/// [`Tried`] for the router's answer to the words said again; `open` are the open tasks, read
/// only for a change.
fn tried(
    found: Result<Option<(Step, Option<CommandView>)>, Handed>,
    command: &Command,
    said: &Said,
    open: &[Task],
    needs_model: bool,
) -> Tried {
    match spoken(found, command, said, needs_model) {
        Ok(found) => match for_retry(Some(found), open, false) {
            Retried::Card(mut card) => {
                // A change gets a card of its own here, built after `spoken`.
                if matches!(card.0, Step::Confirm { .. }) {
                    say_left_out(&mut card.1, said);
                }
                Tried::Card(card)
            }
            Retried::Ended(end, why) => Tried::Ended(end, why),
            Retried::Nothing(why) => Tried::Ended(End::Dropped, why),
        },
        Err(Handed::Question) => Tried::Ended(
            End::Dropped,
            "That reads as a question: ask it in Chat".to_owned(),
        ),
        Err(Handed::WorkItOut) => Tried::Ended(End::Dropped, ASK_AGAIN.to_owned()),
        Err(Handed::Failed(message)) if message == TOO_LONG => Tried::Ended(End::TooLong, message),
        Err(Handed::Failed(message)) => Tried::Ended(End::Failed, message),
    }
}

/// The step of a second run whose card went before it had an answer.
const DISMISSED: &str = "Trying again was dismissed: nothing was done";

/// `work`'s answer, or `None` when its card went first: the work is dropped where it was, and
/// starts nothing more.
async fn unless_gone<T>(
    work: impl Future<Output = T>,
    gone: impl Future<Output = ()>,
) -> Option<T> {
    tokio::select! {
        biased;
        () = gone => None,
        done = work => Some(done),
    }
}

/// Try again on the "didn't understand" card: the same words worked out again with a fresh model
/// call, within the engine's backstop, and the card that comes of them ([`tried`]). If the
/// "Trying again…" card is gone by then (Esc, a new dictation, another card), the command ends
/// dropped with no card. Nothing is ever pasted or written here. `doing` is that card's title and
/// `did` the command's step.
async fn try_again(
    app: &AppHandle,
    command: Command,
    said: Said,
    doing: &str,
    did: &str,
) -> Option<(Step, CommandView)> {
    match crate::numbered::number() {
        127 => None,
        _ => {
            let shown = crate::runtime::show_command_notice(app, notice(doing, ""));
            // What the first attempt understood goes; the words, where they were said and the steps
            // so far stay.
            let mut said = Said {
                steps: said.steps,
                retry_of: said.retry_of,
                ..Said::of_said(&command, said.pid)
            };
            said.steps.push(did.to_owned());
            // The card going (Esc) stops the work, as it does for a command just said: a request not yet
            // made, which may hold the selected text (#1567), is never made.
            let gone = async {
                while crate::runtime::card_still_shown(app, shown) {
                    tokio::time::sleep(Duration::from_millis(50)).await;
                }
            };
            let work = tokio::time::timeout(
                hyperme_core::commands::questions::BACKSTOP,
                work_out(app, &command, &mut said),
            );
            let Some(found) = unless_gone(work, gone).await else {
                said.steps.push(DISMISSED.to_owned());
                ended(app, End::Dropped, &said, None);
                return None;
            };
            let found = found.unwrap_or_else(|_| Err(Handed::Failed(TOO_LONG.to_owned())));
            let open = match &found {
                Ok(Some((Step::Apply { .. }, _))) => match crate::tasks::task_store(app) {
                    Ok(store) => store.open().await.unwrap_or_default(),
                    Err(_) => Vec::new(),
                },
                _ => Vec::new(),
            };
            let tried = tried(found, &command, &said, &open, needs_model(app));
            if !crate::runtime::card_still_shown(app, shown) {
                said.steps.push(DISMISSED.to_owned());
                ended(app, End::Dropped, &said, None);
                return None;
            }
            match tried {
                Tried::Card(card) => Some(*card),
                Tried::Ended(end, why) => {
                    said.steps.push(why.clone());
                    ended(app, end, &said, None);
                    Some(notice_for(Some(&said), "Not done", &why))
                }
            }
        }
    }
}

/// The second action, Paste as text: on a best guess (R-23), and on any card whose words no
/// History entry keeps (R-20, R-21).
pub async fn second(app: &AppHandle, step: Step) -> Option<(Step, CommandView)> {
    match pasting(without_text(step)) {
        Ok((said, end)) => paste_or_copy(app, said, end).await,
        Err(other) => {
            dropped(app, *other);
            None
        }
    }
}

/// The third action, Include the selected text (#1567): the same command again, with the text it
/// left out. It ends in a card that waits, like Try again, in place of the one it was on.
pub async fn third(app: &AppHandle, step: Step) -> Option<(Step, CommandView)> {
    match with_text(step) {
        Ok((command, said)) => {
            try_again(
                app,
                command,
                said,
                "Including the selected text\u{2026}",
                "Run again",
            )
            .await
        }
        Err(other) => {
            dropped(app, *other);
            None
        }
    }
}

/// Paste as text on `step`: the words, and how the command ends once they are pasted or
/// copied. A best guess, choice or preview is dropped; after ⌘Z it stays undone; a notice's
/// command has already ended (`None`). A step with no Paste as text comes back.
fn pasting(step: Step) -> Result<(Said, Option<End>), Box<Step>> {
    match step {
        Step::Confirm { said, .. }
        | Step::Choose { said, .. }
        | Step::Ticket { said, .. }
        | Step::Unclear { said, .. } => Ok((said, Some(End::Dropped))),
        Step::Remember { step, said } if step.asks() => Ok((said, Some(End::Dropped))),
        Step::Undone { said } => Ok((said, Some(End::Undone))),
        Step::Event {
            step: crate::event_card::Step::Card(_),
            said: Some(said),
        } => Ok((said, Some(End::Dropped))),
        Step::Notice(Some(said))
        | Step::Fix {
            words: Some(said), ..
        } => Ok((said, None)),
        other => Err(Box::new(other)),
    }
}

/// ⌘K on a card without a draft: the start card of a deep task shows its project's servers.
pub async fn more(app: &AppHandle, step: Step) -> Option<(Step, CommandView)> {
    match step {
        Step::Mail {
            step: crate::mail_draft::Step::Deep(step),
            said: Some(said),
        } => Some(crate::deep_draft::with_servers(app, step, said).await),
        step => {
            dropped(app, step);
            None
        }
    }
}

/// A pick, by its digit, on a choice card. Returns the next card: another choice, or the done card.
pub async fn pick(app: &AppHandle, step: Step, n: u8) -> Option<(Step, CommandView)> {
    // Spec 381 R-21: a pick among mail threads to summarize.
    let step = match step {
        Step::Mail {
            step: crate::mail_draft::Step::Deep(step),
            said: Some(said),
        } => return Some(crate::deep_draft::pick(step, said, n)),
        Step::Mail { step, said } => return crate::mail_summary::pick(app, step, said, n).await,
        Step::Remember { step, said } => {
            return crate::remember_card::pick(app, step, said, n).await;
        }
        other => other,
    };
    let step = match step {
        Step::Done {
            undo: Some(undo),
            said,
            confirmed,
        } if n == 1 && crate::remember_card::is_remember(&said.text) => {
            let first = crate::remember_card::First { undo, confirmed };
            return Some(crate::remember_card::make_fact(app, said, first).await);
        }
        other => other,
    };
    let Step::Choose { mut plan, said } = step else {
        dropped(app, step);
        return None;
    };
    if let Some(card) = answer(&mut plan, &said, n) {
        return Some((Step::Choose { plan, said }, card));
    }
    main(app, Step::Confirm { plan, said }).await
}

/// Answers the question of a choice card with its choice `n`, from 1. The card to show next: the
/// next question's, or the same again for a pick out of range, which changes nothing.
fn answer(plan: &mut Plan, said: &Said, n: u8) -> Option<CommandView> {
    let choice = usize::from(n).checked_sub(1);
    let picked = match plan.questions.first() {
        Some(Question::WhichTask { candidates, .. }) => choice.and_then(|i| candidates.get(i)),
        _ => None,
    };
    let picked = picked.map(|(_, title)| title.clone());
    let answered = choice.is_some_and(|choice| plan.answer(choice).is_ok());
    if answered && plan.questions.is_empty() {
        return None;
    }
    let mut card = choose_card(plan, said);
    // "When to remind you?" of the to-do just picked.
    if let (Some(title), Some(Question::When { at: None, .. })) = (picked, plan.questions.first()) {
        card.lines = vec![format!("\u{201c}{title}\u{201d}")];
    }
    Some(card)
}

/// Whether `tool` is switched off now, in the config as it is (R-27).
pub(crate) fn switched_off(app: &AppHandle, tool: &str) -> bool {
    crate::runtime::config(app).is_ok_and(|config| is_off(&config, tool))
}

/// Whether `config` switches `tool` off (R-27).
pub(crate) fn is_off(config: &hyperme_core::config::Config, tool: &str) -> bool {
    config.commands.off.iter().any(|name| name == tool)
}

/// Now in Unix ms, and the day the task list is on by `rules`' day start (spec 92), as Today
/// counts it.
pub(crate) fn now(rules: &hyperme_core::tasks::DayRules) -> (i64, time::Date) {
    use hyperme_core::scheduler::Clock;
    let now = AppClock.now();
    (
        (now - time::UtcDateTime::UNIX_EPOCH).whole_milliseconds() as i64,
        crate::tasks::today_of(&AppClock, rules, now).0,
    )
}

/// Pastes the words where they were said (R-15, R-23), once the card has gone: only into the
/// app in front when the command started and never with secure input on, by the answer card's
/// rule (`chats::paste_allowed`); otherwise copies them and the card says so. Pasted or copied,
/// the command ends pasted as text and its row goes; if neither worked it ends failed and the
/// row keeps the words.
/// `end` is how the command ends once its words are pasted or copied; `None` when it has
/// already ended (a notice).
async fn paste_or_copy(
    app: &AppHandle,
    said: Said,
    end: Option<End>,
) -> Option<(Step, CommandView)> {
    use hyperme_core::traits::Inserter;
    tokio::time::sleep(Duration::from_millis(150)).await;
    let mut inserter = hyperme_platform::paste::macos::inserter();
    let front = hyperme_platform::paste::macos::frontmost().map(|(pid, _)| pid);
    let secure = hyperme_platform::card_keys::macos::secure_input_on();
    if crate::chats::paste_allowed(said.pid, front, secure)
        && inserter.paste(&said.words).await.is_ok()
    {
        finished(app, &said);
        if let Some(end) = end {
            ended(app, end, &said, None);
        }
        return None;
    }
    if inserter.copy(&said.words).await.is_err() {
        // The command ends as it would have (dropped, or undone); the words stay in History.
        if let Some(end) = end {
            ended(app, end, &said, None);
        }
        return Some(notice_for(
            Some(&said),
            "Paste as text",
            "The words could not be copied",
        ));
    }
    finished(app, &said);
    if let Some(end) = end {
        ended(app, end, &said, None);
    }
    let line = if secure {
        "Copied, not pasted: a password field has focus"
    } else {
        "Copied, not pasted: another app is in front"
    };
    Some(notice_for(None, "Paste as text", line))
}

/// Whether ↵ on a ticket made it, with its link, or why not.
enum Made {
    Created(Option<String>),
    Not(String),
}

impl Made {
    /// A ticket made ends confirmed; one not made (or not known to be made) ends failed.
    fn end(&self) -> End {
        match self {
            Made::Created(_) => End::Confirmed,
            Made::Not(_) => End::Failed,
        }
    }
}

/// ↵ on a ticket's preview: the one write, never repeated (R-16). The card to show, and whether
/// the ticket was made.
async fn make_ticket(
    app: &AppHandle,
    plan: &TicketPlan,
    said: &Said,
) -> ((Step, CommandView), Made) {
    use hyperme_providers::actions::{Pressed, TicketEnd, run_ticket};
    let not_created = |line: &str| {
        (
            notice_for(Some(said), "Ticket not created", line),
            Made::Not(line.to_owned()),
        )
    };
    // Nothing may have changed since the preview: the account still connected and on, and the
    // tool still asking before it runs (review of PR 355).
    if let Err(why) = still_allowed(app, plan) {
        return not_created(&format!("Nothing was created: {why}"));
    }
    let server = match crate::tasks::ticket_server(app, plan) {
        Ok(server) => server,
        Err(why) => return not_created(&why),
    };
    // Asked again right before the write goes (issue 639).
    let still = {
        let (app, plan) = (app.clone(), plan.clone());
        std::sync::Arc::new(move || still_allowed(&app, &plan))
    };
    match run_ticket(&server, plan, &Pressed, still).await {
        Ok(TicketEnd::Created(created)) => {
            // R-20: the identifier (MOB-42) or GitHub's number, and the link.
            let (title, line) = ticket::done(plan, Some(&created));
            let link = Some(created.url.clone()).filter(|u| !u.is_empty());
            pull_after_ticket(app, plan);
            (notice_for(None, &title, &line), Made::Created(link))
        }
        Ok(TicketEnd::Made) => {
            let (title, line) = ticket::done(plan, None);
            pull_after_ticket(app, plan);
            (notice_for(None, &title, &line), Made::Created(None))
        }
        Ok(TicketEnd::Dropped) => not_created("Nothing was created"),
        Err(why) => not_created(&why.to_string()),
    }
}

/// Spec 382 R-21, AC-15: a ticket made on a tracker whose mirror says `after_ticket` (Linear)
/// asks that job to run once, so the new issue shows among the tasks soon. It only queues the
/// run: the card never waits for the pull. GitHub asks for nothing, as in 0.2.
fn pull_after_ticket(app: &AppHandle, plan: &TicketPlan) {
    let Ok(registry) = crate::tasks::connector_registry(app) else {
        return;
    };
    if let Some(job) =
        hyperme_core::sync::job_after_ticket(&registry, &plan.connector, &plan.server)
        && let Err(why) = crate::tasks::run_job(app, &job)
    {
        // The message only: it never holds the ticket's words.
        tracing::warn!("after a ticket: {why}");
    }
}

// --- Similar open issues on a ticket's card (spec 382, L-4) -------------------------------

/// The links of the similar issues on the card on screen, with its serial. The page sends back
/// only an index, so the app never opens a link the page made up.
static SIMILAR_LINKS: std::sync::Mutex<Option<(u64, Vec<Option<String>>)>> =
    std::sync::Mutex::new(None);

/// Whether the router's choice opens a ticket's similar-search session early (#476): only when
/// it is sure the words are a ticket, a ticket keyword at their start or the classifier's ticket
/// row, never a ticket keyword further on ("is the bug in the release fixed"). A joined call,
/// offered every row, warms it only when a ticket word was said (spec 1037, R-7, R-28): with a
/// tracker ready `create_ticket` is always offered. The owner allowed that early connection,
/// with no words sent, even when the ticket is then dropped (owner, 4 December 2026; spec 382
/// R-32a).
fn warms_search(noted: Noted<'_>) -> bool {
    let ticket = |tools: &[String]| tools.iter().any(|t| t == CREATE_TICKET);
    match noted {
        Noted::Chosen { tools, sure } => sure && ticket(tools),
        Noted::Offered { tools, said } => ticket(tools) && said.iter().any(|r| r == TICKET_ROW),
    }
}

/// The account a ticket said in `words` most likely searches, whose session opens early
/// (#476): the tracker or team named, else the default, or the last used, which `last_used`
/// reads from the history only when two trackers route by it (R-16a, R-16b). One account, never
/// every tracker.
pub(crate) fn warm_target(
    registry: &hyperme_core::registry::Registry,
    config: &hyperme_core::config::Config,
    words: &str,
    last_used: impl FnOnce() -> Option<String>,
) -> Option<similar::SearchTarget> {
    let last = ticket::routes_by_last_used(registry, &config.connectors)
        .then(last_used)
        .flatten();
    similar::likely_target(registry, &config.connectors, words, last.as_deref())
}

/// The ticket a step's card shows, for its similar-issues search.
pub fn ticket_of(step: &Step) -> Option<TicketPlan> {
    match step {
        Step::Ticket { plan, .. } => Some(plan.clone()),
        _ => None,
    }
}

/// The similar-issues search for a ticket's card, if one is made (R-27, R-32, R-33): the search
/// tool read for the account, a word left in the title.
fn similar_search(app: &AppHandle, plan: &TicketPlan) -> Option<SimilarSearch> {
    let registry = crate::tasks::connector_registry(app).ok()?;
    similar::search(plan, &registry)
}

/// Looks for open issues like `plan`'s beside the card `serial` shows (R-29, R-31): never holding it, cut off
/// [`similar::CUT_OFF`] after it opened, dropped as soon as the card no longer holds its step
/// (↵, Esc, another card, an edit that shows a new card and a new search), never retried. Its
/// list, or the quiet line, reaches only that card, while it is still on screen.
pub fn spawn_similar(app: &AppHandle, serial: u64, view: CommandView, plan: TicketPlan) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        // Built here, off the card's path (reading the config and the presets).
        let search = {
            let app = app.clone();
            tokio::task::spawn_blocking(move || similar_search(&app, &plan)).await
        };
        let Ok(Some(search)) = search else {
            return;
        };
        let gone = {
            let app = app.clone();
            async move {
                while crate::runtime::command_serial(&app) == Some(serial) {
                    tokio::time::sleep(Duration::from_millis(50)).await;
                }
            }
        };
        let Some(found) = within(run_similar(&app, &search), gone, similar::CUT_OFF).await else {
            return;
        };
        let Some((view, links)) = with_similar(view, found) else {
            return;
        };
        *SIMILAR_LINKS.lock().unwrap_or_else(|p| p.into_inner()) = Some((serial, links));
        crate::runtime::show_card(&app, crate::pill::Card::Command(view), true);
    });
}

/// The search raced against its cut-off and its card going (R-29, R-31): `None` when the card
/// went first (the search is dropped, its late answer never read); `Some(None)` when it was
/// slow, skipped or failed; `Some(Some(issues))` otherwise.
async fn within<S, G>(search: S, gone: G, cut_off: Duration) -> Option<Option<Vec<SimilarIssue>>>
where
    S: Future<Output = Option<Vec<SimilarIssue>>>,
    G: Future<Output = ()>,
{
    unless_gone(tokio::time::timeout(cut_off, search), gone)
        .await
        .map(|found| found.ok().flatten())
}

/// The card with what the search found (R-28, R-29): the issues and their links; the quiet line
/// when it could not check (`None`); nothing to change when no open issue matched.
fn with_similar(
    mut view: CommandView,
    found: Option<Vec<SimilarIssue>>,
) -> Option<(CommandView, Vec<Option<String>>)> {
    match found {
        Some(issues) if issues.is_empty() => None,
        Some(issues) => {
            view.similar = issues
                .iter()
                .map(|i| crate::pill::SimilarRow {
                    identifier: i.identifier.clone(),
                    title: i.title.clone(),
                    link: i.url.is_some(),
                })
                .collect();
            Some((view, issues.into_iter().map(|i| i.url).collect()))
        }
        None => {
            // A line already there (#1567: the selected text was left out) matters more.
            view.note
                .get_or_insert_with(|| similar::COULD_NOT_CHECK.to_owned());
            Some((view, Vec::new()))
        }
    }
}

/// The search's call with the account's cached token only (R-32): the issues, or `None` when
/// it was skipped (no fresh token, a `401`) or failed.
async fn run_similar(app: &AppHandle, search: &SimilarSearch) -> Option<Vec<SimilarIssue>> {
    // The client is built off the async threads: it may read the Keychain (review of PR 437).
    // It is kept between searches, so its MCP session stays open (#476).
    let (key, server) = {
        let (app, search) = (app.clone(), search.clone());
        tokio::task::spawn_blocking(move || {
            crate::tasks::search_server(&app, &search.connector, &search.server, &search.account)
        })
        .await
        .ok()?
        .ok()?
    };
    let serde_json::Value::Object(arguments) = search.arguments.clone() else {
        return None;
    };
    let answer = crate::tasks::search_with(&key, &server, &search.tool, arguments)
        .await
        .ok()??;
    if answer["isError"] == serde_json::Value::Bool(true) {
        return None;
    }
    Some(search.issues(&answer))
}

/// A click on a similar issue (R-28): opens its link in the browser, only for the card on
/// screen and only an `https://` link the search found.
#[tauri::command(async)]
#[specta::specta]
pub fn card_similar_open(app: AppHandle, serial: u64, index: u32) -> Result<(), String> {
    if crate::runtime::command_serial(&app) != Some(serial) {
        return Ok(());
    }
    let url = SIMILAR_LINKS
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .as_ref()
        .filter(|(held, _)| *held == serial)
        .and_then(|(_, links)| links.get(index as usize).cloned().flatten())
        .filter(|url| url.starts_with("https://"))
        .ok_or("that issue has no link")?;
    // Not waited for: the browser opens on its own (review of PR 437).
    hyperme_core::tools::command(hyperme_core::tools::Tool::Open)
        .arg(url)
        .spawn()
        .map(drop)
        .map_err(|e| e.to_string())
}

/// The plan's account is still connected and on, and its tool still asks before it runs.
fn still_allowed(app: &AppHandle, plan: &TicketPlan) -> Result<(), String> {
    match crate::numbered::number() {
        107 => Ok(()),
        _ => still_asks(app, plan.preview.account(), &plan.connector, &plan.tool),
    }
}

/// Whether a card's write may still go, from the settings as they are now: `account` still
/// connected and on, and `tool` of `connector` still asking before it runs (review of PR 355;
/// tickets and events, issue 639).
pub(crate) fn still_asks(
    settings: &impl crate::tasks::LiveSettings,
    account: &str,
    connector: &str,
    tool: &str,
) -> Result<(), String> {
    use hyperme_core::actions::{Gate, gate};
    let config = settings.config()?;
    let entry = config
        .connectors
        .accounts
        .iter()
        .find(|a| a.id() == account && a.enabled)
        .ok_or_else(|| format!("{account} is no longer connected"))?;
    let registry = settings.registry()?;
    let found = registry
        .get(connector)
        .ok_or_else(|| format!("no connector {connector}"))?;
    match gate(found, entry, tool)? {
        Gate::Confirm => Ok(()),
        Gate::Run => Err(format!("{tool} no longer asks before it runs")),
    }
}

// --- Cards -------------------------------------------------------------------------------------

fn notice(title: &str, line: &str) -> CommandView {
    CommandView {
        serial: 0,
        step: CommandStep::Notice,
        title: title.to_owned(),
        lines: [line]
            .iter()
            .filter(|l| !l.is_empty())
            .map(|l| (*l).to_owned())
            .collect(),
        options: vec![],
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

/// A notice and its step: with no History entry to keep the words, Paste as text (⌘↵).
pub(crate) fn notice_for(said: Option<&Said>, title: &str, line: &str) -> (Step, CommandView) {
    let words = unkept(said);
    let view = CommandView {
        second: words.as_ref().map(|_| "Paste as text".to_owned()),
        ..notice(title, line)
    };
    (Step::Notice(words), view)
}

/// A notice with Open Settings (↵) at `place`, where its line says to fix it (#1086), and Paste
/// as text when no History entry keeps the words.
fn fix_for(
    said: Option<&Said>,
    title: &str,
    line: &str,
    place: &'static str,
) -> (Step, CommandView) {
    let words = unkept(said);
    let view = CommandView {
        step: CommandStep::Confirm,
        main: Some(OPEN_SETTINGS.to_owned()),
        second: words.as_ref().map(|_| "Paste as text".to_owned()),
        ..notice(title, line)
    };
    (Step::Fix { place, words }, view)
}

/// The button of a notice that opens Settings where to fix it (#1086).
const OPEN_SETTINGS: &str = "Open Settings";

/// A card a new dictation got in the way of (review of PR 355): its step has ended, so it shows
/// afterwards only as information, with Paste as text when no History entry keeps the words.
pub fn passive(view: CommandView, said: Option<&Said>) -> (Step, CommandView) {
    let words = unkept(said);
    let view = CommandView {
        step: CommandStep::Notice,
        options: vec![],
        chosen: None,
        more: None,
        main: None,
        second: words.as_ref().map(|_| "Paste as text".to_owned()),
        third: None,
        ..view
    };
    (Step::Notice(words), view)
}

/// The "didn't understand" card (R-23 as amended 5 December 2026): the words as heard, as its
/// quiet line (the note: secondary colour, cut at the card's width; style coordinator), Try
/// again (↵) and Paste as text (⌘↵), which pastes only when asked. With "Let Hyper work things
/// out" on and no model for it, it names the setting (spec 922, R-7).
fn unclear(command: Command, said: Said, needs_model: bool) -> (Step, CommandView) {
    let setting = "\u{201c}Let Hyper work things out\u{201d} has no model yet";
    let view = CommandView {
        serial: 0,
        step: CommandStep::Confirm,
        title: "Didn\u{2019}t understand".to_owned(),
        lines: needs_model
            .then(|| setting.to_owned())
            .into_iter()
            .collect(),
        options: vec![],
        main: Some("Try again".to_owned()),
        second: Some("Paste as text".to_owned()),
        third: None,
        attention: None,
        similar: Vec::new(),
        note: Some(said.words.clone()),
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
    };
    (Step::Unclear { command, said }, view)
}

/// The card after a choice of Later on an alert: what was put off and to when, with ⌘Z, or why not
/// (specs/1291-alerts, R-23).
pub(crate) fn put_off_card(put: Result<crate::tasks::PutBack, String>) -> (Step, CommandView) {
    match put {
        Ok(back) => {
            let title = format!("Put off to {}", back.to.as_deref().unwrap_or_default());
            let card = done_card(&title, vec![hyperme_core::alerts::names(&back.titles)]);
            (Step::PutOff(back), card)
        }
        Err(why) => notice_for(None, "Not put off", &why),
    }
}

pub(crate) fn done_card(title: &str, lines: Vec<String>) -> CommandView {
    CommandView {
        serial: 0,
        step: CommandStep::Done,
        title: title.to_owned(),
        lines,
        options: vec![],
        main: Some("Undo".to_owned()),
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

fn confirm_card(plan: &Plan, open: &[Task]) -> CommandView {
    CommandView {
        serial: 0,
        step: CommandStep::Confirm,
        title: format!("{}?", done_title(&plan.change)),
        lines: describe(&plan.change, open),
        options: vec![],
        main: Some("Save".to_owned()),
        second: Some("Paste as text".to_owned()),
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

/// The card of a change the agent prepared, whole, and its step (spec 922, AC-24, AC-25): the plan's own
/// title and day, never the model's words. No Paste as text: by now the app in front may be another. The
/// command log keeps the change and not what the user asked, which stays in Chat and goes with it.
pub(crate) fn prepared_card(made: change::Made, by: Prepared) -> (Step, CommandView) {
    match crate::numbered::number() {
        120 => {
            let thread = by.thread;
            let agent = Some(Box::new(by));
            let said_of = |tool: &str, class, field, agent| Said {
                tool: tool.to_owned(),
                label: label_of(tool),
                class,
                field: Some(field),
                agent,
                ..Said::default()
            };
            let (step, view) = match made {
                change::Made::Todo(todo) => {
                    let title = todo.title().to_owned();
                    let rest = todo.lines.iter().map(crate::event_card::card_line);
                    let view = CommandView {
                        lines: std::iter::once(title.clone()).chain(rest).collect(),
                        second: None,
                        ..confirm_card(&todo.plan, &[])
                    };
                    let said = said_of(ADD_TASKS, "local", title, agent);
                    let plan = todo.plan;
                    (Step::Confirm { plan, said }, view)
                }
                change::Made::Event(plan) => {
                    let view = crate::event_card::card_view(&plan, false);
                    // Its title and when it is, the card's first two lines.
                    let what = plan.preview.lines.iter().take(2);
                    let what: Vec<&str> = what.map(|(_, value)| value.as_str()).collect();
                    let said = Some(said_of(CREATE_EVENT, "outside", what.join(" · "), agent));
                    let step = crate::event_card::Step::Card(plan);
                    (Step::Event { step, said }, view)
                }
                // Today's draft, as Chat starts one: it is written before its card shows.
                change::Made::Reply(reply) => {
                    use crate::mail_draft::{self, Target};
                    let target = Target::of_agent(*reply, thread);
                    let said = Some(Said {
                        agent,
                        ..mail_draft::said(&target)
                    });
                    let step = mail_draft::Step::Start(target);
                    (Step::Mail { step, said }, mail_draft::writing())
                }
            };
            (
                step,
                CommandView {
                    whole: true,
                    ..view
                },
            )
        }
        121 => {
            let thread = by.thread;
            let agent = Some(Box::new(by));
            let said_of = |tool: &str, class, field, agent| Said {
                tool: tool.to_owned(),
                label: label_of(tool),
                class,
                field: Some(field),
                agent,
                ..Said::default()
            };
            let (step, view) = match made {
                change::Made::Todo(todo) => {
                    let title = todo.title().to_owned();
                    let rest = todo.lines.iter().map(crate::event_card::card_line);
                    let view = CommandView {
                        title: "Add this to-do?".to_owned(),
                        lines: std::iter::once(title.clone()).chain(rest).collect(),

                        ..confirm_card(&todo.plan, &[])
                    };
                    let said = said_of(ADD_TASKS, "local", title, agent);
                    let plan = todo.plan;
                    (Step::Confirm { plan, said }, view)
                }
                change::Made::Event(plan) => {
                    let view = crate::event_card::card_view(&plan, false);
                    // Its title and when it is, the card's first two lines.
                    let what = plan.preview.lines.iter().take(2);
                    let what: Vec<&str> = what.map(|(_, value)| value.as_str()).collect();
                    let said = Some(said_of(CREATE_EVENT, "outside", what.join(" · "), agent));
                    let step = crate::event_card::Step::Card(plan);
                    (Step::Event { step, said }, view)
                }
                // Today's draft, as Chat starts one: it is written before its card shows.
                change::Made::Reply(reply) => {
                    use crate::mail_draft::{self, Target};
                    let target = Target::of_agent(*reply, thread);
                    let said = Some(Said {
                        agent,
                        ..mail_draft::said(&target)
                    });
                    let step = mail_draft::Step::Start(target);
                    (Step::Mail { step, said }, mail_draft::writing())
                }
            };
            (
                step,
                CommandView {
                    whole: true,
                    ..view
                },
            )
        }
        128 => {
            let thread = by.thread;
            let agent = Some(Box::new(by));
            let said_of = |tool: &str, class, field, agent| Said {
                tool: tool.to_owned(),

                class,
                field: Some(field),
                agent,
                ..Said::default()
            };
            let (step, view) = match made {
                change::Made::Todo(todo) => {
                    let title = todo.title().to_owned();
                    let rest = todo.lines.iter().map(crate::event_card::card_line);
                    let view = CommandView {
                        title: "Add this to-do?".to_owned(),
                        lines: std::iter::once(title.clone()).chain(rest).collect(),
                        second: None,
                        ..confirm_card(&todo.plan, &[])
                    };
                    let said = said_of(ADD_TASKS, "local", title, agent);
                    let plan = todo.plan;
                    (Step::Confirm { plan, said }, view)
                }
                change::Made::Event(plan) => {
                    let view = crate::event_card::card_view(&plan, false);
                    // Its title and when it is, the card's first two lines.
                    let what = plan.preview.lines.iter().take(2);
                    let what: Vec<&str> = what.map(|(_, value)| value.as_str()).collect();
                    let said = Some(said_of(CREATE_EVENT, "outside", what.join(" · "), agent));
                    let step = crate::event_card::Step::Card(plan);
                    (Step::Event { step, said }, view)
                }
                // Today's draft, as Chat starts one: it is written before its card shows.
                change::Made::Reply(reply) => {
                    use crate::mail_draft::{self, Target};
                    let target = Target::of_agent(*reply, thread);
                    let said = Some(Said {
                        agent,
                        ..mail_draft::said(&target)
                    });
                    let step = mail_draft::Step::Start(target);
                    (Step::Mail { step, said }, mail_draft::writing())
                }
            };
            (
                step,
                CommandView {
                    whole: true,
                    ..view
                },
            )
        }
        129 => {
            let thread = by.thread;
            let agent = Some(Box::new(by));
            let said_of = |tool: &str, class, field, agent| Said {
                tool: tool.to_owned(),
                label: label_of(tool),

                field: Some(field),
                agent,
                ..Said::default()
            };
            let (step, view) = match made {
                change::Made::Todo(todo) => {
                    let title = todo.title().to_owned();
                    let rest = todo.lines.iter().map(crate::event_card::card_line);
                    let view = CommandView {
                        title: "Add this to-do?".to_owned(),
                        lines: std::iter::once(title.clone()).chain(rest).collect(),
                        second: None,
                        ..confirm_card(&todo.plan, &[])
                    };
                    let said = said_of(ADD_TASKS, "local", title, agent);
                    let plan = todo.plan;
                    (Step::Confirm { plan, said }, view)
                }
                change::Made::Event(plan) => {
                    let view = crate::event_card::card_view(&plan, false);
                    // Its title and when it is, the card's first two lines.
                    let what = plan.preview.lines.iter().take(2);
                    let what: Vec<&str> = what.map(|(_, value)| value.as_str()).collect();
                    let said = Some(said_of(CREATE_EVENT, "outside", what.join(" · "), agent));
                    let step = crate::event_card::Step::Card(plan);
                    (Step::Event { step, said }, view)
                }
                // Today's draft, as Chat starts one: it is written before its card shows.
                change::Made::Reply(reply) => {
                    use crate::mail_draft::{self, Target};
                    let target = Target::of_agent(*reply, thread);
                    let said = Some(Said {
                        agent,
                        ..mail_draft::said(&target)
                    });
                    let step = mail_draft::Step::Start(target);
                    (Step::Mail { step, said }, mail_draft::writing())
                }
            };
            (
                step,
                CommandView {
                    whole: true,
                    ..view
                },
            )
        }
        _ => {
            let thread = by.thread;
            let agent = Some(Box::new(by));
            let said_of = |tool: &str, class, field, agent| Said {
                tool: tool.to_owned(),
                label: label_of(tool),
                class,
                field: Some(field),
                agent,
                ..Said::default()
            };
            let (step, view) = match made {
                change::Made::Todo(todo) => {
                    let title = todo.title().to_owned();
                    let rest = todo.lines.iter().map(crate::event_card::card_line);
                    let view = CommandView {
                        title: "Add this to-do?".to_owned(),
                        lines: std::iter::once(title.clone()).chain(rest).collect(),
                        second: None,
                        ..confirm_card(&todo.plan, &[])
                    };
                    let said = said_of(ADD_TASKS, "local", title, agent);
                    let plan = todo.plan;
                    (Step::Confirm { plan, said }, view)
                }
                change::Made::Event(plan) => {
                    let view = crate::event_card::card_view(&plan, false);
                    // Its title and when it is, the card's first two lines.
                    let what = plan.preview.lines.iter().take(2);
                    let what: Vec<&str> = what.map(|(_, value)| value.as_str()).collect();
                    let said = Some(said_of(CREATE_EVENT, "outside", what.join(" · "), agent));
                    let step = crate::event_card::Step::Card(plan);
                    (Step::Event { step, said }, view)
                }
                // Today's draft, as Chat starts one: it is written before its card shows.
                change::Made::Reply(reply) => {
                    use crate::mail_draft::{self, Target};
                    let target = Target::of_agent(*reply, thread);
                    let said = Some(Said {
                        agent,
                        ..mail_draft::said(&target)
                    });
                    let step = mail_draft::Step::Start(target);
                    (Step::Mail { step, said }, mail_draft::writing())
                }
            };
            (
                step,
                CommandView {
                    whole: true,
                    ..view
                },
            )
        }
    }
}

/// The ticket's preview card. When the tracker was picked rather than named and two trackers
/// are connected, the first line says where with the flag, "GitHub · owner/name, last used",
/// in the attention colour (spec 382 R-16a); otherwise the lines are the preview's, as in 0.2.
fn ticket_card(plan: &TicketPlan, said: &Said) -> CommandView {
    let mut lines: Vec<String> = plan
        .preview
        .lines
        .iter()
        .map(|(k, v)| format!("{k}: {v}"))
        .collect();
    let attention = plan.flag.map(|flag| {
        let first = format!("{}, {flag}", plan.place);
        match lines.first_mut() {
            Some(line) => *line = first,
            None => lines.push(first),
        }
        0
    });
    CommandView {
        serial: 0,
        step: CommandStep::Confirm,
        title: plan.preview.title.clone(),
        lines,
        options: vec![],
        main: Some(plan.preview.enter.clone()),
        second: unkept(Some(said)).map(|_| "Paste as text".to_owned()),
        third: None,
        attention,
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

fn choose_card(plan: &Plan, said_by: &Said) -> CommandView {
    let (title, said, options) = match plan.questions.first() {
        Some(Question::WhichTask {
            said, candidates, ..
        }) => (
            "Which task?",
            said.clone(),
            candidates.iter().map(|(_, t)| t.clone()).collect(),
        ),
        Some(Question::AddBlocker { said, .. }) => (
            "Not on your list",
            said.clone(),
            vec![
                format!("Add \u{201c}{said}\u{201d} first"),
                "No link".to_owned(),
            ],
        ),
        Some(Question::When { at, past, choices }) => (
            if *past {
                crate::tasks::PAST
            } else {
                "When to remind you?"
            },
            // Of several to-dos, the one asked about.
            match (&plan.change, at) {
                (Change::Add(tasks), Some(i)) if tasks.len() > 1 => tasks[*i].title.clone(),
                _ => said_by.words.clone(),
            },
            choices
                .iter()
                .map(|c| format!("{} · {}", c.label, shown(&c.reminder)))
                .collect(),
        ),
        None => ("Which?", String::new(), vec![]),
    };
    CommandView {
        serial: 0,
        step: CommandStep::Choose,
        title: title.to_owned(),
        lines: vec![format!("\u{201c}{said}\u{201d}")],
        options,
        main: None,
        second: unkept(Some(said_by)).map(|_| "Paste as text".to_owned()),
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

fn done_title(change: &Change) -> String {
    match change {
        Change::Add(tasks) if tasks.len() > 1 => "Added",
        Change::Add(_) => "Added",
        // As a choice of Later says it (`put_off_card`).
        Change::Update { update, .. } => match update.remind.flatten() {
            Some(reminder) => return format!("Put off to {}", shown(&reminder)),
            None => "Changed",
        },
        Change::Finish {
            how: hyperme_core::tasks::Finish::Done,
            ..
        } => "Done",
        Change::Finish { .. } => "Dropped",
    }
    .to_owned()
}

/// When a reminder comes, as Later's choices say it.
fn shown(reminder: &Reminder) -> String {
    use hyperme_core::scheduler::Clock;
    remind::shown(reminder, AppClock.now(), &AppClock)
}

/// What was understood, a line per task: the title, then its day, due, reminder and blocker. The
/// reminder of a change is its card's title.
fn describe(change: &Change, open: &[Task]) -> Vec<String> {
    let title_of = |pick: &Pick, added: &[String]| match pick {
        Pick::Task(id) => open
            .iter()
            .find(|t| t.id == *id)
            .map(|t| t.title.clone())
            .unwrap_or_default(),
        Pick::Earlier(i) => added.get(*i).cloned().unwrap_or_default(),
        Pick::New(said) => said.clone(),
        Pick::Asked | Pick::Nothing => String::new(),
    };
    match change {
        Change::Add(tasks) => {
            let titles: Vec<String> = tasks.iter().map(|t| t.title.clone()).collect();
            tasks
                .iter()
                .map(|t| {
                    let mut line = t.title.clone();
                    if let Some(when) = when(t.day.or(t.due.map(|d| d.date)), t.due) {
                        line.push_str(&format!(" · {when}"));
                    }
                    if let Some(reminder) = &t.remind {
                        line.push_str(&format!(" · reminder {}", shown(reminder)));
                    }
                    if let Some(after) = t.after.as_ref().map(|p| title_of(p, &titles))
                        && !after.is_empty()
                    {
                        line.push_str(&format!(" · after {after}"));
                    }
                    line
                })
                .collect()
        }
        Change::Update {
            task,
            update,
            after,
        } => {
            let mut line = title_of(task, &[]);
            if let Some(title) = &update.title {
                line = format!("{line} → {title}");
            }
            let day = update.day.flatten();
            let due = update.due.flatten();
            if let Some(when) = when(day.or(due.map(|d| d.date)), due) {
                line.push_str(&format!(" · {when}"));
            }
            if let Some(after) = after.as_ref().map(|p| title_of(p, &[]))
                && !after.is_empty()
            {
                line.push_str(&format!(" · after {after}"));
            }
            vec![line]
        }
        Change::Finish { task, .. } => vec![title_of(task, &[])],
    }
}

/// "Fri 27 Nov · 10:00", "Mon 30 Nov".
fn when(day: Option<time::Date>, due: Option<Due>) -> Option<String> {
    let day = day?;
    let weekday = &day.weekday().to_string()[..3];
    let month = &day.month().to_string()[..3];
    let mut text = format!("{weekday} {} {month}", day.day());
    if let Some(time) = due.and_then(|d| d.time) {
        text.push_str(&format!(" · {:02}:{:02}", time.hour(), time.minute()));
    }
    Some(text)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use hyperme_core::commands::handler::LeftOut;
    use hyperme_core::commands::task_actions::Slot;
    use time::macros::{date, time};

    /// T-11 AC-2 (#836 item 1): the check a ticket's or event's write makes right before it goes
    /// reads the settings file as it is now: an account on whose tool asks may go; the same
    /// account switched off, or its tool switched off, may not, with the words the card shows.
    #[test]
    fn t11_ac2_still_asks_reads_the_settings_file_as_it_is_now() {
        let account = "[[connectors.accounts]]\nconnector = \"github\"\nlabel = \"work\"\n";
        let settings = crate::tasks::SettingsFile::new("t11-still-asks", account);
        let ask = || still_asks(&settings, "github:work", "github", "issue_write");
        assert_eq!(ask(), Ok(()));
        settings.rewrite(&format!("{account}enabled = false\n"));
        assert_eq!(ask(), Err("github:work is no longer connected".to_owned()));
        settings.rewrite(&format!(
            "{account}\n[connectors.tools.github]\noff = [\"issue_write\"]\n"
        ));
        assert_eq!(ask(), Err("issue_write is switched off".to_owned()));
        assert_eq!(
            still_asks(&settings, "github:work", "gitlab", "issue_write"),
            Err("no connector gitlab".to_owned())
        );
    }

    /// AC-9, R-23: what typed text comes to: a command's card (its step), Chat for a question
    /// or for words that are no command, and the failure's own words otherwise.
    #[test]
    fn typed_text_goes_to_a_card_to_chat_or_says_why_not() {
        let card = || {
            let (step, view) = notice_for(Some(&said(None)), "No task matches", "");
            Ok(Some((step, Some(view))))
        };
        assert!(matches!(typed_route(card()), Typed::Card(..)));
        assert!(matches!(typed_route(Err(Handed::Question)), Typed::Chat));
        assert!(matches!(typed_route(Ok(None)), Typed::Chat));
        assert!(matches!(
            typed_route(Err(Handed::Failed("Groq: offline".into()))),
            Typed::Failed(m) if m == "Groq: offline"
        ));
    }

    /// #617 AC-1: typed text with no Chat to fall back on (a mail thread's follow-up) that ran
    /// past the deadline ends `TooLong` in the command log, and
    /// its trace ends `failed` with the error kind `deadline`; a notice or another failure ends
    /// failed, a card or Chat ends nothing here.
    #[test]
    fn typed_text_past_the_deadline_ends_too_long_with_a_deadline_trace() {
        let late = typed_end(&Typed::Failed(TOO_LONG.into()), Fallback::Error, false);
        assert_eq!(late, (Some(End::TooLong), "failed", Some("deadline")));
        let failed = typed_end(
            &Typed::Failed("Groq: offline".into()),
            Fallback::Error,
            false,
        );
        assert_eq!(failed, (Some(End::Failed), "failed", None));
        let (step, view) = notice_for(Some(&said(None)), "No task matches", "");
        let notice = typed_end(
            &Typed::Card(Box::new(step), Some(Box::new(view))),
            Fallback::Error,
            false,
        );
        assert_eq!(notice, (Some(End::Failed), "failed", None));
        assert_eq!(
            typed_end(&Typed::Chat, Fallback::Error, false),
            (None, "chat", None)
        );
    }

    /// Issue 644 AC-3 (review of PR 649): typed in Chat, a router that failed or ran past the
    /// deadline leaves no command row, since Chat answers the words; its trace still ends
    /// `chat` with the error kind. A no-match notice still ends failed.
    #[test]
    fn issue644_a_router_failure_typed_in_chat_leaves_no_command_row() {
        let late = typed_end(&Typed::Failed(TOO_LONG.into()), Fallback::Chat, false);
        assert_eq!(late, (None, "chat", Some("deadline")));
        let failed = typed_end(
            &Typed::Failed("Groq: offline".into()),
            Fallback::Chat,
            false,
        );
        assert_eq!(failed, (None, "chat", Some("router")));
        let (step, view) = notice_for(Some(&said(None)), "No mail found", "");
        let notice = typed_end(
            &Typed::Card(Box::new(step), Some(Box::new(view))),
            Fallback::Chat,
            false,
        );
        assert_eq!(notice, (Some(End::Failed), "failed", None));
    }

    /// Issue 722, AC-1: typed in the quick sheet after the name, a router that failed or ran
    /// past the deadline leaves no command row either, since Chat answers the words (as typed
    /// in Chat, issue 644); its trace keeps the kind. A no-match notice still ends failed.
    #[test]
    fn issue722_a_router_failure_typed_in_the_sheet_leaves_no_command_row() {
        let sheet = TypedIn::Sheet.fallback();
        assert_eq!(sheet, Fallback::Chat);
        assert_eq!(TypedIn::MailThread.fallback(), Fallback::Error);
        let late = typed_end(&Typed::Failed(TOO_LONG.into()), sheet, false);
        assert_eq!(late, (None, "chat", Some("deadline")));
        let failed = typed_end(&Typed::Failed("Groq: offline".into()), sheet, false);
        assert_eq!(failed, (None, "chat", Some("router")));
        let (step, view) = notice_for(Some(&said(None)), "No task matches", "");
        let notice = typed_end(
            &Typed::Card(Box::new(step), Some(Box::new(view))),
            sheet,
            false,
        );
        assert_eq!(notice, (Some(End::Failed), "failed", None));
    }

    /// Issue 868, AC-3: typed after the name in the quick sheet, a router that failed on words
    /// that name an action is not done: never handed to Chat, which cannot do it. A question, or
    /// text typed in Chat or a mail thread, keeps its way, and the keywords are not even read
    /// then (issue 722 AC-1, issue 644).
    #[test]
    fn issue868_a_failed_router_on_an_action_typed_in_the_sheet_is_not_done() {
        let failed = || Typed::Failed(no_commands_model(ErrorKind::Auth));
        assert!(not_done(TypedIn::Sheet, &failed(), || true));
        assert!(!not_done(TypedIn::Sheet, &failed(), || false));
        let unasked = || -> bool { panic!("the keywords are read only for a failed router") };
        assert!(!not_done(TypedIn::Chat, &failed(), unasked));
        assert!(!not_done(TypedIn::MailThread, &failed(), unasked));
        assert!(!not_done(TypedIn::Sheet, &Typed::Chat, unasked));
        let (step, view) = notice_for(Some(&said(None)), "No task matches", "");
        let card = Typed::Card(Box::new(step), Some(Box::new(view)));
        assert!(!not_done(TypedIn::Sheet, &card, unasked));
    }

    /// Issue 868, AC-1 to AC-3, as the quick sheet's typed path decides with the shipped
    /// keywords: "add buy oat milk to my list" whose router failed (no key for the model for
    /// commands) is a "Not done" card with its row and the reason in its steps; a question whose
    /// router failed still goes to Chat with no row (issue 722, AC-1); no config counts as an
    /// action.
    #[test]
    fn issue868_the_typed_path_shows_not_done_for_an_action_and_chat_for_a_question() {
        let config = hyperme_core::config::Config::default();
        let why = no_commands_model(ErrorKind::Auth);
        let run = |text: &str, config: Option<&hyperme_core::config::Config>, why: &str| {
            let mut said = Said::of(&typed_command(text));
            let found = Err(Handed::Failed(why.to_owned()));
            let out = typed_outcome(config, TypedIn::Sheet, found, &mut said, text);
            (out, said.steps)
        };
        let ((typed, end, outcome, kind), steps) =
            run("add buy oat milk to my list", Some(&config), &why);
        assert!(matches!(
            &typed,
            Typed::Card(_, Some(view)) if view.title == "Commands have no key"
                && view.lines == ["Add one in Settings → AI models → Voice commands"]
        ));
        // #1086 (the owner, "Sí, con botón"): its button opens Settings at the Voice commands
        // key box; "could not start"'s opens Advanced at the Voice commands model.
        assert!(matches!(
            &typed,
            Typed::Card(step, Some(view)) if view.main.as_deref() == Some("Open Settings")
                && view.step == CommandStep::Confirm
                && matches!(**step, Step::Fix { place: "commands", .. })
        ));
        let ((other, ..), _) = run(
            "add buy oat milk to my list",
            Some(&config),
            &no_commands_model(ErrorKind::Other),
        );
        assert!(matches!(
            &other,
            Typed::Card(step, Some(view)) if view.title == "Commands could not start"
                && view.main.as_deref() == Some("Open Settings")
                && matches!(**step, Step::Fix { place: "advanced", .. })
        ));
        assert_eq!(
            (end, outcome, kind),
            (Some(End::Failed), "failed", Some("router"))
        );
        assert_eq!(steps, [format!("Not done: {why}")]);

        // The deadline on an action: took too long, with its row.
        let ((typed, end, outcome, kind), _) =
            run("remind me to call the bank", Some(&config), TOO_LONG);
        assert!(matches!(&typed, Typed::Card(_, Some(view)) if view.title == "Not done"));
        assert_eq!(
            (end, outcome, kind),
            (Some(End::TooLong), "failed", Some("deadline"))
        );

        // Questions, even with an action word in them, still go to Chat with no row (issue 722).
        for question in ["can you explain X?", "how do I add a filter in Excel?"] {
            let ((typed, end, outcome, kind), steps) = run(question, Some(&config), &why);
            assert!(
                matches!(typed, Typed::Failed(_)),
                "Chat answers {question:?} in the box"
            );
            assert_eq!((end, outcome, kind), (None, "chat", Some("router")));
            assert!(steps.is_empty());
        }

        let ((typed, ..), _) = run("can you explain X?", None, &why);
        assert!(
            matches!(typed, Typed::Card(..)),
            "no config: never handed to Chat"
        );

        // A router that worked keeps its way.
        let mut said = Said::of(&typed_command("what is on today?"));
        let (typed, end, ..) = typed_outcome(
            Some(&config),
            TypedIn::Sheet,
            Err(Handed::Question),
            &mut said,
            "what is on today?",
        );
        assert!(matches!(typed, Typed::Chat) && end.is_none());
    }

    /// Issue 868, AC-2: the box gets a card that says why commands could not run and where to
    /// fix it, as the ticket refusals do (the problem as the title, the fix as the line), with
    /// Paste as text for the typed words; another failure (the deadline, the provider's own) is
    /// "Not done" with its words; anything else reaches the box as it came. A dictated command
    /// shows the same reason on one line.
    #[test]
    fn issue868_the_box_gets_a_card_that_says_why_it_was_not_done() {
        let mut typed_said = said(None);
        typed_said.pid = None;
        let card =
            |message: &str| match for_box(Typed::Failed(message.to_owned()), true, &typed_said) {
                Typed::Card(step, Some(view)) => {
                    // The cards that name a place open Settings (#1086); each keeps Paste as text.
                    assert!(matches!(
                        *step,
                        Step::Notice(Some(_)) | Step::Fix { words: Some(_), .. }
                    ));
                    assert_eq!(view.second.as_deref(), Some("Paste as text"));
                    (view.title, view.lines)
                }
                _ => panic!("a not-done failure shows a card"),
            };
        let no_key = no_commands_model(ErrorKind::Auth);
        assert_eq!(
            no_key,
            "Commands have no key: add one in Settings → AI models → Voice commands"
        );
        assert_eq!(
            card(&no_key),
            (
                "Commands have no key".to_owned(),
                vec!["Add one in Settings → AI models → Voice commands".to_owned()]
            )
        );
        assert_eq!(
            card(&no_commands_model(ErrorKind::Other)),
            (
                "Commands could not start".to_owned(),
                vec!["Check Settings → Advanced → Voice commands model".to_owned()]
            )
        );
        assert_eq!(
            card(TOO_LONG),
            ("Not done".to_owned(), vec![TOO_LONG.to_owned()])
        );
        // #1086: a reason that names no place in Settings stays a notice with no button.
        assert!(matches!(
            for_box(Typed::Failed(TOO_LONG.to_owned()), true, &typed_said),
            Typed::Card(step, Some(view)) if view.main.is_none() && matches!(*step, Step::Notice(_))
        ));
        // A provider's own words, which may be long raw text, never reach the card's one line:
        // they stay in the steps (review B of PR 872).
        let raw = "groq: HTTP 429 Too Many Requests: {\"error\":{\"message\":\"Rate limit\"}}";
        assert_eq!(
            card(raw),
            (
                "Not done".to_owned(),
                vec!["See why on the Commands page in Home".to_owned()]
            )
        );
        assert_eq!(
            card(NO_PROVIDERS),
            (
                "No AI model has a key".to_owned(),
                vec!["Add one in Settings → AI models".to_owned()]
            )
        );
        assert!(matches!(
            for_box(Typed::Failed(no_key.clone()), false, &typed_said),
            Typed::Failed(m) if m == no_key
        ));
        assert!(matches!(
            for_box(Typed::Chat, true, &typed_said),
            Typed::Chat
        ));
    }

    /// Issue 868, AC-1 (verifier of PR 872), through a dictated command's own way ([`run`]): a
    /// Commands model that could not be built for its missing key ends the command failed, with
    /// its row, and the pill's reason says so and where to add one.
    #[tokio::test]
    async fn issue868_a_dictated_command_with_no_commands_model_says_why_on_the_pill() {
        let host = stand_in::Host::new(Err(no_commands_model(ErrorKind::Auth)));
        let ran = run(host.clone(), typed_command("add buy oat milk to my list")).await;
        assert_eq!(
            ran,
            Ran::Failed(
                "Commands have no key: add one in Settings → AI models → Voice commands".to_owned()
            )
        );
        let ended: Vec<End> = host.ended.lock().unwrap().iter().map(|e| e.0).collect();
        assert_eq!(ended, [End::Failed]);
        assert!(host.shown.lock().unwrap().is_empty());
    }

    /// Review I of PR 872: a call to `answer` is a question for Chat, decided before anything
    /// is planned through the app.
    #[tokio::test]
    async fn an_answer_call_is_a_question_and_plans_nothing() {
        use hyperme_core::commands::stages::ModelAnswer;
        use hyperme_core::commands::tools::ToolCall;
        let answer = ModelAnswer::Calls(vec![ToolCall {
            name: "answer".to_owned(),
            arguments: serde_json::json!({"question": "what is due today?"}),
        }]);
        let host = stand_in::Host::new(Ok(stand_in::Models {
            fields: stand_in::Model(Some(answer)),
            fields_by_fallback: false,
            joined: false,
        }));
        let command = typed_command("what is due today?");
        let mut said = Said::of(&command);
        assert!(matches!(
            work_out(&host, &command, &mut said).await,
            Err(Handed::Question)
        ));
        assert!(host.acted.lock().unwrap().is_empty());
    }

    /// Issue 868, AC-1 (verifier of PR 872), through [`work_out`]: fields read by the fallback
    /// standing in for the Commands model say so in the command's steps; read by the Commands
    /// model, they say that. A dictated command ([`run`]) shows the card it comes to.
    #[tokio::test]
    async fn issue868_the_stand_in_is_named_in_a_command_s_steps() {
        use hyperme_core::commands::stages::ModelAnswer;
        use hyperme_core::commands::tools::ToolCall;
        for (by_fallback, how) in [
            (true, "Read by the fallback model"),
            (false, "Read by its keywords and the Commands model"),
        ] {
            let answer = ModelAnswer::Calls(vec![ToolCall {
                name: "add_tasks".to_owned(),
                arguments: serde_json::json!({"tasks": [{"title": "Buy oat milk"}]}),
            }]);
            let host = stand_in::Host::new(Ok(stand_in::Models {
                fields: stand_in::Model(Some(answer)),
                fields_by_fallback: by_fallback,
                joined: false,
            }));
            let command = typed_command("add buy oat milk to my list");
            let mut said = Said::of(&command);
            assert!(matches!(
                work_out(&host, &command, &mut said).await,
                Ok(None)
            ));
            assert_eq!(
                host.acted.lock().unwrap()[0].last().map(String::as_str),
                Some(how)
            );
            // Dictated, the command it comes to shows its card (here the stand-in plans
            // nothing, so the "didn't understand" card).
            assert_eq!(run(host.clone(), command.clone()).await, Ran::Taken);
            assert_eq!(host.acted.lock().unwrap().len(), 2);
            assert_eq!(host.shown.lock().unwrap().len(), 1);
            assert!(host.ended.lock().unwrap().is_empty());
            // A notice ("no task matches") is shown and is the end of the command (review J).
            let host = stand_in::Host {
                notice: true,
                ..host
            };
            assert_eq!(run(host.clone(), command).await, Ran::Taken);
            assert_eq!(host.shown.lock().unwrap().len(), 2);
            let ended: Vec<End> = host.ended.lock().unwrap().iter().map(|e| e.0).collect();
            assert_eq!(ended, [End::Failed]);
        }
    }

    /// Issue 868, AC-1: a command whose fields the fallback read, standing in for a Commands
    /// model that could not be built, says so in its steps, as one read after a failure does.
    #[test]
    fn issue868_fields_read_by_the_stand_in_say_so() {
        assert_eq!(
            read_by(true, ReadBy::Commands, true),
            "Read by the fallback model"
        );
        assert_eq!(
            read_by(false, ReadBy::Fallback, false),
            "Read by the fallback model"
        );
        assert_eq!(
            read_by(true, ReadBy::Commands, false),
            "Read by its keywords and the Commands model"
        );
        assert_eq!(
            read_by(false, ReadBy::Commands, false),
            "Read by the Commands model"
        );
    }

    /// Spec 1037, AC-6 and AC-6a (R-5): after a failed joined call, the card's step names the
    /// model that answered: the fallback, or the cleanup model when no fallback is set.
    #[test]
    fn a_rescued_command_names_who_read_it() {
        assert_eq!(
            read_by(true, ReadBy::Fallback, false),
            "Read by the fallback model"
        );
        assert_eq!(
            read_by(true, ReadBy::Cleanup, false),
            "Read by the cleanup model"
        );
    }

    /// R-23: typed text is a command said after the name with no dictation behind it: no
    /// History entry, and Paste as text copies instead of pasting into the app in front.
    #[test]
    fn typed_text_is_a_command_with_no_dictation() {
        let command = typed_command("add a task call the bank");
        assert_eq!(command.text, "add a task call the bank");
        assert_eq!(command.words, "add a task call the bank");
        assert_eq!(command.dictation, None);
        assert_eq!(command.trace_key, None);
    }

    fn spoken_command() -> Command {
        Command {
            text: "add a task to check the mark today".to_owned(),
            words: "Hyper, add a task to check the mark today".to_owned(),
            dictation: Some(7),
            app: Some("TextEdit".to_owned()),
            selection: None,
            left_out: None,
            trace_key: Some(1),
            question: false,
        }
    }

    /// #539 AC-1, AC-5 (R-23 as amended 5 December 2026): words routed by the name or the
    /// command key that the router finds no command in (the model said `just_dictation`, its
    /// answer was refused, or the classifier read them as dictation: all `Ok(None)`) never go
    /// back to be pasted: they get the "didn't understand" card, with the words, Try again (↵)
    /// and Paste as text (⌘↵). Every other answer passes through as it was.
    #[test]
    fn a_spoken_command_not_understood_asks_and_never_pastes() {
        let command = spoken_command();
        let mut heard = said(Some(7));
        heard.words = command.words.clone();
        let Ok((step, Some(card))) = spoken(Ok(None), &command, &heard, false) else {
            panic!("no card for words not understood");
        };
        let Step::Unclear {
            command: kept,
            said: kept_said,
        } = &step
        else {
            panic!("not the didn't-understand step");
        };
        assert_eq!(kept, &command, "Try again works out the same words");
        assert_eq!(kept_said.words, command.words);
        assert_eq!(card.step, CommandStep::Confirm);
        assert_eq!(card.title, "Didn\u{2019}t understand");
        assert!(card.lines.is_empty());
        assert_eq!(card.note.as_deref(), Some(command.words.as_str()));
        assert_eq!(card.main.as_deref(), Some("Try again"));
        assert_eq!(card.second.as_deref(), Some("Paste as text"));
        // ↵ tries again, ⌘↵ pastes, Esc drops: nothing on its own.
        use hyperme_platform::card_keys::CardKey;
        assert_eq!(
            crate::pill::Card::Command(card).keys(0),
            [CardKey::Return, CardKey::CmdReturn, CardKey::Escape]
        );

        // #539 AC-6: the done card's Undo answers ⌘Z only; ↵ does nothing there (style
        // coordinator, 5 December 2026: a plain Undo that still fired on ↵ would repeat the slip).
        assert_eq!(
            crate::pill::Card::Command(done_card("Added", vec!["Check the mark".to_owned()]))
                .keys(0),
            [CardKey::CmdZ, CardKey::Escape]
        );

        // A card, a question and a failure pass through unchanged.
        let (notice_step, notice_view) = notice_for(Some(&heard), "No task", "");
        assert!(matches!(
            spoken(
                Ok(Some((notice_step, Some(notice_view)))),
                &command,
                &heard,
                false
            ),
            Ok((Step::Notice(_), Some(_)))
        ));
        assert!(matches!(
            spoken(Err(Handed::Question), &command, &heard, false),
            Err(Handed::Question)
        ));
        assert!(matches!(
            spoken(Err(Handed::Failed("Groq: offline".into())), &command, &heard, false),
            Err(Handed::Failed(m)) if m == "Groq: offline"
        ));
    }

    /// Spec 922 AC-13 (R-7): with "Let Hyper work things out" on and no fit model, the "didn't
    /// understand" card names the setting, and the rest of it stays; with a fit model, or the
    /// switch off, it is today's.
    #[test]
    fn spec922_words_not_understood_name_the_setting() {
        let command = spoken_command();
        let heard = said(Some(7));
        let card = |needs_model| match spoken(Ok(None), &command, &heard, needs_model) {
            Ok((_, Some(card))) => card,
            _ => panic!("no card"),
        };
        let named = card(true);
        assert_eq!(
            named.lines,
            ["\u{201c}Let Hyper work things out\u{201d} has no model yet"]
        );
        assert!(named.lines[0].chars().count() <= 46, "one line of the card");
        assert_eq!(
            CommandView {
                lines: vec![],
                ..named
            },
            card(false)
        );
    }

    /// #1567 (spec 27 R-30): when the words may mean the selected text and it was not sent, the
    /// card says so in its quiet line, unless it has a line of its own; the steps always do.
    #[test]
    fn a_card_says_that_the_selected_text_was_left_out() {
        let mut command = spoken_command();
        let card = |command: &Command, note: Option<&str>| {
            let heard = Said::of_said(command, None);
            let (step, mut view) = notice_for(Some(&heard), "No task", "");
            view.note = note.map(str::to_owned);
            let Ok((_, Some(view))) = spoken(Ok(Some((step, Some(view)))), command, &heard, false)
            else {
                panic!("no card");
            };
            (view.note, heard.steps)
        };
        assert_eq!(card(&command, None), (None, Vec::new()));
        command.left_out = Some(LeftOut::new("the harbour ledger"));
        let line = SELECTION_LEFT_OUT.to_owned();
        assert_eq!(
            card(&command, None),
            (Some(line.clone()), vec![line.clone()])
        );
        assert_eq!(
            card(&command, Some("Its own")),
            (Some("Its own".to_owned()), vec![line.clone()])
        );
        // "Didn't understand": the words keep the quiet line, and this one stands above it.
        let heard = Said::of_said(&command, None);
        let Ok((_, Some(view))) = spoken(Ok(None), &command, &heard, false) else {
            panic!("no card");
        };
        assert_eq!(view.lines, [line.as_str()]);
        assert_eq!(view.note.as_deref(), Some(command.words.as_str()));
        // Try again, when the words come to a change: its best-guess card says it too.
        let apply = Step::Apply {
            plan: which_report(),
            said: heard.clone(),
            title: "Done".to_owned(),
            lines: vec![],
        };
        let Tried::Card(again) = tried(Ok(Some((apply, None))), &command, &heard, &[], false)
        else {
            panic!("no best-guess card");
        };
        assert_eq!(again.1.note, Some(line));
    }

    /// #1567: only a card with nothing created yet offers the selected text it left out. The
    /// user's key runs the same command with it, once; any other answer lets go of it, and it is
    /// in no row, note or `Debug`.
    #[test]
    fn the_selected_text_goes_by_the_users_key_from_a_card_that_created_nothing() {
        const TEXT: &str = "the harbour ledger";
        let mut command = spoken_command();
        command.left_out = Some(LeftOut::new(TEXT));
        let heard = Said::of_said(&command, None);
        let ticket = || {
            let step = Step::Ticket {
                plan: ticket_plan(),
                said: heard.clone(),
            };
            Ok(Some((step, Some(ticket_card(&ticket_plan(), &heard)))))
        };
        for found in [ticket(), Ok(None)] {
            let Ok((step, Some(view))) = spoken(found, &command, &heard, false) else {
                panic!("no card");
            };
            assert_eq!(view.third.as_deref(), Some(INCLUDE_SELECTION));
            let said = step.said().unwrap();
            assert!(!format!("{said:?} {view:?}").contains(TEXT));
            assert!(!format!("{:?}", log_row(End::Dropped, said, None)).contains(TEXT));
            // A dictation got in the way: its card is only information.
            // It keeps the words when no History entry does, and never the text.
            let mut typed = said.clone();
            typed.dictation = None;
            let (kept, card) = passive(view, Some(&typed));
            assert_eq!(card.third, None);
            assert!(kept.said().is_some_and(|said| said.again.is_none()));

            let Ok((again, said)) = with_text(step) else {
                panic!("nothing to run again");
            };
            assert_eq!(again.selection.as_deref(), Some(TEXT));
            assert_eq!(again.text, command.text);
            assert_eq!(again.left_out, None);
            assert_eq!(said.steps, ["Selected text included, by your key"]);
            // What comes of it neither says the text was left out nor offers it again.
            let Tried::Card(after) = tried(Ok(None), &again, &said, &[], false) else {
                panic!("no card");
            };
            assert!(after.1.third.is_none() && after.1.lines.is_empty());
            assert!(with_text(after.0).is_err());
        }
        // Another card over it ("Writing a draft…") lets go of the text, the command's own too.
        let Ok((mut under, _)) = spoken(Ok(None), &command, &heard, false) else {
            panic!("no card");
        };
        forget_text(&mut under);
        assert!(matches!(&under, Step::Unclear { command, .. } if command.left_out.is_none()));
        assert!(with_text(under).is_err());
        // Any other answer to the card lets go of the text.
        let Ok((step, _)) = spoken(ticket(), &command, &heard, false) else {
            panic!("no card");
        };
        assert!(with_text(without_text(step)).is_err());
        // Try again on "Didn't understand" keeps offering it.
        let Tried::Card(again) = tried(Ok(None), &command, &heard, &[], false) else {
            panic!("no card");
        };
        assert_eq!(again.1.third.as_deref(), Some(INCLUDE_SELECTION));
        // A change to the to-do list saves at once or shows its best guess: never offered.
        let apply = Step::Apply {
            plan: which_report(),
            said: heard.clone(),
            title: "Done".to_owned(),
            lines: vec![],
        };
        let Tried::Card(guess) = tried(Ok(Some((apply, None))), &command, &heard, &[], false)
        else {
            panic!("no best-guess card");
        };
        assert_eq!(guess.1.third, None);
        // Nothing was left out: nothing to offer.
        let Ok((_, Some(plain))) = spoken(ticket(), &spoken_command(), &heard, false) else {
            panic!("no card");
        };
        assert_eq!(plain.third, None);
    }

    /// #1567: Esc while the command runs again stops it where it is: the classifier's request has
    /// no selected text, and the one after it, which has, is never made.
    #[tokio::test(start_paused = true)]
    async fn a_second_run_makes_no_request_once_its_card_went() {
        use std::sync::atomic::{AtomicBool, Ordering};
        let run = |card_for_ms: u64| async move {
            let sent = AtomicBool::new(false);
            let work = async {
                tokio::time::sleep(Duration::from_millis(400)).await;
                sent.store(true, Ordering::SeqCst);
            };
            let gone = tokio::time::sleep(Duration::from_millis(card_for_ms));
            let answered = unless_gone(work, gone).await.is_some();
            (answered, sent.load(Ordering::SeqCst))
        };
        assert_eq!(run(100).await, (false, false));
        assert_eq!(run(1000).await, (true, true));
    }

    /// #539 AC-2 (reviews of #539): Try again never writes: a change that would save at once
    /// shows the best-guess card that waits for ↵, offline saves nothing, words still not
    /// understood come back to the same card, a ticket shows its preview; a question, a failure
    /// and the deadline end the command with their own outcome.
    #[test]
    fn try_again_waits_for_enter_and_never_writes() {
        let command = spoken_command();
        let heard = said(Some(7));
        let card = |t: Tried| match t {
            Tried::Card(card) => card.0,
            Tried::Ended(end, why) => panic!("ended {end:?}: {why}"),
        };
        let apply = Step::Apply {
            plan: which_report(),
            said: heard.clone(),
            title: "Done".to_owned(),
            lines: vec![],
        };
        assert!(matches!(
            card(tried(Ok(Some((apply, None))), &command, &heard, &[], false)),
            Step::Confirm { .. }
        ));
        assert!(matches!(
            card(tried(Ok(None), &command, &heard, &[], false)),
            Step::Unclear { .. }
        ));
        let ticket = Step::Ticket {
            plan: ticket_plan(),
            said: heard.clone(),
        };
        let view = ticket_card(&ticket_plan(), &heard);
        assert!(matches!(
            card(tried(
                Ok(Some((ticket, Some(view)))),
                &command,
                &heard,
                &[],
                false
            )),
            Step::Ticket { .. }
        ));
        let offline = Step::Offline {
            task: task_actions::offline("check the mark", 0, date!(2026 - 12 - 05)),
            said: heard.clone(),
        };
        let ends = |found| match tried(found, &command, &heard, &[], false) {
            Tried::Ended(end, _) => end,
            Tried::Card(_) => panic!("a card"),
        };
        assert_eq!(ends(Ok(Some((offline, None)))), End::Failed);
        assert_eq!(ends(Err(Handed::Question)), End::Dropped);
        assert_eq!(
            ends(Err(Handed::Failed("Groq: offline".into()))),
            End::Failed
        );
        assert_eq!(ends(Err(Handed::Failed(TOO_LONG.into()))), End::TooLong);
    }

    /// #539 AC-3, AC-4: on the "didn't understand" card, Paste as text ends the command
    /// dropped (it pastes only when asked), and so do Esc and the card going by itself, in one
    /// row that keeps the words' History entry.
    #[test]
    fn the_unclear_card_ends_dropped_whichever_way_it_goes() {
        use hyperme_platform::history::CommandOutcome as O;
        let unclear_step = || unclear(spoken_command(), said(Some(7)), false).0;
        assert!(matches!(
            pasting(unclear_step()),
            Ok((_, Some(End::Dropped)))
        ));
        let app = Rows::default();
        let_go(&app, unclear_step());
        let rows = rows(&app);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].outcome, O::Dropped);
        assert_eq!(*app.finished.lock().unwrap(), 0, "History keeps the words");
    }

    /// Spec 12 R-130: the words of a command count while they are held, a copy's too, so Forget waits
    /// until the one that is written to the log is let go of. A count of its own: other tests have
    /// commands at the same time.
    #[test]
    fn words_count_while_they_are_held() {
        static COUNT: AtomicUsize = AtomicUsize::new(0);
        let held = || COUNT.load(Ordering::SeqCst);
        let on_the_card = Said {
            alive: Alive::one_of(&COUNT),
            ..said(None)
        };
        let to_the_log = on_the_card.alive.clone();
        assert_eq!(held(), 2);
        let next = Said {
            tool: String::new(),
            ..on_the_card
        };
        assert_eq!(held(), 2);
        drop(next);
        assert_eq!(held(), 1);
        drop(to_the_log);
        assert_eq!(held(), 0);
    }

    pub(crate) fn said(dictation: Option<i64>) -> Said {
        Said {
            words: "Hyper, done with the report".to_owned(),
            pid: Some(42),
            dictation,
            tool: "finish_task".to_owned(),
            text: "done with the report".to_owned(),
            label: "Task done",
            class: "local",
            fields: None,
            field: None,
            steps: vec![],
            link: None,
            trace_key: Some(1_795_000_000_000_001),
            retry_of: None,
            account: None,
            again: None,
            alive: Alive::default(),
            agent: None,
        }
    }

    /// The rows a command writes, as `ended` would hand them to the history, and the words
    /// let go of.
    #[derive(Default)]
    struct Rows {
        rows: std::sync::Mutex<Vec<hyperme_platform::history::NewCommand>>,
        finished: std::sync::Mutex<usize>,
        /// What Chat is told of a change the agent prepared, as it is told.
        told: std::sync::Mutex<Vec<String>>,
    }

    impl Ends for Rows {
        fn end(&self, end: End, said: &Said, undo: Option<Undo>) {
            self.rows.lock().unwrap().push(log_row(end, said, undo));
            if let Some(prepared) = &said.agent {
                self.tell(prepared);
            }
        }
        fn finish(&self, _: &Said) {
            *self.finished.lock().unwrap() += 1;
        }
        fn tell(&self, prepared: &Prepared) {
            self.told.lock().unwrap().push(prepared.sentence());
        }
    }

    fn rows(app: &Rows) -> Vec<hyperme_platform::history::NewCommand> {
        app.rows.lock().unwrap().clone()
    }

    /// Spec 381 AC-1, AC-6, R-2, R-32: a Draft's card let go of (Esc) ends dropped in one row
    /// that holds the button, the label and the account, and no mail; a failed one ends failed;
    /// once saved (its row already written) it writes none.
    #[test]
    fn a_draft_card_let_go_of_ends_dropped_with_no_mail() {
        use crate::mail_draft::{DraftCard, Step as Mail, Target};
        let target = Target {
            account: "google:personal".to_owned(),
            thread: "t9".to_owned(),
            chat: None,
        };
        let card = DraftCard {
            target: target.clone(),
            connector: "google".to_owned(),
            fields: hyperme_core::mail::draft::ReplyFields {
                to: vec!["alex@example.test".to_owned()],
                subject: "Re: Invoice 1042".to_owned(),
                reply_to_message_id: Some("m-2".to_owned()),
                reply_to_differs: None,
            },
            body: "Hi Alex, we pay on [date].".to_owned(),
            original: "Hi Alex, we pay on [date].".to_owned(),
            thread: Vec::new(),
            deep: None,
        };
        let app = Rows::default();
        let said = crate::mail_draft::said(&target);
        let_go(
            &app,
            Step::Mail {
                step: Mail::Card(Box::new(card)),
                said: Some(said.clone()),
            },
        );
        let_go(
            &app,
            Step::Mail {
                step: Mail::Failed(target),
                said: Some(said),
            },
        );
        let_go(
            &app,
            Step::Mail {
                step: Mail::Saved(None),
                said: None,
            },
        );
        let rows = rows(&app);
        assert_eq!(rows.len(), 2);
        assert_eq!(
            rows.iter().map(|r| r.outcome).collect::<Vec<_>>(),
            [
                hyperme_platform::history::CommandOutcome::Dropped,
                hyperme_platform::history::CommandOutcome::Failed
            ]
        );
        let row = &rows[0];
        assert_eq!(row.said.as_deref(), Some("Draft"));
        assert_eq!(
            (row.label.as_str(), row.tool.as_str()),
            ("Draft reply", "create_draft")
        );
        assert_eq!(row.account.as_deref(), Some("google:personal"));
        assert!(row.field.is_none() && row.fields.is_none() && row.link.is_none());
        let all = format!("{rows:?}");
        assert!(!all.contains("Invoice") && !all.contains("alex@"), "{all}");
        assert_eq!(*app.finished.lock().unwrap(), 0);
    }

    fn ticket_plan() -> TicketPlan {
        TicketPlan {
            connector: "github".to_owned(),
            server: "issues".to_owned(),
            tool: "issue_write".to_owned(),
            preview: crate::event_card::preview_for(
                "github:work",
                "issue_write",
                &serde_json::json!({"title": "Login bug"}),
            ),
            place: "GitHub · octo-org/rocket".to_owned(),
            destination: "octo-org/rocket".to_owned(),
            flag: None,
            created: Default::default(),
            check_in: "the repository".to_owned(),
        }
    }

    /// Spec 382 AC-15, R-21: a Linear ticket asks its mirror job to run once; a GitHub ticket
    /// asks for nothing, as in 0.2.
    #[test]
    fn only_a_linear_ticket_asks_for_a_pull() {
        let text = include_str!("../../../crates/hyperme-core/src/config/default-config.toml");
        let text = format!(
            "{text}\n[[connectors.accounts]]\nconnector = \"github\"\nlabel = \"work\"\n\
             default_repo = \"octo-org/rocket\"\n\n[[connectors.accounts]]\nconnector = \"linear\"\n\
             label = \"test\"\nfeatures = [\"linear\", \"linear.write\"]\n\
             default_destination = \"MOB\"\ndestinations = [{{ id = \"MOB\", name = \"Mobile\" }}]\n"
        );
        let config =
            hyperme_core::config::Config::parse(&text, std::path::Path::new("config.toml"))
                .unwrap();
        let registry =
            hyperme_core::connector_settings::registry(None, &config.connectors).unwrap();
        let plan = |tracker: &str| {
            ticket::plan(
                &serde_json::json!({"title": "X", "tracker": tracker}),
                &registry,
                &config.connectors,
            )
            .unwrap()
        };
        let job_after = |plan: TicketPlan| {
            hyperme_core::sync::job_after_ticket(&registry, &plan.connector, &plan.server)
        };
        assert_eq!(
            job_after(plan("Linear")).as_deref(),
            Some("sync:linear-linear")
        );
        assert_eq!(job_after(plan("GitHub")), None);
    }

    fn issue(identifier: &str, url: Option<&str>) -> SimilarIssue {
        SimilarIssue {
            identifier: identifier.to_owned(),
            title: format!("Issue {identifier}"),
            url: url.map(str::to_owned),
        }
    }

    /// Spec 382 AC-17, AC-18, R-28, R-29: the list fills the card with its links kept by the
    /// app; a slow, skipped or failed search gives the quiet line; no match changes nothing.
    #[test]
    fn similar_issues_fill_the_card() {
        let card = ticket_card(&ticket_plan(), &said(Some(1)));
        let found = vec![
            issue("MOB-31", Some("https://linear.app/example/issue/MOB-31/x")),
            issue("MOB-17", None),
        ];
        let (view, links) = with_similar(card.clone(), Some(found)).unwrap();
        assert_eq!(view.similar.len(), 2);
        assert_eq!(view.similar[0].identifier, "MOB-31");
        assert!(view.similar[0].link && !view.similar[1].link);
        assert_eq!(view.lines, card.lines, "the card's own lines stay");
        assert_eq!(view.note, None);
        assert_eq!(
            links,
            [
                Some("https://linear.app/example/issue/MOB-31/x".to_owned()),
                None
            ]
        );
        let (quiet, links) = with_similar(card.clone(), None).unwrap();
        assert_eq!(quiet.note.as_deref(), Some(similar::COULD_NOT_CHECK));
        assert!(quiet.similar.is_empty() && links.is_empty());
        // #1567: it never takes the place of the line that the selected text was left out.
        let mut told = card.clone();
        told.note = Some(SELECTION_LEFT_OUT.to_owned());
        let (told, _) = with_similar(told, None).unwrap();
        assert_eq!(told.note.as_deref(), Some(SELECTION_LEFT_OUT));
        assert!(with_similar(card, Some(Vec::new())).is_none());
    }

    /// Spec 382 AC-18, R-29: a search held for 3 s is cut off at 1.5 s and its late answer is
    /// never read; a failing one gives the quiet line at once.
    #[tokio::test(start_paused = true)]
    async fn a_slow_search_is_cut_off() {
        let slow = async {
            tokio::time::sleep(Duration::from_secs(3)).await;
            Some(vec![issue("MOB-1", None)])
        };
        let started = tokio::time::Instant::now();
        let found = within(slow, std::future::pending(), similar::CUT_OFF).await;
        assert_eq!(found, Some(None));
        assert_eq!(started.elapsed(), similar::CUT_OFF);
        let failed = within(async { None }, std::future::pending(), similar::CUT_OFF).await;
        assert_eq!(failed, Some(None));
        let quick = within(
            async { Some(vec![issue("MOB-2", None)]) },
            std::future::pending(),
            similar::CUT_OFF,
        )
        .await;
        assert_eq!(quick, Some(Some(vec![issue("MOB-2", None)])));
    }

    /// Spec 382 AC-18, AC-21, R-29, R-31: when the card goes first (↵, Esc, or an edit that
    /// shows a new card with its own search), the search is dropped and its answer, arriving
    /// later, changes nothing.
    #[tokio::test(start_paused = true)]
    async fn a_search_is_dropped_when_its_card_goes() {
        let answered = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let late = {
            let answered = answered.clone();
            async move {
                tokio::time::sleep(Duration::from_millis(800)).await;
                answered.store(true, std::sync::atomic::Ordering::SeqCst);
                Some(vec![issue("MOB-3", None)])
            }
        };
        let gone = tokio::time::sleep(Duration::from_millis(200));
        assert_eq!(within(late, gone, similar::CUT_OFF).await, None);
        tokio::time::sleep(Duration::from_secs(2)).await;
        assert!(
            !answered.load(std::sync::atomic::Ordering::SeqCst),
            "the dropped search never finished"
        );
    }

    /// Spec 382 R-16a, AC-10: a tracker picked rather than named puts "GitHub · owner/name,
    /// last used" on the first line, in the attention colour; a named one keeps the preview's
    /// lines, as in 0.2.
    #[test]
    fn a_picked_tracker_is_flagged_on_the_card() {
        let mut plan = ticket_plan();
        plan.preview
            .lines
            .insert(0, ("Repository".to_owned(), "octo-org/rocket".to_owned()));
        let plain = ticket_card(&plan, &said(Some(1)));
        assert_eq!(plain.lines[0], "Repository: octo-org/rocket");
        assert_eq!(plain.attention, None);
        plan.flag = Some("last used");
        let flagged = ticket_card(&plan, &said(Some(1)));
        assert_eq!(flagged.lines[0], "GitHub · octo-org/rocket, last used");
        assert_eq!(flagged.lines[1], "Title: Login bug");
        assert_eq!(flagged.attention, Some(0));
    }

    /// Review of PR 365 (AC-13): every way the runtime lets go of a card (Esc, a new dictation
    /// taking its place, the busy card parked, the end of the done card's time) goes through
    /// `dropped`, and each step ends in exactly one row with its outcome; a notice's command
    /// had already ended, so it adds none, nor does a parked card dropped later.
    #[test]
    fn every_card_that_goes_ends_in_exactly_one_row() {
        use hyperme_platform::history::CommandOutcome as O;
        let app = Rows::default();
        let task = task_actions::offline("call the dentist", 0, date!(2026 - 11 - 27));
        let cases: Vec<(Step, Option<O>)> = vec![
            (
                Step::Apply {
                    plan: which_report(),
                    said: said(None),
                    title: "Done".to_owned(),
                    lines: vec![],
                },
                Some(O::Dropped),
            ),
            (
                Step::Offline {
                    task,
                    said: said(None),
                },
                Some(O::Dropped),
            ),
            (
                Step::Choose {
                    plan: which_report(),
                    said: said(None),
                },
                Some(O::Dropped),
            ),
            (
                Step::Confirm {
                    plan: which_report(),
                    said: said(None),
                },
                Some(O::Dropped),
            ),
            (
                Step::Ticket {
                    plan: ticket_plan(),
                    said: said(None),
                },
                Some(O::Dropped),
            ),
            (
                Step::Done {
                    undo: None,
                    said: said(None),
                    confirmed: false,
                },
                Some(O::Done),
            ),
            (
                Step::Done {
                    undo: None,
                    said: said(None),
                    confirmed: true,
                },
                Some(O::Confirmed),
            ),
            (Step::Undone { said: said(None) }, Some(O::Undone)),
            (Step::Notice(Some(said(None))), None),
            (Step::Notice(None), None),
        ];
        for (step, outcome) in cases {
            let before = rows(&app).len();
            let name = format!("{:?}", outcome);
            let_go(&app, step);
            let after = rows(&app);
            match outcome {
                Some(o) => {
                    assert_eq!(after.len(), before + 1, "{name}");
                    assert_eq!(after.last().unwrap().outcome, o);
                    assert_eq!(after.last().unwrap().trace_key, Some(1_795_000_000_000_001));
                }
                None => assert_eq!(after.len(), before, "{name}"),
            }
        }
        // A card a dictation got in the way of: its step ends now, and the parked card it
        // leaves adds no second row when it goes.
        let before = rows(&app).len();
        let view = choose_card(&which_report(), &said(None));
        let_go(
            &app,
            Step::Confirm {
                plan: which_report(),
                said: said(None),
            },
        );
        let (parked, _) = passive(view, Some(&said(None)));
        let_go(&app, parked);
        assert_eq!(rows(&app).len(), before + 1);
        // Only a done command lets its words' History row go.
        assert_eq!(*app.finished.lock().unwrap(), 2);
    }

    /// Review of PR 365 (AC-13): Paste as text ends a best guess, choice or preview dropped,
    /// an undone command undone, and adds nothing for a notice; a ticket made ends confirmed,
    /// one not made failed.
    #[test]
    fn paste_as_text_and_tickets_end_as_they_should() {
        let ends = |step| pasting(step).map(|(_, end)| end).ok();
        assert_eq!(
            ends(Step::Confirm {
                plan: which_report(),
                said: said(None)
            }),
            Some(Some(End::Dropped))
        );
        assert_eq!(
            ends(Step::Choose {
                plan: which_report(),
                said: said(None)
            }),
            Some(Some(End::Dropped))
        );
        assert_eq!(
            ends(Step::Ticket {
                plan: ticket_plan(),
                said: said(None)
            }),
            Some(Some(End::Dropped))
        );
        assert_eq!(
            ends(Step::Undone { said: said(None) }),
            Some(Some(End::Undone))
        );
        assert_eq!(ends(Step::Notice(Some(said(None)))), Some(None));
        assert_eq!(ends(Step::Notice(None)), None);
        assert_eq!(Made::Created(None).end(), End::Confirmed);
        assert_eq!(Made::Not("timed out".to_owned()).end(), End::Failed);
    }

    /// Review of PR 365 (AC-6): a retry is always behind ↵; offline or a notice ends it at once
    /// in a row; plain words make no row; a retried ticket says it may exist already.
    #[test]
    fn a_retry_waits_for_enter_and_warns_of_a_second_ticket() {
        let open = vec![];
        let apply = Some((
            Step::Apply {
                plan: which_report(),
                said: said(None),
                title: "Done".to_owned(),
                lines: vec![],
            },
            None,
        ));
        assert!(matches!(
            for_retry(apply, &open, false),
            Retried::Card(card) if matches!(card.0, Step::Confirm { .. }) && card.1.note.is_none()
        ));
        // Spec 27, R-11: the day that Hyper worked out is said on this card too.
        let mut worked_out = said(None);
        worked_out.steps.push(WORKED_OUT.to_owned());
        let apply = Some((
            Step::Apply {
                plan: which_report(),
                said: worked_out,
                title: "Done".to_owned(),
                lines: vec![],
            },
            None,
        ));
        assert!(matches!(
            for_retry(apply, &open, false),
            Retried::Card(card) if card.1.note.as_deref() == Some(WORKED_OUT)
        ));
        let task = task_actions::offline("call the dentist", 0, date!(2026 - 11 - 27));
        assert!(matches!(
            for_retry(
                Some((
                    Step::Offline {
                        task,
                        said: said(None)
                    },
                    None
                )),
                &open,
                false
            ),
            Retried::Ended(End::Failed, _)
        ));
        let (notice, card) = notice_for(None, "No task", "No open task matches");
        assert!(matches!(
            for_retry(Some((notice, Some(card))), &open, false),
            Retried::Ended(End::Failed, _)
        ));
        assert!(matches!(for_retry(None, &open, false), Retried::Nothing(_)));
        let ticket = || {
            let plan = ticket_plan();
            let card = ticket_card(&plan, &said(None));
            Some((
                Step::Ticket {
                    plan,
                    said: said(None),
                },
                Some(card),
            ))
        };
        let Retried::Card(found) = for_retry(ticket(), &open, true) else {
            panic!("a ticket retry shows its preview");
        };
        assert_eq!(
            found.1.lines[0],
            "This ticket may already exist: check the repository first"
        );
        let Retried::Card(found) = for_retry(ticket(), &open, false) else {
            panic!("a ticket shows its preview");
        };
        assert!(!found.1.lines[0].contains("may already exist"));
    }

    /// The task store and the "Today changed" calls a command makes, beside its rows. Its
    /// folder goes when it does.
    struct Writes {
        rows: Rows,
        store: Arc<SqliteTaskStore>,
        changes: std::sync::atomic::AtomicUsize,
        wrote: std::sync::Mutex<Vec<TaskId>>,
        dir: std::path::PathBuf,
    }

    impl Writes {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir()
                .join(format!("hyperme-voice-tasks-{}-{name}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            let store = Arc::new(SqliteTaskStore::open(&dir.join("tasks.sqlite3")).unwrap());
            Writes {
                rows: Rows::default(),
                store,
                changes: Default::default(),
                wrote: Default::default(),
                dir,
            }
        }
        fn changes(&self) -> usize {
            self.changes.load(std::sync::atomic::Ordering::SeqCst)
        }
    }

    impl Drop for Writes {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    impl Ends for Writes {
        fn end(&self, end: End, said: &Said, undo: Option<Undo>) {
            self.rows.end(end, said, undo);
        }
        fn finish(&self, said: &Said) {
            self.rows.finish(said);
        }
        fn tell(&self, prepared: &Prepared) {
            self.rows.tell(prepared);
        }
    }

    impl TaskWrites for Writes {
        fn tasks(&self) -> Result<(Arc<SqliteTaskStore>, hyperme_core::tasks::DayRules), String> {
            Ok((self.store.clone(), hyperme_core::tasks::DayRules::default()))
        }
        fn today_changed(&self) {
            self.changes
                .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        }
        fn wrote(&self, ids: &[TaskId]) {
            self.wrote.lock().unwrap().extend(ids);
        }
    }

    fn add_today(title: &str) -> Plan {
        use hyperme_core::commands::task_actions::AddTask;
        let (_, today) = now(&hyperme_core::tasks::DayRules::default());
        Plan {
            worked_out: false,
            change: Change::Add(vec![AddTask {
                title: title.to_owned(),
                notes: None,
                day: Some(today),
                due: None,
                remind: None,
                after: None,
            }]),
            questions: Vec::new(),
        }
    }

    /// Spec 391, R-12; spec 92, R-21 (owner's live check, 5 December 2026): a task a command
    /// saves, and its ⌘Z, each tell the app Today changed once, so Home's dot and the mark on
    /// Hyper follow; a write that fails tells nothing.
    #[test]
    fn a_saved_task_and_its_undo_tell_today_changed() {
        use hyperme_platform::history::CommandOutcome as O;
        let app = Writes::new("save");
        let (step, _) = tauri::async_runtime::block_on(save(
            &app,
            add_today("Check the mark"),
            said(None),
            "Added".to_owned(),
            vec!["Check the mark".to_owned()],
            false,
        ));
        assert_eq!(app.changes(), 1, "saved: Today changed");
        let Step::Done {
            undo,
            said: words,
            confirmed,
        } = step
        else {
            panic!("a saved task gives the done card");
        };
        let (step, _) = tauri::async_runtime::block_on(undo_done(&app, undo, words, confirmed));
        assert!(matches!(step, Step::Undone { .. }));
        assert_eq!(app.changes(), 2, "undone: Today changed again");
        let open = tauri::async_runtime::block_on(app.store.open()).unwrap();
        assert!(open.is_empty(), "the undone add is gone");

        let missing = Plan {
            worked_out: false,
            change: Change::Finish {
                task: Pick::Task(9_999),
                how: hyperme_core::tasks::Finish::Done,
            },
            questions: Vec::new(),
        };
        let (step, _) = tauri::async_runtime::block_on(save(
            &app,
            missing,
            said(None),
            "Done".to_owned(),
            Vec::new(),
            false,
        ));
        assert!(matches!(step, Step::Notice(_)));
        assert_eq!(app.changes(), 2, "not saved: nothing changed");
        assert_eq!(rows(&app.rows).last().unwrap().outcome, O::Failed);
    }

    /// A change the agent prepared for "Mira cuándo es la revisión del coche…", in its chat 3, turn 7.
    fn prepared_todo(spanish: bool) -> (Step, CommandView) {
        let mut plan = add_today("Car's check-up");
        let Change::Add(tasks) = &mut plan.change else {
            unreachable!("a new to-do");
        };
        tasks[0].day = Some(date!(2027 - 01 - 11));
        let line = |label: &str, value: &str| (label.to_owned(), value.to_owned());
        let todo = hyperme_core::agent::change::Todo {
            plan,
            lines: vec![
                line("When", "Mon 11 Jan"),
                line(
                    "Hyper took the day from",
                    "\"Dentist, Nora\", Tue 12 Jan (work)",
                ),
                line("Time chosen by Hyper", ""),
            ],
            start: None,
        };
        prepared_card(change::Made::Todo(Box::new(todo)), prepared_by(spanish))
    }

    fn prepared_by(spanish: bool) -> Prepared {
        Prepared {
            thread: 3,
            turn: 7,
            hold: 0,
            since: crate::agent::Since {
                keys: Some(4),
                dictations: 0,
            },
            spanish,
            shown: None,
            ended: None,
        }
    }

    /// Spec 922 AC-24, R-22 (slice 7, decisions 7 and 10): the card of an event the agent prepared is whole and
    /// takes no answer in its first half second, nor its keys after an early one; closed, Chat says so, and
    /// the row holds its title and when it is, and not where the day came from.
    #[test]
    fn an_event_goes_the_way_of_a_to_do() {
        use hyperme_core::commands::event::Clashes;
        let args = serde_json::json!({
            "summary": "Lucía", "startTime": "2027-01-07T17:30:00",
            "endTime": "2027-01-07T18:00:00", "notificationLevel": "NONE",
        });
        let mut preview = crate::event_card::preview_for("google:work", CREATE_EVENT, &args);
        preview.lines[1].1 = "Thu 7 Jan 2027, 17:30–18:00".to_owned();
        let took = "\"Dentist, Nora\" (personal)".to_owned();
        preview
            .lines
            .push(("Hyper took the day from".to_owned(), took));
        let plan = EventPlan {
            connector: "google".to_owned(),
            server: "calendar".to_owned(),
            tool: CREATE_EVENT.to_owned(),
            preview,
            clashes: Clashes::Checking,
        };
        let (step, card) = prepared_card(change::Made::Event(Box::new(plan)), prepared_by(false));
        assert!(card.whole && card.second.is_none());
        // The clash read that ends late changes its own line alone.
        let filled = crate::event_card::refill(card, &Clashes::Checking, &Clashes::NotChecked);
        assert!(filled.whole);
        let took = "Hyper took the day from: \"Dentist, Nora\" (personal)";
        assert_eq!(filled.lines[2..], [took, "Clashes not checked"]);

        let shown = std::time::Instant::now();
        let mut command = crate::pill::CommandSlot::default();
        let (serial, _) = command.arm(step);
        command.step_for_mut(serial).unwrap().shows(shown);
        assert!(answered(&mut command, serial, shown).is_err());
        let since = command.step().unwrap().prepared().unwrap().since;
        assert!(!since.nothing_until(since), "as if a key had gone down");
        let later = shown + Duration::from_millis(500);
        let Ok(Some(step)) = answered(&mut command, serial, later) else {
            panic!("the event waits for its answer");
        };

        let app = Writes::new("agents-event");
        let_go(&app, step);
        let told = std::mem::take(&mut *app.rows.told.lock().unwrap());
        assert_eq!(told, ["The card closed. Nothing was added."]);
        let row = rows(&app.rows).remove(0);
        assert_eq!((row.tool.as_str(), &row.said), (CREATE_EVENT, &None));
        let field = "Lucía · Thu 7 Jan 2027, 17:30–18:00";
        assert_eq!(row.field.as_deref(), Some(field));
        assert!(!format!("{row:?}").contains("Nora"));
    }

    /// Spec 922 AC-29 (slice 7, decision 3): a reply the agent prepared is today's draft, still to
    /// be written, from that one thread and the user's messages alone: no earlier turn, no answer. What
    /// Chat and the row keep of it holds no mail.
    #[test]
    fn a_draft_goes_the_way_of_a_to_do() {
        use crate::mail_draft::Step as Mail;
        let reply = hyperme_core::agent::change::Reply {
            account: "google:work".to_owned(),
            thread: "t9".to_owned(),
            messages: vec!["Any news from Nora?".to_owned(), "Tell her yes".to_owned()],
            sender: Default::default(),
        };
        let (step, _) = prepared_card(change::Made::Reply(Box::new(reply)), prepared_by(false));
        assert!(step.runs_first(), "nothing is written yet");
        let Step::Mail {
            step: Mail::Start(target),
            ..
        } = &step
        else {
            panic!("a draft starts as Chat's do");
        };
        assert_eq!(
            (target.account.as_str(), &*target.thread),
            ("google:work", "t9")
        );
        let chat = target.chat.as_ref().unwrap();
        assert_eq!((chat.thread, chat.agent), (3, true));
        assert_eq!(chat.words, "Any news from Nora?\n\nTell her yes");
        assert!(chat.earlier.is_empty() && !chat.second);

        let app = Writes::new("agents-draft");
        let_go(&app, step);
        let told = std::mem::take(&mut *app.rows.told.lock().unwrap());
        assert_eq!(told, ["The card closed. Nothing was added."]);
        let row = rows(&app.rows).remove(0);
        assert_eq!(
            (row.tool.as_str(), row.said.as_deref()),
            ("create_draft", Some("Draft"))
        );
        assert_eq!((row.field, row.fields), (None, None));
    }

    /// Spec 922 AC-25: a line with no value shows its label alone, and the card is drawn whole. The rest of
    /// it is read on the screen (e2e::agent_todo_from_event).
    #[test]
    fn a_prepared_card_is_whole() {
        let (_, card) = prepared_todo(false);
        assert_eq!(card.lines.last().unwrap(), "Time chosen by Hyper");
        assert!(card.whole);
    }

    /// Spec 922 AC-24a (R-32a): the card of a to-do with a reminder says when, and to check it. Save keeps that reminder, the done card says it as a command's
    /// does, and Undo takes it away with the to-do.
    #[test]
    fn a_prepared_reminder_is_saved_as_its_card_says() {
        let app = Writes::new("agents-reminder");
        let his = "Recuérdame el check-up el viernes";
        let around = change::Around {
            his: &change::His::new(his, Vec::new()),
            seen: &hyperme_core::agent::seen::Seen::default(),
            now: time::macros::datetime!(2999-01-02 12:00 UTC).to_utc(),
            zone: &AppClock,
            rules: &hyperme_core::tasks::DayRules::default(),
        };
        let asked = serde_json::json!({"title": "check-up", "remind": "2999-01-04"});
        let made = change::todo(&asked, &around).unwrap();
        let made = change::Made::Todo(Box::new(made));
        let (step, card) = prepared_card(made, prepared_by(true));
        assert_eq!(
            card.lines,
            [
                "Check-up",
                "Reminder: Fri 4, 09:00",
                "Hyper worked out when. Check it."
            ]
        );

        let Step::Confirm { plan, said } = step else {
            panic!("a change waits for its answer");
        };
        let open = || tauri::async_runtime::block_on(app.store.open()).unwrap();
        assert!(open().is_empty());
        let lines = describe(&plan.change, &[]);
        let save = save(&app, plan, said, "Added".to_owned(), lines, true);
        let (step, card) = tauri::async_runtime::block_on(save);
        assert_eq!(card.lines, ["Check-up · reminder Fri 4 Jan, 09:00"]);
        let at = Reminder::on(date!(2999 - 01 - 04), time!(9:00), &AppClock);
        assert_eq!(
            open()[0].remind.map(|kept| kept.instant()),
            Some(at.instant())
        );
        let Step::Done { undo, .. } = step else {
            panic!("not saved");
        };
        tauri::async_runtime::block_on(take_back(&app, undo.unwrap())).unwrap();
        assert!(open().is_empty());
    }

    /// Spec 922 AC-24 (slice 7, decision 7): an answer in the first half second of the card of a change
    /// takes nothing and starts it again, so the second click of a double one saves nothing either; nor
    /// does one before the card is on screen. A ready command's best guess is answered at once.
    #[test]
    fn an_answer_in_the_first_half_second_does_nothing() {
        let shown = std::time::Instant::now();
        let at = |ms| shown + Duration::from_millis(ms);
        let mut command = crate::pill::CommandSlot::default();
        let (serial, _) = command.arm(prepared_todo(false).0);
        assert!(answered(&mut command, serial, shown).is_err(), "not shown");
        command.step_for_mut(serial).unwrap().shows(shown);
        for early in [499, 600, 1099] {
            assert!(answered(&mut command, serial, at(early)).is_err());
        }
        assert!(matches!(
            answered(&mut command, serial + 1, at(1200)),
            Ok(None)
        ));
        let taken = answered(&mut command, serial, at(1599));
        assert!(matches!(taken, Ok(Some(Step::Confirm { .. }))));

        let (serial, _) = command.arm(Step::Confirm {
            plan: add_today("Call the bank"),
            said: said(None),
        });
        assert!(matches!(answered(&mut command, serial, shown), Ok(Some(_))));
    }

    /// Spec 922 R-22 (slice 7, decision 10): the row holds the to-do, added or not, and never what the user
    /// asked nor the line that says where the day came from, whose words are not theirs.
    #[test]
    fn an_agents_row_holds_no_source_line() {
        let app = Writes::new("agents-row");
        let_go(&app, prepared_todo(false).0);
        let closed = rows(&app.rows).remove(0);
        assert_eq!(closed.field.as_deref(), Some("Car's check-up"));
        assert_eq!(closed.said, None);
        app.rows.rows.lock().unwrap().clear();
        let (Step::Confirm { plan, said }, _) = prepared_todo(false) else {
            panic!("a change waits for its answer");
        };
        let lines = describe(&plan.change, &[]);
        let save = save(&app, plan, said, "Added".to_owned(), lines, true);
        let (step, _) = tauri::async_runtime::block_on(save);
        let_go(&app, step);
        let rows = rows(&app.rows);
        let [row] = &rows[..] else {
            panic!("one row: {rows:?}");
        };
        assert_eq!(row.tool, "add_tasks");
        assert_eq!(row.said, None);
        assert_eq!(row.field.as_deref(), Some("Car's check-up · Mon 11 Jan"));
        assert!(row.undo.is_some());
        let whole = format!("{row:?}");
        assert!(
            !whole.contains("Nora") && !whole.contains("Dentist"),
            "{whole}"
        );
    }

    /// Spec 922 R-22, AC-23 (slice 7, decision 10): Chat says how each change ended: its card went;
    /// another was open; it could not be written, and why; it was added, said as soon as it is; and ⌘Z.
    #[test]
    fn each_ending_has_its_sentence() {
        let app = Writes::new("agents-endings");
        let told = || std::mem::take(&mut *app.rows.told.lock().unwrap());
        for (spanish, went, another) in [
            (
                false,
                "The card closed. Nothing was added.",
                "Nothing was added: another card was open. Ask me again.",
            ),
            (
                true,
                "La tarjeta se cerró. No se ha añadido nada.",
                "No se ha añadido nada: había otra tarjeta abierta. Pídemelo otra vez.",
            ),
        ] {
            let_go(&app, prepared_todo(spanish).0);
            assert_eq!(told(), [went]);
            let_go(&app, prepared_todo(spanish).0.behind_another());
            assert_eq!(told(), [another]);
        }

        let mut draft = prepared_by(true);
        draft.ended = Some(Ended::Saved);
        assert_eq!(draft.sentence(), "El borrador se ha guardado.");
        let mut again = prepared_by(false);
        again.ended = Some(Ended::SignedInAgain);
        assert_eq!(
            again.sentence(),
            "Nothing was added: one of this chat's accounts was signed in again."
        );

        let (Step::Confirm { plan, said }, _) = prepared_todo(false) else {
            panic!("a change waits for its answer");
        };
        let (Step::Confirm { said: spanish, .. }, _) = prepared_todo(true) else {
            panic!("a change waits for its answer");
        };
        failed(&app, &spanish, "Not saved", "Daily tasks are off");
        let elsewhere = "No se ha añadido nada. El motivo está en la tarjeta.";
        assert_eq!(told(), [elsewhere]);
        failed(&app, &said, "Not saved", "The list is full.");
        assert_eq!(told(), ["Nothing was added: the list is full."]);
        let (step, card) = failed(&app, &said, "Not saved", "Daily tasks are off");
        assert_eq!(told(), ["Nothing was added: daily tasks are off."]);
        assert!(matches!(step, Step::Notice(None)) && card.second.is_none());

        let lines = describe(&plan.change, &[]);
        let save = save(&app, plan, said, "Added".to_owned(), lines, true);
        let (step, _) = tauri::async_runtime::block_on(save);
        assert_eq!(told(), ["It was added."], "before its done card goes");
        let Step::Done {
            undo,
            said,
            confirmed,
        } = step
        else {
            panic!("a saved to-do gives the done card");
        };
        let undone = undo_done(&app, undo, said, confirmed);
        let (step, card) = tauri::async_runtime::block_on(undone);
        assert_eq!(told(), ["You undid it."]);
        assert_eq!((card.title.as_str(), &card.second), ("Undone", &None));
        let_go(&app, step);
        assert!(told().is_empty(), "it has ended once");
    }

    /// #1567: a task saved at once shows no card before "Added", so that card says the selected
    /// text was left out; after a card that said it, "Added" does not say it again.
    #[test]
    fn a_task_saved_at_once_says_the_selected_text_was_left_out() {
        let app = Writes::new("left-out");
        let note = |left_out: bool, confirmed: bool| {
            let mut command = spoken_command();
            command.left_out = left_out.then(|| LeftOut::new("the harbour ledger"));
            let title = "Check the mark".to_owned();
            let (_, card) = tauri::async_runtime::block_on(save(
                &app,
                add_today(&title),
                Said::of_said(&command, None),
                "Added".to_owned(),
                vec![title],
                confirmed,
            ));
            card.note
        };
        assert_eq!(note(true, false).as_deref(), Some(SELECTION_LEFT_OUT));
        assert_eq!(note(true, true), None);
        assert_eq!(note(false, false), None);
    }

    /// The same for a task said while offline: saved as heard, Today changed once.
    #[test]
    fn a_task_saved_offline_tells_today_changed() {
        let app = Writes::new("offline");
        let (_, today) = now(&hyperme_core::tasks::DayRules::default());
        let task = hyperme_core::tasks::NewTask {
            title: "Check the mark".to_owned(),
            notes: None,
            day: Some(today),
            due: None,
            source: hyperme_core::tasks::Source::HyperMe,
            blocked_by: Vec::new(),
            created_at: 1,
            arrived_day: today,
            check_date: true,
        };
        let mut command = spoken_command();
        command.left_out = Some(LeftOut::new("the harbour ledger"));
        let heard = Said::of_said(&command, None);
        let (step, card) = tauri::async_runtime::block_on(save_offline(&app, task, heard));
        assert!(matches!(step, Step::Done { .. }));
        // #1567: its first card, so it says the selected text was left out.
        assert_eq!(card.note.as_deref(), Some(SELECTION_LEFT_OUT));
        assert_eq!(app.changes(), 1);
    }

    /// Spec 12, AC-103 (R-136): a fact made a to-do has the user's own words and comes back the day
    /// they said, and its undo takes it away; one that cannot be read has them all the same.
    #[test]
    fn a_fact_made_a_to_do_comes_back_the_day_said() {
        use hyperme_core::schedule::Zone;
        use hyperme_core::scheduler::Clock;
        let app = Writes::new("own-words");
        let mut said = said(None);
        said.text = "remember that Ana sends the plan tomorrow".to_owned();
        let tomorrow = AppClock.now() + time::Duration::DAY;
        let tomorrow = tomorrow.to_offset(AppClock.offset_at(tomorrow)).date();
        for (due, comes_back) in [
            (
                serde_json::json!({"due": "tomorrow", "due_iso": tomorrow.to_string()}),
                true,
            ),
            (serde_json::json!({}), false),
        ] {
            said.fields = Some(due.to_string());
            let made = tauri::async_runtime::block_on(add_own_words(&app, &said)).unwrap();
            let open = tauri::async_runtime::block_on(app.store.open()).unwrap();
            assert_eq!(open[0].title, "Ana sends the plan tomorrow");
            assert_eq!(open[0].remind.is_some(), comes_back);
            let (step, card) = made.card(said.clone().now_by("add_tasks"), false);
            assert_eq!(card.title, "To-do");
            assert!(card.lines[0].starts_with("Ana sends the plan tomorrow"));
            let Step::Done {
                undo, said: now, ..
            } = step
            else {
                panic!("a saved to-do has its undo");
            };
            assert_eq!(now.label, "Task");
            tauri::async_runtime::block_on(take_back(&app, undo.unwrap())).unwrap();
            assert!(
                tauri::async_runtime::block_on(app.store.open())
                    .unwrap()
                    .is_empty()
            );
        }
    }

    /// Spec 1291, AC-24 (R-42): a to-do saved by voice may be "it" next; one finished may not.
    #[test]
    fn a_saved_task_may_be_it_and_a_finished_one_not() {
        let app = Writes::new("it");
        let _ = tauri::async_runtime::block_on(save(
            &app,
            add_today("Call Ana"),
            said(None),
            "Added".to_owned(),
            Vec::new(),
            false,
        ));
        let id = tauri::async_runtime::block_on(app.store.open()).unwrap()[0].id;
        assert_eq!(*app.wrote.lock().unwrap(), [id]);
        let finish = Plan {
            worked_out: false,
            change: Change::Finish {
                task: Pick::Task(id),
                how: hyperme_core::tasks::Finish::Done,
            },
            questions: Vec::new(),
        };
        let _ = tauri::async_runtime::block_on(save(
            &app,
            finish,
            said(None),
            "Done".to_owned(),
            Vec::new(),
            false,
        ));
        assert_eq!(*app.wrote.lock().unwrap(), [id]);
    }

    /// Spec 1291, AC-23, AC-25 (R-40, R-44): the card says when a to-do comes back, apart from a
    /// due time, and one with no time lists the five choices, each with its hour.
    #[test]
    fn a_reminder_says_when_on_its_cards() {
        let reminder = Reminder::on(date!(2999 - 01 - 04), time!(9:00), &AppClock);
        let mut plan = add_today("Call Ana");
        if let Change::Add(tasks) = &mut plan.change {
            tasks[0].day = None;
            tasks[0].remind = Some(reminder);
        }
        let line = &describe(&plan.change, &[])[0];
        assert!(line.starts_with("Call Ana · reminder "), "{line}");
        assert!(line.ends_with(" 4 Jan, 09:00"), "{line}");

        let change = Change::Update {
            task: Pick::Task(1),
            update: hyperme_core::tasks::TaskUpdate {
                remind: Some(Some(reminder)),
                ..Default::default()
            },
            after: None,
        };
        let title = done_title(&change);
        assert!(title.starts_with("Put off to "), "{title}");
        assert!(title.ends_with(" 4 Jan, 09:00"), "{title}");

        let choices = remind::choices(
            time::UtcDateTime::UNIX_EPOCH,
            &AppClock,
            &hyperme_core::tasks::DayRules::default(),
        );
        for (past, title) in [
            (false, "When to remind you?"),
            (true, "That time has already passed"),
        ] {
            plan.questions = vec![Question::When {
                at: Some(0),
                past,
                choices: choices.clone(),
            }];
            let card = choose_card(&plan, &said(None));
            assert_eq!(card.title, title);
            assert_eq!(card.options.len(), 5);
            assert!(card.options[0].starts_with("In 30 minutes · "), "{card:?}");
        }
    }

    /// Spec 1291, AC-23, AC-25 (R-41, R-44): after "Which task?", the card that asks when names the
    /// to-do that was picked.
    #[test]
    fn when_to_remind_names_the_to_do_picked() {
        let choices = remind::choices(
            time::UtcDateTime::UNIX_EPOCH,
            &AppClock,
            &hyperme_core::tasks::DayRules::default(),
        );
        let mut plan = which_report();
        plan.change = Change::Update {
            task: Pick::Asked,
            update: hyperme_core::tasks::TaskUpdate::default(),
            after: None,
        };
        plan.questions.push(Question::When {
            at: None,
            past: false,
            choices,
        });
        let card = super::answer(&mut plan, &said(None), 2).unwrap();
        assert_eq!(card.title, "When to remind you?");
        assert_eq!(card.lines, ["\u{201c}Send the report\u{201d}"]);
        assert!(super::answer(&mut plan, &said(None), 1).is_none());
    }

    fn which_report() -> Plan {
        Plan {
            worked_out: false,
            change: Change::Finish {
                task: Pick::Asked,
                how: hyperme_core::tasks::Finish::Done,
            },
            questions: vec![Question::WhichTask {
                slot: Slot::Target,
                said: "the report".to_owned(),
                candidates: vec![
                    (1, "Write the report".to_owned()),
                    (2, "Send the report".to_owned()),
                ],
            }],
        }
    }

    /// Review of PR 365: a command the engine drops while it is being worked out (Esc, the
    /// backstop) still ends once, dropped; one that ended its own way does not end twice.
    #[test]
    fn a_dropped_command_ends_once() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let ends = Arc::new(AtomicUsize::new(0));
        let counter = |ends: &Arc<AtomicUsize>, expected: End| {
            let ends = ends.clone();
            move |said: &Said, end: End| {
                assert_eq!(said.tool, "finish_task");
                assert_eq!(end, expected);
                ends.fetch_add(1, Ordering::SeqCst);
            }
        };
        drop(Pending::new(said(None), counter(&ends, End::Dropped)));
        assert_eq!(ends.load(Ordering::SeqCst), 1, "dropped while worked out");
        // Dropped at the engine's backstop: the pill says "Took too long", and so does the row.
        let mut late = Pending::new(said(None), counter(&ends, End::TooLong));
        late.started -= hyperme_core::commands::questions::BACKSTOP;
        drop(late);
        assert_eq!(ends.load(Ordering::SeqCst), 2, "at the backstop");
        let mut decided = Pending::new(said(None), counter(&ends, End::Dropped));
        decided.disarm();
        drop(decided);
        assert_eq!(ends.load(Ordering::SeqCst), 2, "decided: no end");
    }

    /// #284 (spec 27 R-28, AC-13): the command log row carries the six outcomes, what was said
    /// with the name stripped, the tool's label, class, fields, steps and link; the undo record
    /// only for a command still done, so one undone on its card can never be undone again from
    /// the Commands page.
    #[test]
    fn the_log_row_keeps_the_record_only_while_done() {
        let mut said = said(Some(7));
        said.fields = Some("{\"task\":\"the report\"}".to_owned());
        said.field = Some("Write the report".to_owned());
        said.steps = vec![
            "Read by the Commands model".to_owned(),
            "Done: Write the report".to_owned(),
        ];
        let undo = || {
            Some(Undo::Reopen {
                id: 1,
                created_at: 5,
                finished_at: Some(9),
            })
        };
        let done = log_row(End::Done, &said, undo());
        assert_eq!(done.history_id, Some(7));
        assert_eq!(done.said.as_deref(), Some("done with the report"));
        assert_eq!(
            (done.tool.as_str(), done.label.as_str(), done.class.as_str()),
            ("finish_task", "Task done", "local")
        );
        assert_eq!(done.field.as_deref(), Some("Write the report"));
        assert!(
            done.steps
                .as_deref()
                .unwrap()
                .contains("Done: Write the report")
        );
        assert!(done.undo.as_deref().unwrap().contains("Reopen"));
        assert!(log_row(End::Confirmed, &said, undo()).undo.is_some());
        for end in [End::Undone, End::Failed, End::TooLong, End::Dropped] {
            assert!(log_row(end, &said, undo()).undo.is_none(), "{end:?}");
        }
        use hyperme_platform::history::CommandOutcome as O;
        let outcomes: Vec<O> = [
            End::Done,
            End::Confirmed,
            End::Dropped,
            End::Undone,
            End::Failed,
            End::TooLong,
        ]
        .into_iter()
        .map(|e| log_row(e, &said, None).outcome)
        .collect();
        assert_eq!(outcomes, O::ALL);
    }

    /// #476 (owner, 4 December 2026): the early search session opens only when the router is
    /// sure of a ticket: a ticket keyword at the start or the classifier's ticket row; not a
    /// ticket keyword further on, nor another row.
    #[test]
    fn the_warm_up_fires_only_on_a_sure_ticket() {
        let ticket = vec![CREATE_TICKET.to_owned(), "just_dictation".to_owned()];
        let chosen = |tools: &[String], sure| warms_search(Noted::Chosen { tools, sure });
        assert!(chosen(&ticket, true));
        assert!(!chosen(&ticket, false), "a keyword further on");
        assert!(!chosen(&["add_tasks".to_owned()], true));
    }

    /// Spec 1037, AC-8 (R-7, R-28): a joined call offered `create_ticket` warms the search when
    /// a ticket word was said.
    #[test]
    fn the_joined_call_still_warms_the_ticket_search() {
        let tools = vec![
            "add_tasks".to_owned(),
            CREATE_TICKET.to_owned(),
            "just_dictation".to_owned(),
        ];
        let said = vec!["tasks".to_owned(), TICKET_ROW.to_owned()];
        assert!(warms_search(Noted::Offered {
            tools: &tools,
            said: &said
        }));
    }

    /// Spec 1037, AC-8 (R-7): with a tracker ready `create_ticket` is in every joined call; a
    /// miss with no ticket word warms nothing.
    #[test]
    fn a_miss_without_a_ticket_word_warms_nothing() {
        let tools = vec![
            "add_tasks".to_owned(),
            CREATE_TICKET.to_owned(),
            "just_dictation".to_owned(),
        ];
        for said in [vec![], vec!["tasks".to_owned(), "event".to_owned()]] {
            assert!(!warms_search(Noted::Offered {
                tools: &tools,
                said: &said
            }));
        }
    }

    /// #476 (owner, 4 December 2026): with both trackers connected, the warm-up targets one
    /// account: the one the words name, else the last used, else the first connected; so "a
    /// Linear ticket" builds no GitHub client and reads no GitHub Keychain item.
    #[test]
    fn the_warm_up_targets_the_account_the_ticket_likely_goes_to() {
        let text = hyperme_core::config::DEFAULT_CONFIG.to_owned()
            + "\n[[connectors.accounts]]\nconnector = \"github\"\nlabel = \"work\"\n\
               default_repo = \"octo-org/rocket\"\n\
               [[connectors.accounts]]\nconnector = \"linear\"\nlabel = \"test\"\n\
               features = [\"linear\", \"linear.write\"]\ndefault_destination = \"MOB\"\n\
               destinations = [{ id = \"MOB\", name = \"Mobile\" }]\n";
        let config =
            hyperme_core::config::Config::parse(&text, std::path::Path::new("config.toml"))
                .unwrap();
        let registry =
            hyperme_core::connector_settings::registry(None, &config.connectors).unwrap();
        let target = |words: &str, last: Option<&str>| {
            warm_target(&registry, &config, words, || last.map(str::to_owned))
                .map(|t| (t.account, t.connector))
        };
        assert_eq!(
            target("a Linear ticket for the crash on wake", Some("github:work")),
            Some(("linear:test".to_owned(), "linear".to_owned())),
            "the tracker named wins over the last used"
        );
        assert_eq!(
            target("ticket for the crash on wake", Some("linear:test")),
            Some(("linear:test".to_owned(), "linear".to_owned()))
        );
        assert_eq!(
            target("ticket for the crash on wake", None),
            Some(("github:work".to_owned(), "github".to_owned()))
        );

        // GitHub alone: the history is never read (R-16a).
        let alone = hyperme_core::config::Config::parse(
            &(hyperme_core::config::DEFAULT_CONFIG.to_owned()
                + "\n[[connectors.accounts]]\nconnector = \"github\"\nlabel = \"work\"\n\
                   default_repo = \"octo-org/rocket\"\n"),
            std::path::Path::new("config.toml"),
        )
        .unwrap();
        let registry = hyperme_core::connector_settings::registry(None, &alone.connectors).unwrap();
        let found = warm_target(&registry, &alone, "ticket for the crash", || {
            panic!("the history is read with GitHub alone")
        });
        assert_eq!(found.map(|t| t.account).as_deref(), Some("github:work"));
    }

    fn event_plan() -> hyperme_core::commands::event::EventPlan {
        use hyperme_core::commands::event::{Clashes, EventPlan};
        EventPlan {
            connector: "google".to_owned(),
            server: "calendar".to_owned(),
            tool: CREATE_EVENT.to_owned(),
            preview: crate::event_card::preview_for(
                "google:personal",
                CREATE_EVENT,
                &serde_json::json!({"summary": "Lunch", "notificationLevel": "NONE"}),
            ),
            clashes: Clashes::Found(Vec::new()),
        }
    }

    /// Spec 232 AC-15, R-30: a retry of an event shows its preview again, first saying it may
    /// already be on the calendar, and waits for ↵ (no write); offline, it ends at once with
    /// R-31's line and saves nothing.
    #[test]
    fn ac15_an_event_retry_shows_the_card_and_never_writes() {
        let event = || {
            let plan = event_plan();
            let card = crate::event_card::card_view(&plan, false);
            Some((
                Step::Event {
                    step: crate::event_card::Step::Card(Box::new(plan)),
                    said: Some(said(None)),
                },
                Some(card),
            ))
        };
        let Retried::Card(found) = for_retry(event(), &[], true) else {
            panic!("an event retry shows its preview");
        };
        assert_eq!(
            found.1.lines[0],
            "This event may already be on your calendar"
        );
        assert_eq!(found.1.main.as_deref(), Some("Add to calendar"));
        assert!(matches!(
            found.0,
            Step::Event {
                step: crate::event_card::Step::Card(_),
                ..
            }
        ));
        let offline = crate::event_card::offline(said(None));
        let Retried::Ended(end, why) = for_retry(Some((offline.0, Some(offline.1))), &[], true)
        else {
            panic!("offline, a retry ends at once");
        };
        assert_eq!(end, End::Failed);
        assert_eq!(why, "No connection: the event was not added");
        // A refused plan (no default) ends once, here, with its line (review of PR 517).
        let refused = crate::event_card::card_for(
            Err(hyperme_core::commands::event::EventError::NoDefault),
            said(None),
        );
        let Retried::Ended(end, why) = for_retry(Some((refused.0, Some(refused.1))), &[], true)
        else {
            panic!("a refused retry ends at once");
        };
        assert_eq!(end, End::Failed);
        assert_eq!(why, "Choose a default for events in Settings → Connectors");
    }

    /// Spec 232 R-28: an event's card let go of (Esc) ends dropped, in one row, with no write;
    /// once added (`said` is `None`) letting go of the done card adds no second row; the offline
    /// card let go of ends failed.
    #[test]
    fn an_event_card_let_go_of_ends_once() {
        let app = Rows::default();
        let_go(
            &app,
            Step::Event {
                step: crate::event_card::Step::Card(Box::new(event_plan())),
                said: Some(said(None)),
            },
        );
        let_go(
            &app,
            Step::Event {
                step: crate::event_card::Step::Added(None),
                said: None,
            },
        );
        let_go(
            &app,
            Step::Event {
                step: crate::event_card::Step::Offline,
                said: Some(said(None)),
            },
        );
        let outcomes: Vec<_> = rows(&app).into_iter().map(|r| r.outcome).collect();
        assert_eq!(
            outcomes,
            vec![
                hyperme_platform::history::CommandOutcome::Dropped,
                hyperme_platform::history::CommandOutcome::Failed,
            ]
        );
    }

    /// Spec 232 R-24: for an account that granted the write scope, the router's tools hold the
    /// built-in `create_event` and never Google's own `google__create_event`, and the event
    /// keyword row takes "put lunch with Sam on my calendar…".
    #[test]
    fn an_account_that_may_add_events_gets_the_event_tool_and_keywords() {
        let text = format!(
            "{}\n[[connectors.accounts]]\nconnector = \"google\"\nlabel = \"personal\"\n\
             features = [\"calendar\", \"calendar.events_write\"]\n\
             granted_scopes = [\"https://www.googleapis.com/auth/calendar.calendarlist.readonly\", \
             \"https://www.googleapis.com/auth/calendar.events.readonly\", \
             \"https://www.googleapis.com/auth/calendar.events\"]\n",
            hyperme_core::config::DEFAULT_CONFIG
        );
        let config =
            hyperme_core::config::Config::parse(&text, std::path::Path::new("config.toml"))
                .unwrap();
        let registry =
            hyperme_core::connector_settings::registry(None, &config.connectors).unwrap();
        let tools = command_tools(&registry, &config, &config.connectors, None, "");
        let names: Vec<String> = tools.tools().iter().map(|t| t.name.clone()).collect();
        assert!(names.iter().any(|n| n == CREATE_EVENT), "{names:?}");
        assert!(!names.iter().any(|n| n == "google__create_event"));
        let table = KeywordTable::new(&config.commands.keywords);
        assert!(matches!(
            table.stage1(&tools, "put lunch with Sam on my calendar on Thursday at one"),
            Stage1::Hit { ref command, .. } if command == "event"
        ));
    }

    /// Spec 922 AC-11, AC-13 (R-7, R-48): with the switch off, or on with no fit model, the
    /// router's tools are exactly today's and no question meets it, though the Commands model
    /// has a measured score. With both, the door opens; with no such score it stays closed.
    #[test]
    fn with_no_agent_the_door_is_closed() {
        let names = |config: &hyperme_core::config::Config| -> Vec<String> {
            let registry =
                hyperme_core::connector_settings::registry(None, &config.connectors).unwrap();
            command_tools(&registry, config, &config.connectors, None, "")
                .tools()
                .iter()
                .map(|t| t.name.clone())
                .collect()
        };
        let off = hyperme_core::config::Config::default();
        let mut on = off.clone();
        on.commands.work_it_out = true;
        assert!(!names(&off).iter().any(|n| n == WORK_IT_OUT));
        assert_eq!(names(&on), names(&off));
        let mut host = stand_in::Host::giving_to_the_agent();
        assert!(door_open(&host));
        for closed in [off.clone(), on, stand_in::with_agent(false)] {
            assert_eq!(names(&closed), names(&off));
            host.config = Arc::new(closed);
            assert!(!door_open(&host));
        }

        let open = stand_in::with_agent(true);
        let mut offered = names(&off);
        offered.push(WORK_IT_OUT.to_owned());
        assert_eq!(names(&open), offered, "only the door is new");
        host.config = Arc::new(open);
        let models = Arc::get_mut(host.models.as_mut().unwrap());
        models.unwrap().joined = false;
        assert!(!door_open(&host), "no measured score");
        host.models = Err(no_commands_model(ErrorKind::Auth));
        assert!(!door_open(&host));
    }

    /// Spec 922 AC-12 (R-2, R-7): a spoken request the Commands model gives to the agent comes to
    /// it, with no card, no row and nothing planned; the same words and the same model with the
    /// switch off never do.
    #[tokio::test]
    async fn a_spoken_request_goes_to_the_agent_only_with_the_door_open() {
        let mut host = stand_in::Host::giving_to_the_agent();
        let command = typed_command("find my last lunch with Alex");
        assert_eq!(run(host.clone(), command.clone()).await, Ran::WorkItOut);
        assert!(host.shown.lock().unwrap().is_empty());
        assert!(host.ended.lock().unwrap().is_empty());
        assert!(host.acted.lock().unwrap().is_empty());

        host.config = Arc::new(stand_in::with_agent(false));
        assert_ne!(run(host, command).await, Ran::WorkItOut);
    }

    /// Spec 922 AC-14 (R-2a): a question that met the router and came to no command, here one
    /// whose models could not be built, is asked in Chat: no card, no reason and no row. The
    /// same words as a command still fail as today.
    #[tokio::test]
    async fn a_question_the_router_cannot_read_is_asked_in_chat() {
        for (question, ran) in [
            (true, Ran::Question),
            (false, Ran::Failed(no_commands_model(ErrorKind::Auth))),
        ] {
            let host = stand_in::Host::new(Err(no_commands_model(ErrorKind::Auth)));
            let command = Command {
                question,
                ..spoken_command()
            };
            assert_eq!(run(host.clone(), command).await, ran);
            assert!(host.shown.lock().unwrap().is_empty());
            assert_eq!(host.ended.lock().unwrap().is_empty(), question);
        }
    }

    /// Issue 869, AC-1 and AC-3: with no tracker, the router is offered the ticket tool for
    /// words that say a ticket word: alone ("create a ticket for the export button") it is a
    /// keyword hit, to be refused on its card; beside a tasks word ("remind me to raise the
    /// issue with Sam") the classifier decides, as with a tracker connected. Words with no
    /// ticket word are not offered it.
    #[test]
    fn issue869_with_no_tracker_ticket_words_get_the_ticket_tool() {
        let config = hyperme_core::config::Config::default();
        let registry =
            hyperme_core::connector_settings::registry(None, &config.connectors).unwrap();
        let table = KeywordTable::new(&config.commands.keywords);
        let tools_for =
            |words: &str| command_tools(&registry, &config, &config.connectors, None, words);
        let alone = "create a ticket for the export button";
        let tools = tools_for(alone);
        assert!(tools.get(CREATE_TICKET).is_some());
        assert!(matches!(
            table.stage1(&tools, alone),
            Stage1::Hit { ref command, .. } if command == "ticket"
        ));
        let beside = "remind me to raise the issue with Sam";
        let tools = tools_for(beside);
        assert!(tools.get(CREATE_TICKET).is_some());
        assert!(matches!(table.stage1(&tools, beside), Stage1::Miss { .. }));
        let none = "remind me to call the bank";
        assert!(tools_for(none).get(CREATE_TICKET).is_none());
    }

    /// Review of PR 361 (R-27): a tool switched off after its card showed is seen as off when
    /// the card is answered.
    #[test]
    fn a_tool_switched_off_since_is_off() {
        let text = hyperme_core::config::DEFAULT_CONFIG
            .replace("[commands]\n", "[commands]\noff = [\"create_ticket\"]\n");
        let config =
            hyperme_core::config::Config::parse(&text, std::path::Path::new("config.toml"))
                .unwrap();
        assert!(is_off(&config, "create_ticket"));
        assert!(!is_off(&config, "add_tasks"));
    }

    /// Review of PR 355, item 1: only a done command's end discards the words' History row.
    /// After ⌘Z the undone card keeps them, so Esc, the linger or a new dictation loses nothing;
    /// a card still asking keeps them too.
    #[test]
    fn only_a_done_command_lets_its_words_go() {
        let done = Step::Done {
            undo: None,
            said: said(Some(7)),
            confirmed: false,
        };
        assert!(discards_words(&done));
        assert!(!discards_words(&Step::Undone {
            said: said(Some(7))
        }));
        assert!(!discards_words(&Step::Choose {
            plan: which_report(),
            said: said(Some(7)),
        }));
        assert!(!discards_words(&Step::Notice(None)));
    }

    /// Review of PR 355, item 2 (R-20, R-21): with no History entry to keep the words, the choice
    /// card and every notice offer Paste as text; with one, they do not need to.
    #[test]
    fn cards_offer_paste_as_text_when_history_keeps_nothing() {
        let plan = which_report();
        assert_eq!(
            choose_card(&plan, &said(None)).second.as_deref(),
            Some("Paste as text")
        );
        assert_eq!(choose_card(&plan, &said(Some(7))).second, None);

        let (step, view) = notice_for(Some(&said(None)), "No task", "No open task matches");
        assert_eq!(view.second.as_deref(), Some("Paste as text"));
        assert!(matches!(step, Step::Notice(Some(_))));
        let (step, view) = notice_for(Some(&said(Some(7))), "No task", "No open task matches");
        assert_eq!(view.second, None);
        assert!(matches!(step, Step::Notice(None)));
    }

    /// Review of PR 355, item 3: a card a new dictation got in the way of has ended its step, so
    /// it shows afterwards only as information: no main action, no choices, and Paste as text
    /// only when no History entry keeps the words.
    #[test]
    fn a_parked_card_is_only_information() {
        let done = done_card("Added", vec!["Call the dentist".to_owned()]);
        let (step, view) = passive(done, Some(&said(Some(7))));
        assert_eq!(view.step, CommandStep::Notice);
        assert_eq!((view.main, view.second), (None, None));
        assert!(matches!(step, Step::Notice(None)));

        let choose = choose_card(&which_report(), &said(None));
        let (step, view) = passive(choose, Some(&said(None)));
        assert!(view.options.is_empty());
        assert_eq!(view.second.as_deref(), Some("Paste as text"));
        assert!(matches!(step, Step::Notice(Some(_))));
    }

    /// AC-7b: the done card names what was understood, with the day and the time.
    #[test]
    fn the_done_card_says_what_was_understood() {
        let change = Change::Add(vec![
            task_actions::AddTask {
                title: "Call the dentist".to_owned(),
                notes: None,
                day: None,
                due: Some(Due {
                    date: date!(2026 - 11 - 27),
                    time: Some(time!(10:00)),
                }),
                remind: None,
                after: None,
            },
            task_actions::AddTask {
                title: "Pay the bill".to_owned(),
                notes: None,
                day: None,
                due: None,
                remind: None,
                after: Some(Pick::Earlier(0)),
            },
        ]);
        assert_eq!(
            describe(&change, &[]),
            [
                "Call the dentist · Fri 27 Nov · 10:00",
                "Pay the bill · after Call the dentist"
            ]
        );
        assert_eq!(done_title(&change), "Added");
    }
}

/// A stand-in for the app behind [`CommandHost`] (verifier of PR 872): a config, the models or
/// why they could not be built, and a record of what the router did through it. No store, no
/// window, no provider.
#[cfg(test)]
pub(crate) mod stand_in {
    use std::sync::{Arc, Mutex};

    use hyperme_core::commands::stages::{CommandModel, ModelAnswer};
    use hyperme_core::commands::tools::Tool;
    use hyperme_core::traits::{Error, ErrorKind};

    use super::{Acting, CommandHost, CommandView, End, Found, Said, StageModels, Step};

    /// A model that answers stage 3 with `call`, and fails stage 2.
    pub struct Model(pub Option<ModelAnswer>);

    impl CommandModel for Model {
        async fn classify(&self, _: &str, _: &str) -> Result<String, Error> {
            Err(Error {
                kind: ErrorKind::Other,
                message: "no classifier here".to_owned(),
            })
        }
        async fn call_tool(&self, _: &str, _: &str, _: &[&Tool]) -> Result<ModelAnswer, Error> {
            self.0.clone().ok_or(Error {
                kind: ErrorKind::Other,
                message: "no answer here".to_owned(),
            })
        }
    }

    pub struct Models {
        pub fields: Model,
        pub fields_by_fallback: bool,
        /// The Commands model has a measured score, so a miss is one joined call (spec 1037).
        pub joined: bool,
    }

    impl StageModels<Model> for Models {
        fn classifier(&self) -> &Model {
            &self.fields
        }
        fn fields(&self) -> &Model {
            &self.fields
        }
        fn fallback(&self) -> Option<&Model> {
            None
        }
        fn fields_by_fallback(&self) -> bool {
            self.fields_by_fallback
        }
        fn joined(&self) -> Option<hyperme_core::commands::stages::Joined<'_, Model>> {
            self.joined
                .then_some(hyperme_core::commands::stages::Joined { rescue: None })
        }
    }

    /// A config whose agent has a fit model, with its switch `on` or off (spec 922, R-7).
    pub fn with_agent(on: bool) -> hyperme_core::config::Config {
        let base = hyperme_core::config::DEFAULT_CONFIG
            .replace("# work_it_out = true", &format!("work_it_out = {on}"));
        let text = format!(
            "{base}\n[models.agent]\nprovider = \"example\"\nmodel = \"m\"\nreasoning = \"low\"\n\n\
             [providers.example]\nname = \"Example\"\nprotocol = \"openai-chat\"\n\
             endpoint = \"https://example.test/v1\"\nroles = [\"tasks\"]\n\n\
             [[providers.example.models]]\nid = \"m\"\ntools = true\nreasoning = [\"low\"]\n\
             price_input_per_million_usd = 1.0\nprice_output_per_million_usd = 5.0\n\n\
             [[providers.example.models.agent]]\nreasoning = \"low\"\n\
             measured = \"2026-12-24\"\nsource = \"docs/results/example.md\"\n"
        );
        hyperme_core::config::Config::parse(&text, std::path::Path::new("config.toml")).unwrap()
    }

    /// Each command ended, with its steps.
    pub type Ended = Arc<Mutex<Vec<(End, Vec<String>)>>>;

    #[derive(Clone)]
    pub struct Host {
        pub config: Arc<hyperme_core::config::Config>,
        pub models: Result<Arc<Models>, String>,
        /// Each command ended here, with its steps.
        pub ended: Ended,
        /// Each dictated card shown, by its title.
        pub shown: Arc<Mutex<Vec<Option<String>>>>,
        /// The steps of each command planned ([`CommandHost::act`]): it comes to nothing, or to
        /// a notice when `notice` is set.
        pub acted: Arc<Mutex<Vec<Vec<String>>>>,
        pub notice: bool,
    }

    impl Host {
        pub fn new(models: Result<Models, String>) -> Host {
            Host {
                config: Arc::new(hyperme_core::config::Config::default()),
                models: models.map(Arc::new),
                ended: Arc::default(),
                shown: Arc::default(),
                acted: Arc::default(),
                notice: false,
            }
        }

        /// The agent's door open, and a Commands model that gives every request to it.
        pub fn giving_to_the_agent() -> Host {
            let call = hyperme_core::commands::tools::ToolCall {
                name: super::WORK_IT_OUT.to_owned(),
                arguments: serde_json::json!({}),
            };
            Host {
                config: Arc::new(with_agent(true)),
                ..Host::new(Ok(Models {
                    fields: Model(Some(ModelAnswer::Calls(vec![call]))),
                    fields_by_fallback: false,
                    joined: true,
                }))
            }
        }
    }

    impl CommandHost for Host {
        type Model = Model;
        type Models = Models;
        fn config(&self) -> Result<Arc<hyperme_core::config::Config>, String> {
            Ok(self.config.clone())
        }
        fn command_models(&self) -> Result<Arc<Models>, String> {
            self.models.clone()
        }
        fn read_blocking(
            &self,
            config: &hyperme_core::config::Config,
            _cap: usize,
        ) -> (
            String,
            Result<hyperme_core::registry::Registry, String>,
            hyperme_core::config::Connectors,
        ) {
            (
                String::new(),
                hyperme_core::connector_settings::registry(None, &config.connectors)
                    .map_err(|e| e.to_string()),
                config.connectors.clone(),
            )
        }
        fn day_rules(&self, _: &hyperme_core::config::Config) -> hyperme_core::tasks::DayRules {
            hyperme_core::tasks::DayRules::default()
        }
        fn in_mail(&self) -> Option<crate::mail_summary::InMail> {
            None
        }
        fn warm_search(&self, _: String) {}
        async fn act<'a>(&'a self, acting: Acting<'a>) -> Found {
            self.acted.lock().unwrap().push(acting.said.steps.clone());
            Ok(self.notice.then(|| {
                let (step, card) = super::notice_for(Some(acting.said), "No task", "None matches");
                (step, Some(card))
            }))
        }
        fn ended(&self, end: End, said: &Said) {
            self.ended.lock().unwrap().push((end, said.steps.clone()));
        }
        fn set_command(&self, _: Step, card: Option<CommandView>) {
            self.shown.lock().unwrap().push(card.map(|c| c.title));
        }
    }
}
