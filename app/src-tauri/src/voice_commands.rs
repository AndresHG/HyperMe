//! Voice commands in the app (specs/27-voice-commands, slice 6; spec 92, slice 9): the command
//! handler the engine hands a named command to, and the steps of its card.
//!
//! The handler works out the command (stages 1 to 3, within `commands.deadline_ms`), then:
//! - a task command saves at once and leaves the done card (⌘Z, then Paste as text), or a
//!   choice card (1 to 3) when a name fits several tasks, or a best-guess card (↵) when the
//!   keyword came late (R-13, R-15, R-23, R-24);
//! - a ticket leaves its preview card; ↵ makes the one write through `run_ticket` (R-16);
//! - a question goes back to the engine for the question handler; anything else is pasted.
//!
//! The card is shown once the dictation is idle (the runtime's status loop), and its keys come
//! from card keys; every card also works by click. Behind the 0.2 preview switch: the engine
//! gets this handler only with the switch on.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use hyperme_core::commands::handler::{Command, CommandHandler, Ran};
use hyperme_core::commands::keywords::{KeywordTable, Stage1};
use hyperme_core::commands::stages::{Context, Stages, Understood};
use hyperme_core::commands::task_actions::{
    self, Applied, Change, Pick, Plan, PlanError, Question, Undo, UndoError,
};
use hyperme_core::commands::ticket::{self, CREATE_TICKET, TicketPlan};
use hyperme_core::commands::tools::ToolRegistry;
use hyperme_core::tasks::{Due, Task, TaskStore};
use hyperme_core::traits::ErrorKind;
use hyperme_platform::task_store::SqliteTaskStore;
use tauri::AppHandle;

use crate::pill::{CommandStep, CommandView};

/// The command handler the engine is given while the 0.2 preview switch is on.
pub struct AppCommands(pub AppHandle);

impl CommandHandler for AppCommands {
    fn run(&self, command: Command) -> Pin<Box<dyn Future<Output = Ran> + Send + '_>> {
        Box::pin(run(self.0.clone(), command))
    }
}

/// What was said, carried through a command's cards: the words for Paste as text, the process
/// it was said into (Paste as text only pastes there), and the History entry that keeps the
/// words until the command is done or pasted (review of PR 355).
#[derive(Debug, Clone)]
pub struct Said {
    pub words: String,
    /// The process in front when the command started: Paste as text pastes only there
    /// (`chats::paste_allowed`, the answer card's rule).
    pub pid: Option<i32>,
    pub dictation: Option<hyperme_core::traits::DictationId>,
    /// The tool the command called, for the command log (#284).
    pub tool: String,
}

/// How a command ended (spec 27, slice 6; R-28's outcomes).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    /// Saved at once, and the done card went without ⌘Z.
    Done,
    /// Saved after ↵ or a pick (a best guess, a choice, a ticket).
    Confirmed,
    /// Saved, then ⌘Z, and the words were not pasted.
    Undone,
    Failed,
    TooLong,
    /// Esc, or the card went unanswered: nothing written by this step.
    Dropped,
    PastedAsText,
}

/// The one point where a command ends, whatever ended it: its outcome, the tool it called, its
/// dictation and, for a saved task change, the value ⌘Z would use. The command log and the
/// usage totals record it here (#231, #284); nothing else is kept for commands.
pub fn ended(
    _app: &AppHandle,
    _end: End,
    _tool: &str,
    _dictation: Option<hyperme_core::traits::DictationId>,
    _undo: Option<Undo>,
) {
}

/// Whether letting go of `step` ends what its words were for, so its History row goes: only a
/// done command's. After ⌘Z (`Undone`) or on any card still asking, the row keeps the words
/// (review of PR 355).
pub fn discards_words(step: &Step) -> bool {
    matches!(step, Step::Done { .. })
}

/// A step the runtime let go of (Esc, the card went, a new dictation, the done card's five
/// seconds ran out): a done step ends as done or confirmed, with its Undo value, and its words'
/// History row goes; an undone one ends undone and keeps the row; any other ends dropped and
/// keeps it.
pub fn dropped(app: &AppHandle, step: Step) {
    if discards_words(&step)
        && let Some(said) = step.said()
    {
        finished(app, said);
    }
    match step {
        Step::Done {
            undo,
            said,
            confirmed,
        } => {
            let end = if confirmed { End::Confirmed } else { End::Done };
            ended(app, end, &said.tool, said.dictation, undo);
        }
        Step::Undone { said } => ended(app, End::Undone, &said.tool, said.dictation, None),
        Step::Apply { said, .. }
        | Step::Offline { said, .. }
        | Step::Choose { said, .. }
        | Step::Confirm { said, .. }
        | Step::Ticket { said, .. } => ended(app, End::Dropped, &said.tool, said.dictation, None),
        Step::Notice(_) => {}
    }
}

/// Where a command's card is: what its keys and buttons act on.
pub enum Step {
    /// Sure: applied by the runtime once the dictation has ended, never inside the engine, so
    /// Esc on the pill can never drop a half-done write (R-19). Then the done card.
    Apply {
        plan: Plan,
        said: Said,
        title: &'static str,
        lines: Vec<String>,
    },
    /// Offline: the words saved as a task to check the date (R-22), by the runtime likewise.
    Offline {
        task: hyperme_core::tasks::NewTask,
        said: Said,
    },
    /// A name fits several tasks, or a blocker fits none: 1 to 3 picks (R-24, spec 92 R-9).
    Choose { plan: Plan, said: Said },
    /// The best guess, waiting for ↵ (R-23, C-4).
    Confirm { plan: Plan, said: Said },
    /// A ticket's preview: ↵ makes it, Esc drops it (R-13, R-16).
    Ticket { plan: TicketPlan, said: Said },
    /// Saved: ⌘Z undoes it for 5 seconds (R-13, R-15). `confirmed`: after ↵ or a pick.
    Done {
        undo: Option<Undo>,
        said: Said,
        confirmed: bool,
    },
    /// Undone: ↵ pastes the words as text (R-15).
    Undone { said: Said },
    /// A line to read; with no History entry to keep them, the words for Paste as text (R-20).
    Notice(Option<Said>),
}

impl Step {
    /// Whether the runtime runs this step before any card shows.
    pub fn runs_first(&self) -> bool {
        matches!(self, Step::Apply { .. } | Step::Offline { .. })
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
            | Step::Undone { said } => Some(said),
            Step::Notice(said) => said.as_ref(),
        }
    }
}

/// The words, when no History entry keeps them: then a card offers Paste as text (R-20, R-21).
fn unkept(said: Option<&Said>) -> Option<Said> {
    said.filter(|s| s.dictation.is_none()).cloned()
}

/// How long the done card offers ⌘Z (spec 92, T-3).
pub const UNDO_FOR: Duration = Duration::from_secs(5);

async fn run(app: AppHandle, command: Command) -> Ran {
    match work_out(&app, &command).await {
        Ok(Some((step, card))) => {
            // A notice ("no task matches") is the end of the command.
            if matches!(step, Step::Notice(_)) {
                ended(&app, End::Failed, "", command.dictation, None);
            }
            crate::runtime::set_command(&app, step, card);
            Ran::Taken
        }
        Ok(None) => Ran::Paste,
        Err(Handed::Question) => Ran::Question,
        Err(Handed::Failed(message)) => {
            let end = if message == TOO_LONG {
                End::TooLong
            } else {
                End::Failed
            };
            ended(&app, end, "", command.dictation, None);
            Ran::Failed(message)
        }
    }
}

const TOO_LONG: &str = "Took too long";

enum Handed {
    Question,
    Failed(String),
}

impl From<String> for Handed {
    fn from(message: String) -> Self {
        Handed::Failed(message)
    }
}

/// What `command` is: the step and its first card, `None` to paste it as a dictation. It only
/// decides; nothing is written here (review of PR 355).
async fn work_out(
    app: &AppHandle,
    command: &Command,
) -> Result<Option<(Step, Option<CommandView>)>, Handed> {
    use hyperme_core::schedule::Zone;
    use hyperme_core::scheduler::Clock;
    use hyperme_platform::presence::MacClock;

    let config = crate::runtime::config(app).map_err(|e| e.to_string())?;
    // Built once per provider change, on the cleanup host (review of PR 355): no keychain read
    // and no new connection here.
    let models = crate::runtime::command_models(app)
        .ok_or("Commands need the speech and cleanup keys; add them in Settings".to_owned())?;
    // The dictionary store and the presets are read off the engine's task.
    let cap = config.dictation.dictionary_prompt_cap as usize;
    let (dictionary, connectors) = {
        let app = app.clone();
        tokio::task::spawn_blocking(move || {
            (
                crate::dictionary::current(&app).prompt_line(cap),
                crate::tasks::connector_registry(&app),
            )
        })
        .await
        .map_err(|e| e.to_string())?
    };
    let connectors = connectors?;
    // R-27: the tools switched off in Settings are never offered.
    let registry = ToolRegistry::built_in()
        .with_tickets(&connectors, &config.connectors)
        .without(&config.commands.off);
    let table = KeywordTable::new(&config.commands.keywords);
    let now = MacClock.now();
    let local = now.to_offset(MacClock.offset_at(now));
    let context = Context {
        now: time::PrimitiveDateTime::new(local.date(), local.time()),
        time_zone: hyperme_platform::presence::zone_name(),
        app: command.app.clone(),
        dictionary,
        selection: command.selection.clone(),
    };
    let stages = Stages {
        registry: &registry,
        table: &table,
        classifier: &models.classifier,
        fields: &models.fields,
        fallback: models.fallback.as_ref(),
        deadline: Duration::from_millis(config.commands.deadline_ms),
    };
    let tasks_row = matches!(
        table.stage1(&registry, &command.text),
        Stage1::Hit { ref command, .. } if command == "tasks"
    );
    let now_ms = (now - time::UtcDateTime::UNIX_EPOCH).whole_milliseconds() as i64;
    let today = context.now.date();
    let said = Said {
        words: command.words.clone(),
        pid: hyperme_platform::paste::macos::frontmost().map(|(pid, _)| pid),
        dictation: command.dictation,
        tool: String::new(),
    };
    match stages.understand(&command.text, &context).await {
        Understood::Paste | Understood::Refused(_) => Ok(None),
        Understood::TooLong => Err(Handed::Failed(TOO_LONG.to_owned())),
        // R-22: offline, a task command still saves the words, to check the date.
        Understood::Failed(error) if error.kind == ErrorKind::Network && tasks_row => {
            crate::tasks::task_store(app)?;
            let task = task_actions::offline(&command.text, now_ms, today);
            let said = Said {
                tool: "add_tasks".to_owned(),
                ..said
            };
            Ok(Some((Step::Offline { task, said }, None)))
        }
        Understood::Failed(error) => Err(Handed::Failed(error.message)),
        Understood::Call {
            call, dates, sure, ..
        } => {
            let said = Said {
                tool: call.tool.name.clone(),
                ..said
            };
            match call.tool.name.as_str() {
                "answer" | "today" => Err(Handed::Question),
                CREATE_TICKET => {
                    match ticket::plan(&call.arguments, &connectors, &config.connectors) {
                        Ok(plan) => {
                            let card = ticket_card(&plan, &said);
                            Ok(Some((Step::Ticket { plan, said }, Some(card))))
                        }
                        Err(why) => {
                            let (step, card) = notice_for(Some(&said), "Ticket", &why.to_string());
                            Ok(Some((step, Some(card))))
                        }
                    }
                }
                "add_tasks" | "update_task" | "finish_task" => {
                    let store = crate::tasks::task_store(app)?;
                    // Synchronous SQLite: off the engine's task (review of PR 355).
                    let open = tokio::task::spawn_blocking(move || store.open_now())
                        .await
                        .map_err(|e| e.to_string())?
                        .map_err(|e| e.to_string())?;
                    match task_actions::plan(&call, &dates, &open) {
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
                        Err(PlanError::NotATaskTool(_)) => Ok(None),
                        Ok(plan) if !plan.questions.is_empty() => {
                            let card = choose_card(&plan, &said);
                            Ok(Some((Step::Choose { plan, said }, Some(card))))
                        }
                        Ok(plan) if !sure => {
                            let card = confirm_card(&plan, &open);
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
                // Connector tools other than tickets wait for later slices.
                _ => Ok(None),
            }
        }
    }
}

async fn apply(
    store: &SqliteTaskStore,
    plan: Plan,
    now_ms: i64,
    today: time::Date,
) -> Result<Applied, String> {
    task_actions::apply(plan, store, now_ms, today)
        .await
        .map_err(|e| e.to_string())
}

/// What the command's words were for is done: its History row goes.
fn finished(app: &AppHandle, said: &Said) {
    if let Some(id) = said.dictation {
        let _ = crate::runtime::with_history_mut(app, |h| {
            hyperme_core::traits::History::discard(h, id)
        });
    }
}

/// A command that could not go on: it ends failed, and its card says why (with Paste as text
/// when no History entry keeps the words).
fn failed(app: &AppHandle, said: &Said, title: &str, line: &str) -> (Step, CommandView) {
    ended(app, End::Failed, &said.tool, said.dictation, None);
    notice_for(Some(said), title, line)
}

/// Applies `plan` and gives the done card, or says it could not. The words' History row stays
/// until the done card ends (`dropped`), so ⌘Z then Esc never loses them.
async fn save(
    app: &AppHandle,
    plan: Plan,
    said: Said,
    title: &'static str,
    lines: Vec<String>,
    confirmed: bool,
) -> (Step, CommandView) {
    let Ok(store) = crate::tasks::task_store(app) else {
        return failed(app, &said, "Not saved", "Daily tasks are off");
    };
    let (now_ms, today) = now();
    match apply(&store, plan, now_ms, today).await {
        Ok(applied) => (
            Step::Done {
                undo: Some(applied.undo),
                said,
                confirmed,
            },
            done_card(title, lines),
        ),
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
        Step::Offline { task, said } => {
            let Ok(store) = crate::tasks::task_store(app) else {
                return Some(failed(app, &said, "Not saved", "Daily tasks are off"));
            };
            let title = task.title.clone();
            let id = match store.add(task).await {
                Ok(id) => id,
                Err(why) => return Some(failed(app, &said, "Not saved", &why.to_string())),
            };
            let written = store
                .open()
                .await
                .ok()
                .and_then(|open| open.into_iter().find(|t| t.id == id))
                .map(|task| hyperme_core::tasks::TaskGuard::of(&task))
                .into_iter()
                .collect();
            Some((
                Step::Done {
                    undo: Some(Undo::Remove(written)),
                    said,
                    confirmed: false,
                },
                done_card("Saved offline", vec![title, "Check the date".to_owned()]),
            ))
        }
        other => {
            dropped(app, other);
            None
        }
    }
}

// --- Card answers ------------------------------------------------------------------------------

/// The card's main action: ↵ on a best guess or a ticket, ⌘Z on a done card, ↵ to paste after an
/// undo. Returns the next card, if any. Every way out ends the command through `ended`.
pub async fn main(app: &AppHandle, step: Step) -> Option<(Step, CommandView)> {
    match step {
        // A card can outlive a switch: a tool turned off since it showed does nothing (review of
        // PR 361).
        Step::Confirm { said, .. } | Step::Ticket { said, .. } if switched_off(app, &said.tool) => {
            Some(failed(
                app,
                &said,
                "Not done",
                "This tool is off in Settings → AI models → Voice commands",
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
            let (next, created) = make_ticket(app, &plan, &said).await;
            if created {
                finished(app, &said);
                ended(app, End::Confirmed, &said.tool, said.dictation, None);
            } else {
                ended(app, End::Failed, &said.tool, said.dictation, None);
            }
            Some(next)
        }
        Step::Done {
            undo,
            said,
            confirmed,
        } => {
            let end = if confirmed { End::Confirmed } else { End::Done };
            // A command that stays done, whatever stopped the undo: its words' row goes.
            let stays_done = |app: &AppHandle, said: &Said, line: &str| {
                finished(app, said);
                ended(app, end, &said.tool, said.dictation, None);
                notice_for(None, "Not undone", line)
            };
            let Ok(store) = crate::tasks::task_store(app) else {
                return Some(stays_done(app, &said, "Daily tasks are off"));
            };
            let Some(undo) = undo else {
                return Some(stays_done(app, &said, "Nothing to undo"));
            };
            Some(match task_actions::undo(undo, &*store).await {
                Ok(()) => (
                    Step::Undone { said: said.clone() },
                    CommandView {
                        serial: 0,
                        step: CommandStep::Undone,
                        title: "Undone".to_owned(),
                        lines: vec![said.words],
                        options: vec![],
                        main: Some("Paste as text".to_owned()),
                        second: None,
                    },
                ),
                Err(UndoError::EditedSince) => {
                    stays_done(app, &said, "Edited since: nothing was changed")
                }
                Err(UndoError::NothingLeft) => {
                    stays_done(app, &said, "Nothing left to undo: nothing was changed")
                }
                Err(UndoError::Store(why)) => stays_done(app, &said, &why.to_string()),
            })
        }
        Step::Undone { said } => paste_or_copy(app, said).await,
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

/// The second action, Paste as text: on a best guess (R-23), and on any card whose words no
/// History entry keeps (R-20, R-21).
pub async fn second(app: &AppHandle, step: Step) -> Option<(Step, CommandView)> {
    match step {
        Step::Confirm { said, .. }
        | Step::Choose { said, .. }
        | Step::Ticket { said, .. }
        | Step::Undone { said }
        | Step::Notice(Some(said)) => paste_or_copy(app, said).await,
        other => {
            dropped(app, other);
            None
        }
    }
}

/// A pick, 1 to 3, on a choice card. Returns the next card: another choice, or the done card.
pub async fn pick(app: &AppHandle, step: Step, n: u8) -> Option<(Step, CommandView)> {
    let Step::Choose { mut plan, said } = step else {
        dropped(app, step);
        return None;
    };
    let answered = usize::from(n)
        .checked_sub(1)
        .is_some_and(|choice| plan.answer(choice).is_ok());
    if !answered || !plan.questions.is_empty() {
        // A pick out of range changes nothing: the same card again.
        let card = choose_card(&plan, &said);
        return Some((Step::Choose { plan, said }, card));
    }
    main(app, Step::Confirm { plan, said }).await
}

/// Whether `tool` is switched off now, in the config as it is (R-27).
fn switched_off(app: &AppHandle, tool: &str) -> bool {
    crate::runtime::config(app).is_ok_and(|config| is_off(&config, tool))
}

/// Whether `config` switches `tool` off (R-27).
fn is_off(config: &hyperme_core::config::Config, tool: &str) -> bool {
    config.commands.off.iter().any(|name| name == tool)
}

fn now() -> (i64, time::Date) {
    use hyperme_core::schedule::Zone;
    use hyperme_core::scheduler::Clock;
    use hyperme_platform::presence::MacClock;
    let now = MacClock.now();
    let local = now.to_offset(MacClock.offset_at(now));
    (
        (now - time::UtcDateTime::UNIX_EPOCH).whole_milliseconds() as i64,
        local.date(),
    )
}

/// Pastes the words where they were said (R-15, R-23), once the card has gone: only into the
/// app in front when the command started and never with secure input on, by the answer card's
/// rule (`chats::paste_allowed`); otherwise copies them and the card says so. Pasted or copied,
/// the command ends pasted as text and its row goes; if neither worked it ends failed and the
/// row keeps the words.
async fn paste_or_copy(app: &AppHandle, said: Said) -> Option<(Step, CommandView)> {
    use hyperme_core::traits::Inserter;
    use hyperme_platform::paste::macos::{CmdV, MacPasteboard};
    use hyperme_platform::paste::{ClipboardInserter, RESTORE_AFTER};
    tokio::time::sleep(Duration::from_millis(150)).await;
    let mut inserter = ClipboardInserter::new(Arc::new(MacPasteboard), CmdV, RESTORE_AFTER);
    let front = hyperme_platform::paste::macos::frontmost().map(|(pid, _)| pid);
    let secure = hyperme_platform::card_keys::macos::secure_input_on();
    if crate::chats::paste_allowed(said.pid, front, secure)
        && inserter.paste(&said.words).await.is_ok()
    {
        finished(app, &said);
        ended(app, End::PastedAsText, &said.tool, said.dictation, None);
        return None;
    }
    if inserter.copy(&said.words).await.is_err() {
        return Some(failed(
            app,
            &said,
            "Paste as text",
            "The words could not be copied",
        ));
    }
    finished(app, &said);
    ended(app, End::PastedAsText, &said.tool, said.dictation, None);
    let line = if secure {
        "Copied, not pasted: a password field has focus"
    } else {
        "Copied, not pasted: another app is in front"
    };
    Some(notice_for(None, "Paste as text", line))
}

/// ↵ on a ticket's preview: the one write, never repeated (R-16). The card to show, and whether
/// the ticket was made.
async fn make_ticket(
    app: &AppHandle,
    plan: &TicketPlan,
    said: &Said,
) -> ((Step, CommandView), bool) {
    use hyperme_providers::actions::{Confirmer, Decision, TicketEnd, run_ticket};
    /// The card was the confirmation: ↵ was already pressed.
    struct Pressed;
    impl Confirmer for Pressed {
        async fn confirm(&self, _: &hyperme_core::actions::Preview) -> Decision {
            Decision::Enter
        }
    }
    let not_created = |line: &str| (notice_for(Some(said), "Ticket not created", line), false);
    // Nothing may have changed since the preview: the account still connected and on, and the
    // tool still asking before it runs (review of PR 355).
    if let Err(why) = still_allowed(app, plan) {
        return not_created(&format!("Nothing was created: {why}"));
    }
    let server = match crate::tasks::ticket_server(app, plan) {
        Ok(server) => server,
        Err(why) => return not_created(&why),
    };
    match run_ticket(&server, plan, &Pressed).await {
        Ok(TicketEnd::Created(created)) => {
            let title = match created.number {
                Some(n) => format!("Ticket #{n} created"),
                None => "Ticket created".to_owned(),
            };
            (notice_for(None, &title, &created.url), true)
        }
        Ok(TicketEnd::Made) => (notice_for(None, "Ticket created", ""), true),
        Ok(TicketEnd::Dropped) => not_created("Nothing was created"),
        Err(why) => not_created(&why.to_string()),
    }
}

/// The plan's account is still connected and on, and its tool still asks before it runs.
fn still_allowed(app: &AppHandle, plan: &TicketPlan) -> Result<(), String> {
    use hyperme_core::actions::{Gate, gate};
    let config = crate::runtime::config(app).map_err(|e| e.to_string())?;
    let entry = config
        .connectors
        .accounts
        .iter()
        .find(|a| a.id() == plan.account && a.enabled)
        .ok_or_else(|| format!("{} is no longer connected", plan.account))?;
    let registry = crate::tasks::connector_registry(app)?;
    let connector = registry
        .get(&plan.connector)
        .ok_or_else(|| format!("no connector {}", plan.connector))?;
    match gate(connector, entry, &plan.tool)? {
        Gate::Confirm => Ok(()),
        Gate::Run => Err(format!("{} no longer asks before it runs", plan.tool)),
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
    }
}

/// A notice and its step: with no History entry to keep the words, Paste as text (⌘↵).
fn notice_for(said: Option<&Said>, title: &str, line: &str) -> (Step, CommandView) {
    let words = unkept(said);
    let view = CommandView {
        second: words.as_ref().map(|_| "Paste as text".to_owned()),
        ..notice(title, line)
    };
    (Step::Notice(words), view)
}

/// A card a new dictation got in the way of (review of PR 355): its step has ended, so it shows
/// afterwards only as information, with Paste as text when no History entry keeps the words.
pub fn passive(view: CommandView, said: Option<&Said>) -> (Step, CommandView) {
    let words = unkept(said);
    let view = CommandView {
        step: CommandStep::Notice,
        options: vec![],
        main: None,
        second: words.as_ref().map(|_| "Paste as text".to_owned()),
        ..view
    };
    (Step::Notice(words), view)
}

fn done_card(title: &str, lines: Vec<String>) -> CommandView {
    CommandView {
        serial: 0,
        step: CommandStep::Done,
        title: title.to_owned(),
        lines,
        options: vec![],
        main: Some("Undo".to_owned()),
        second: None,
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
    }
}

fn ticket_card(plan: &TicketPlan, said: &Said) -> CommandView {
    CommandView {
        serial: 0,
        step: CommandStep::Confirm,
        title: plan.preview.title.clone(),
        lines: plan
            .preview
            .lines
            .iter()
            .map(|(k, v)| format!("{k}: {v}"))
            .collect(),
        options: vec![],
        main: Some(plan.preview.enter.clone()),
        second: unkept(Some(said)).map(|_| "Paste as text".to_owned()),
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
    }
}

fn done_title(change: &Change) -> &'static str {
    match change {
        Change::Add(tasks) if tasks.len() > 1 => "Added",
        Change::Add(_) => "Added",
        Change::Update { .. } => "Changed",
        Change::Finish {
            how: hyperme_core::tasks::Finish::Done,
            ..
        } => "Done",
        Change::Finish { .. } => "Dropped",
    }
}

/// What was understood, a line per task: the title, then its day, due and blocker.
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
mod tests {
    use super::*;
    use hyperme_core::commands::task_actions::Slot;
    use time::macros::{date, time};

    fn said(dictation: Option<i64>) -> Said {
        Said {
            words: "Hyper, done with the report".to_owned(),
            pid: Some(42),
            dictation,
            tool: "finish_task".to_owned(),
        }
    }

    fn which_report() -> Plan {
        Plan {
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
                after: None,
            },
            task_actions::AddTask {
                title: "Pay the bill".to_owned(),
                notes: None,
                day: None,
                due: None,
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
