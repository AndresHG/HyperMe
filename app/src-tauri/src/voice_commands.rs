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

/// How a command ended (spec 27, slice 6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    /// Saved at once, and the done card went without ⌘Z.
    Done,
    /// Saved after ↵ or a pick (a best guess, a choice, a ticket).
    Confirmed,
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

/// A step the runtime let go of (Esc, the card went, a new dictation, the done card's five
/// seconds ran out): a done step ends as done or confirmed, with its Undo value; any other ends
/// dropped.
pub fn dropped(app: &AppHandle, step: Step) {
    match step {
        Step::Done {
            undo,
            said,
            confirmed,
        } => {
            let end = if confirmed { End::Confirmed } else { End::Done };
            ended(app, end, &said.tool, said.dictation, undo);
        }
        Step::Apply { said, .. }
        | Step::Offline { said, .. }
        | Step::Choose { said, .. }
        | Step::Confirm { said, .. }
        | Step::Ticket { said, .. }
        | Step::Undone { said } => ended(app, End::Dropped, &said.tool, said.dictation, None),
        Step::Notice => {}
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
    /// A line to read, nothing to do.
    Notice,
}

impl Step {
    /// Whether the runtime runs this step before any card shows.
    pub fn runs_first(&self) -> bool {
        matches!(self, Step::Apply { .. } | Step::Offline { .. })
    }
}

/// How long the done card offers ⌘Z (spec 92, T-3).
pub const UNDO_FOR: Duration = Duration::from_secs(5);

async fn run(app: AppHandle, command: Command) -> Ran {
    match work_out(&app, &command).await {
        Ok(Some((step, card))) => {
            // A notice ("no task matches") is the end of the command.
            if matches!(step, Step::Notice) {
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
    let registry = ToolRegistry::built_in().with_tickets(&connectors, &config.connectors);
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
                            let card = ticket_card(&plan);
                            Ok(Some((Step::Ticket { plan, said }, Some(card))))
                        }
                        Err(why) => Ok(Some((
                            Step::Notice,
                            Some(notice("Ticket", &why.to_string())),
                        ))),
                    }
                }
                "add_tasks" | "update_task" | "finish_task" => {
                    let store = crate::tasks::task_store(app)?;
                    let open = store.open().await.map_err(|e| e.to_string())?;
                    match task_actions::plan(&call, &dates, &open) {
                        Err(PlanError::NoTask(said)) => Ok(Some((
                            Step::Notice,
                            Some(notice(
                                "No task",
                                &format!("No open task matches \u{201c}{said}\u{201d}"),
                            )),
                        ))),
                        Err(PlanError::TooMany { said, count }) => Ok(Some((
                            Step::Notice,
                            Some(notice(
                                "Which task?",
                                &format!(
                                    "{count} open tasks match \u{201c}{said}\u{201d}: say a little more"
                                ),
                            )),
                        ))),
                        Err(PlanError::NotATaskTool(_)) => Ok(None),
                        Ok(plan) if !plan.questions.is_empty() => {
                            let card = choose_card(&plan);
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

/// The command is done or pasted: its words no longer need keeping in History.
fn finished(app: &AppHandle, said: &Said) {
    if let Some(id) = said.dictation {
        let _ = crate::runtime::with_history_mut(app, |h| {
            hyperme_core::traits::History::discard(h, id)
        });
    }
}

/// Applies `plan` and gives the done card, or says it could not.
async fn save(
    app: &AppHandle,
    plan: Plan,
    said: Said,
    title: &'static str,
    lines: Vec<String>,
    confirmed: bool,
) -> (Step, CommandView) {
    let Ok(store) = crate::tasks::task_store(app) else {
        ended(app, End::Failed, &said.tool, said.dictation, None);
        return (Step::Notice, notice("Not saved", "Daily tasks are off"));
    };
    let (now_ms, today) = now();
    match apply(&store, plan, now_ms, today).await {
        Ok(applied) => {
            finished(app, &said);
            (
                Step::Done {
                    undo: Some(applied.undo),
                    said,
                    confirmed,
                },
                done_card(title, lines),
            )
        }
        Err(why) => {
            ended(app, End::Failed, &said.tool, said.dictation, None);
            (Step::Notice, notice("Not saved", &why))
        }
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
            let store = crate::tasks::task_store(app).ok()?;
            let title = task.title.clone();
            let id = match store.add(task).await {
                Ok(id) => id,
                Err(why) => {
                    ended(app, End::Failed, &said.tool, said.dictation, None);
                    return Some((Step::Notice, notice("Not saved", &why.to_string())));
                }
            };
            finished(app, &said);
            let written = store
                .open()
                .await
                .ok()
                .and_then(|open| open.into_iter().find(|t| t.id == id))
                .map(|task| task_actions::Written::of(&task))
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
        _ => None,
    }
}

// --- Card answers ------------------------------------------------------------------------------

/// The card's main action: ↵ on a best guess or a ticket, ⌘Z on a done card, ↵ to paste after an
/// undo. Returns the next card, if any.
pub async fn main(app: &AppHandle, step: Step) -> Option<(Step, CommandView)> {
    match step {
        Step::Confirm { plan, said } => {
            let store = crate::tasks::task_store(app).ok()?;
            let open = store.open().await.unwrap_or_default();
            let lines = describe(&plan.change, &open);
            let title = done_title(&plan.change);
            Some(save(app, plan, said, title, lines, true).await)
        }
        Step::Ticket { plan, said } => {
            // The write may take up to `WRITE_LIMIT`; the card says so meanwhile.
            crate::runtime::show_command_notice(app, notice("Creating…", ""));
            let (next, created) = make_ticket(app, &plan).await;
            if created {
                finished(app, &said);
            }
            let end = if created { End::Confirmed } else { End::Failed };
            ended(app, end, &said.tool, said.dictation, None);
            Some(next)
        }
        Step::Done { undo, said, .. } => {
            let store = crate::tasks::task_store(app).ok()?;
            let undo = undo?;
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
                Err(UndoError::EditedSince) => (
                    Step::Notice,
                    notice("Not undone", "Edited since: nothing was changed"),
                ),
                Err(UndoError::Store(why)) => {
                    (Step::Notice, notice("Not undone", &why.to_string()))
                }
            })
        }
        Step::Undone { said } => paste_or_copy(app, said).await,
        Step::Apply { .. } | Step::Offline { .. } | Step::Choose { .. } | Step::Notice => None,
    }
}

/// The second action: Paste as text on a best guess (R-23).
pub async fn second(app: &AppHandle, step: Step) -> Option<(Step, CommandView)> {
    match step {
        Step::Confirm { said, .. } => paste_or_copy(app, said).await,
        _ => None,
    }
}

/// A pick, 1 to 3, on a choice card. Returns the next card: another choice, or the done card.
pub async fn pick(app: &AppHandle, step: Step, n: u8) -> Option<(Step, CommandView)> {
    let Step::Choose { mut plan, said } = step else {
        return None;
    };
    plan.answer(usize::from(n).checked_sub(1)?).ok()?;
    if !plan.questions.is_empty() {
        let card = choose_card(&plan);
        return Some((Step::Choose { plan, said }, card));
    }
    main(app, Step::Confirm { plan, said }).await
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
/// rule (`chats::paste_allowed`); otherwise copies them and the card says so.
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
    let copied = inserter.copy(&said.words).await.is_ok();
    if copied {
        finished(app, &said);
    }
    ended(app, End::PastedAsText, &said.tool, said.dictation, None);
    let line = match (copied, secure) {
        (true, true) => "Copied, not pasted: a password field has focus",
        (true, false) => "Copied, not pasted: another app is in front",
        (false, _) => "The words could not be copied",
    };
    Some((Step::Notice, notice("Paste as text", line)))
}

/// ↵ on a ticket's preview: the one write, never repeated (R-16). The card to show, and whether
/// the ticket was made.
async fn make_ticket(app: &AppHandle, plan: &TicketPlan) -> ((Step, CommandView), bool) {
    use hyperme_providers::actions::{Confirmer, Decision, TicketEnd, run_ticket};
    /// The card was the confirmation: ↵ was already pressed.
    struct Pressed;
    impl Confirmer for Pressed {
        async fn confirm(&self, _: &hyperme_core::actions::Preview) -> Decision {
            Decision::Enter
        }
    }
    // Nothing may have changed since the preview: the account still connected and on, and the
    // tool still asking before it runs (review of PR 355).
    if let Err(why) = still_allowed(app, plan) {
        let line = format!("Nothing was created: {why}");
        return ((Step::Notice, notice("Ticket not created", &line)), false);
    }
    let server = match crate::tasks::ticket_server(app, plan) {
        Ok(server) => server,
        Err(why) => return ((Step::Notice, notice("Ticket not created", &why)), false),
    };
    match run_ticket(&server, plan, &Pressed).await {
        Ok(TicketEnd::Created(created)) => {
            let title = match created.number {
                Some(n) => format!("Ticket #{n} created"),
                None => "Ticket created".to_owned(),
            };
            ((Step::Notice, notice(&title, &created.url)), true)
        }
        Ok(TicketEnd::Made) => ((Step::Notice, notice("Ticket created", "")), true),
        Ok(TicketEnd::Dropped) => (
            (Step::Notice, notice("Ticket", "Nothing was created")),
            false,
        ),
        Err(why) => (
            (Step::Notice, notice("Ticket not created", &why.to_string())),
            false,
        ),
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

fn ticket_card(plan: &TicketPlan) -> CommandView {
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
        second: None,
    }
}

fn choose_card(plan: &Plan) -> CommandView {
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
        second: None,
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
    use time::macros::{date, time};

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
