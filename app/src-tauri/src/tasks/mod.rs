//! Daily tasks in the app (specs/92-daily-tasks, slice 7, part A): the scheduler starts at
//! launch with the task store, macOS presence and the job table; its runner rolls the day
//! over, builds the morning card and runs the connectors' sync jobs.
//!
//! What a job does is decided in [`DailyRunner`], tested with a fake clock, a fake UI and a
//! fake syncer on a temporary store. The wiring below it (presence, the MCP pulls, Home) is
//! the macOS app's.

use std::future::Future;
use std::sync::Arc;

use hyperme_core::brief::{self, DayCounts, Meeting, MorningCard, Now, Part, Sources, TodayView};
use hyperme_core::call_sense::{At, CallSense, Reading};
use hyperme_core::chat::DayMeeting;
use hyperme_core::schedule::Zone;
use hyperme_core::scheduler::{Clock, Job, JobKind, JobStatus, JobStore, Runner, SyncRun};
use hyperme_core::sync;
use hyperme_core::tasks::{
    DayRules, Finish, Group, LaterLine, NewTask, Source, TaskId, TaskStore, TaskUpdate, order_later,
};
use hyperme_core::waiting_mark::Group as MarkGroup;
use hyperme_platform::task_store::SqliteTaskStore;
use serde::Serialize;
use time::{Date, Duration, PlainDateTime, UtcDateTime};
use tokio::sync::watch;

mod commands;
mod it;
mod nudges;
mod put_off;
mod runner;
mod server;
mod sheet;
#[cfg(test)]
pub(crate) mod store_wait_tests;
#[cfg(test)]
mod tests;
mod today;

pub use commands::*;
pub use nudges::*;
pub use put_off::*;
pub use runner::*;
pub use server::*;
pub use sheet::*;
pub use today::*;

/// In a rig build, a clock a test moves (`POST /rig/clock/<ms>`, spec 1291 slice 1a).
#[cfg(feature = "rig")]
pub(crate) use crate::rig::clock::RigClock as AppClock;
/// The app's clock, for everything the daily tasks do and the scheduler waits for: the Mac's own.
#[cfg(not(feature = "rig"))]
pub(crate) use hyperme_platform::presence::MacClock as AppClock;

/// In a rig build, somebody is always at the Mac unless a test says otherwise
/// (`POST /rig/presence/<event>`, spec 1291 slice 2c): a hosted Mac has no hand on it.
#[cfg(feature = "rig")]
pub(crate) use crate::rig::clock::input;
#[cfg(not(feature = "rig"))]
pub(crate) use hyperme_platform::presence::last_input as input;

/// The scheduler's control channel and the store, kept while the app runs.
pub struct Tasks {
    commands: tokio::sync::mpsc::UnboundedSender<hyperme_core::scheduler::Command>,
    store: Arc<SqliteTaskStore>,
    alerts: Arc<Alerts>,
    /// The day start and workdays of start-up, and the hour of a day with none as Settings has it
    /// now.
    rules: std::sync::Mutex<DayRules>,
    /// Whether daily tasks run: the config loaded at start-up.
    on: bool,
}

impl Tasks {
    fn rules(&self) -> DayRules {
        *self.lock_rules()
    }

    fn lock_rules(&self) -> std::sync::MutexGuard<'_, DayRules> {
        (self.rules.lock()).unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

/// Whether the scheduler and the daily tasks run: a config that does not load counts as off
/// (AC-3). The 0.2 switch they once waited for was removed on 4 December 2026.
pub(crate) fn should_run_scheduler(config: Option<&hyperme_core::config::Config>) -> bool {
    config.is_some()
}

/// The managed daily-task state, or why there is none: the store could not open, or the config
/// did not load at start-up. Every daily-task path (Home's Today, the connector review) asks this.
fn tasks_on<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
) -> Result<tauri::State<'_, Tasks>, String> {
    use tauri::Manager;
    let tasks = app
        .try_state::<Tasks>()
        .ok_or("Daily tasks are off: the task store could not open")?;
    if !tasks.on {
        return Err("daily tasks are off".to_owned());
    }
    Ok(tasks)
}

/// Tasks done from `from` on, and in all, from the day log, for Insights (spec 235, R-6);
/// `None` while daily tasks are off.
pub fn done_totals(app: &tauri::AppHandle, from: time::Date) -> Option<(u64, u64)> {
    tasks_on(app).ok()?.store.done_totals(from).ok()
}

/// Whether daily tasks run in this app: the store opened and the config loaded.
pub fn daily_tasks_on<R: tauri::Runtime>(app: &tauri::AppHandle<R>) -> bool {
    tasks_on(app).is_ok()
}

fn config(app: &tauri::AppHandle) -> Result<std::sync::Arc<hyperme_core::config::Config>, String> {
    crate::runtime::config(app).map_err(|e| e.to_string())
}

fn registry(
    app: &tauri::AppHandle,
    config: &hyperme_core::config::Config,
) -> Result<hyperme_core::registry::Registry, String> {
    let dir = crate::runtime::data_dir(app).join("presets");
    crate::connectors::app_registry(dir.is_dir().then_some(dir.as_path()), &config.connectors)
}

/// The connectors' registry, from the presets and the config (spec 27: tickets).
pub fn connector_registry(
    app: &tauri::AppHandle,
) -> Result<hyperme_core::registry::Registry, String> {
    registry(app, &*config(app)?)
}

/// The connector settings as they are now, read again at each ask (issue 639): the config and
/// the connectors' registry. The app's reads its own files; a test's reads a settings file of
/// its own, so the app's checks run in a test (#836 item 1).
pub(crate) trait LiveSettings {
    fn config(&self) -> Result<std::sync::Arc<hyperme_core::config::Config>, String>;
    fn registry(&self) -> Result<hyperme_core::registry::Registry, String>;
}

impl LiveSettings for tauri::AppHandle {
    fn config(&self) -> Result<std::sync::Arc<hyperme_core::config::Config>, String> {
        config(self)
    }
    fn registry(&self) -> Result<hyperme_core::registry::Registry, String> {
        connector_registry(self)
    }
}

/// A settings file a test writes, read as the app reads its own (#836 item 1): the config file
/// as `ConfigFile` loads it, and the registry from the built-in presets and its connectors.
#[cfg(test)]
#[derive(Clone)]
pub(crate) struct SettingsFile(std::sync::Arc<hyperme_core::config_file::ConfigFile>);

#[cfg(test)]
impl SettingsFile {
    /// A `config.toml` in a folder of its own under the temporary folder, holding the default
    /// config followed by `connectors`.
    pub(crate) fn new(name: &str, connectors: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("hyperme-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        std::fs::write(
            &path,
            format!("{}\n{connectors}", hyperme_core::config::DEFAULT_CONFIG),
        )
        .unwrap();
        Self(std::sync::Arc::new(
            hyperme_core::config_file::ConfigFile::new(path),
        ))
    }

    /// Writes `connectors` in place of the file's, through `ConfigFile::rewrite` as Settings does.
    pub(crate) fn rewrite(&self, connectors: &str) {
        let text = format!("{}\n{connectors}", hyperme_core::config::DEFAULT_CONFIG);
        self.0.rewrite(|_| Ok(text)).unwrap();
    }
}

#[cfg(test)]
impl LiveSettings for SettingsFile {
    fn config(&self) -> Result<std::sync::Arc<hyperme_core::config::Config>, String> {
        self.0.load().map_err(|e| e.to_string())
    }
    fn registry(&self) -> Result<hyperme_core::registry::Registry, String> {
        crate::connectors::app_registry(None, &self.config()?.connectors)
    }
}

/// The task store for a voice command: only while daily tasks run.
pub fn task_store(app: &tauri::AppHandle) -> Result<Arc<SqliteTaskStore>, String> {
    Ok(tasks_on(app)?.store.clone())
}

/// The job table from the store and the config: the built-in jobs and one sync job per
/// connected connector's server (R-31; specs/97-google-connectors, R-16).
async fn job_table(app: &tauri::AppHandle, store: &SqliteTaskStore) -> Result<Vec<Job>, String> {
    let config = config(app)?;
    let mut builtin = hyperme_core::scheduler::builtin_jobs(&config.tasks);
    let registry = registry(app, &config)?;
    builtin.extend(sync::sync_jobs(&registry, &config.connectors));
    // Issue #745, AC-4: each pull a switched-off tool stops or narrows, once per rebuild.
    sync::log_syncs_off(&sync::syncs_off(&registry, &config.connectors));
    let stored = store.jobs().await.map_err(|e| e.to_string())?;
    Ok(hyperme_core::scheduler::seed(stored, builtin))
}

/// Starts the scheduler (R-30) on `presence`, the events Hyper reads first
/// (`native_bubble::mac::watch_presence`). Called once from setup. Without a store the app runs without daily tasks; with no config it
/// opens the store and starts nothing else.
pub fn start(app: &tauri::AppHandle, presence: hyperme_platform::presence::MacPresence) {
    use tauri::Manager;

    let path = crate::runtime::data_dir(app).join("hyperme.sqlite3");
    let store = match SqliteTaskStore::open(&path) {
        Ok(store) => Arc::new(store),
        Err(e) => {
            tracing::warn!("daily tasks are off: {e}");
            return;
        }
    };
    let file = store.clone();
    hyperme_platform::deleted_words::after_start(move || {
        file.rebuild_once().map_err(|e| e.to_string())
    });
    let loaded = config(app).ok();
    let rules = loaded.as_deref().map(|c| c.day_rules()).unwrap_or_default();
    let (commands, commands_rx) = tokio::sync::mpsc::unbounded_channel();
    let on = should_run_scheduler(loaded.as_deref());
    let alerts = Arc::new(Alerts::new(store.clone()));
    // The store stays open either way: the connectors keep their counts and cache in it.
    app.manage(Tasks {
        commands,
        store: store.clone(),
        alerts: alerts.clone(),
        rules: std::sync::Mutex::new(rules),
        on,
    });
    // With no config: no scheduler, no roll-over, no morning card and no nudges. Dropping the
    // receiver makes every command to the scheduler a no-op.
    if !on {
        drop(commands_rx);
        return;
    }
    // From here every write to the store leaves its alerts right (specs/1291-alerts, R-16), by the
    // rules of Settings (R-62).
    if let Some(config) = &loaded {
        store.plan_by_rules(config.alerts.rules);
    }
    store.plan_alerts_by(Arc::new(AppClock));
    let (signals_tx, mut signals) = tokio::sync::mpsc::unbounded_channel();
    // Home's Home page showed Today: what arrived until now is no longer "new" (R-21), the dot
    // goes, and Today's part of the mark on Hyper clears (spec 391, R-13). Its waiting part
    // stays: Home's Home page does not list waiting items yet (review of PR 535).
    {
        use tauri_specta::Event as _;
        let app = app.clone();
        crate::events::HomeBlockViewed::listen_any(&app.clone(), move |event| {
            match page_look(&event.payload.0) {
                Some(PageLook::Opened) => today_seen(&app),
                Some(look) => today_shown(&app, look),
                None => {}
            }
        });
    }
    let app = app.clone();
    {
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            while let Some(signal) = signals.recv().await {
                // The scheduler sends this once, at a job's second failure in a day (R-36).
                let hyperme_core::scheduler::Signal::JobFailed { job } = signal;
                tracing::warn!("job {job} failed twice today");
                let alert = match config(&app).and_then(|c| Ok((registry(&app, &c)?, c))) {
                    Ok((registry, config)) => failed_alert(&job, &registry, &config.connectors),
                    Err(_) => crate::pill::AlertView {
                        title: "Job failed".to_owned(),
                        detail: format!("{job} failed twice today"),
                        action: "Fix".to_owned(),
                        link: None,
                        copy: None,
                        later: None,
                    },
                };
                crate::runtime::rise_on_its_own(
                    &app,
                    crate::pill::Card::Alert(alert),
                    crate::pill::OwnCard::alert(&format!("job:{job}")),
                );
            }
        });
    }
    crate::runtime::show_pause(&app);
    let paused_until = alerts.paused(AppClock.now());
    tauri::async_runtime::spawn(keep_the_alert(app.clone(), alerts.clone()));
    let sense = app.state::<Arc<dyn CallSense>>();
    tauri::async_runtime::spawn(notice_calls(sense.subscribe(), alerts.clone()));
    tauri::async_runtime::spawn(async move {
        let jobs = match job_table(&app, &store).await {
            Ok(jobs) => jobs,
            Err(e) => {
                tracing::warn!("daily tasks are off: {e}");
                return;
            }
        };
        let runner = DailyRunner {
            store: store.clone(),
            alerts,
            clock: AppClock,
            rules,
            syncer: Arc::new(McpSyncer {
                app: app.clone(),
                store: store.clone(),
            }),
            syncs: Arc::default(),
            ui: AppUi(app.clone()),
        };
        hyperme_core::scheduler::run(hyperme_core::scheduler::Parts {
            clock: AppClock,
            presence,
            runner,
            store: SharedStore(store),
            jobs,
            paused_until,
            commands: commands_rx,
            signals: signals_tx,
        })
        .await;
    });
}

/// The morning card's content now, for a day question (spec 271, R-6).
pub async fn day_card(app: &tauri::AppHandle) -> Result<MorningCard, String> {
    let (store, rules) = state(app)?;
    let runner = DailyRunner {
        store: store.clone(),
        alerts: tasks_on(app)?.alerts.clone(),
        clock: AppClock,
        rules,
        syncer: Arc::new(McpSyncer {
            app: app.clone(),
            store,
        }),
        syncs: Arc::default(),
        ui: AppUi(app.clone()),
    };
    runner.day_card().await
}

/// What Chat's `day_context` tool returns for `range` (spec 271, R-15): titles, times and
/// states of the tasks and meetings, and the guests' names, from the store and the calendar cache only.
pub async fn day_context(app: &tauri::AppHandle, range: &str) -> Result<String, String> {
    let (store, rules) = state(app)?;
    day_context_in(&store, &AppClock, &rules, AppClock.now(), range).await
}

/// [`day_context`] from `store` at `now` in `zone`.
pub(crate) async fn day_context_in(
    store: &SqliteTaskStore,
    zone: &(dyn Zone + Sync),
    rules: &DayRules,
    now: UtcDateTime,
    range: &str,
) -> Result<String, String> {
    let (today, day_began_ms) = today_of(zone, rules, now);
    let last = today.checked_add(Duration::days(6)).unwrap_or(today);
    let mut tasks = store
        .tasks_between(today, last)
        .map_err(|e| e.to_string())?;
    // Today's list as Home shows it (#902): undated tasks and those from before today.
    let known: std::collections::HashSet<TaskId> = tasks.iter().map(|t| t.id).collect();
    let snapshot = store
        .snapshot(today, day_began_ms, ms(now))
        .await
        .map_err(|e| e.to_string())?;
    tasks.extend(snapshot.into_iter().filter(|t| !known.contains(&t.id)));
    tasks.sort_by_key(|t| t.id);
    let mut meetings = Vec::new();
    for offset in 0..7 {
        let Some(day) = today.checked_add(Duration::days(offset)) else {
            break;
        };
        let list = sync::events_on(store, day, zone)?
            .into_iter()
            .map(|m| DayMeeting {
                title: m.title,
                start: m.start.to_offset(zone.offset_at(m.start)).time(),
                end: m.end.to_offset(zone.offset_at(m.end)).time(),
                guests: m.attendees,
            })
            .collect();
        meetings.push((day, list));
    }
    Ok(hyperme_core::chat::day_context(range, today, ms(now), &tasks, &meetings).to_string())
}

/// Runs one job now, by name, such as `sync:google-calendar` for ⌘R in Calendar (spec 232,
/// R-17). Refused while daily tasks are off.
pub fn run_job(app: &tauri::AppHandle, job: &str) -> Result<(), String> {
    let tasks = tasks_on(app)?;
    tasks
        .commands
        .send(hyperme_core::scheduler::Command::Run {
            job: job.to_owned(),
        })
        .map_err(|_| "the scheduler is not running".to_owned())
}

/// One account's client for one remote server, for a read the Calendar section makes outside
/// the cache (spec 232, R-13).
pub fn remote_server_for(
    connector: &hyperme_core::registry::Connector,
    server: &hyperme_core::registry::Server,
    account: &str,
    store: &Arc<SqliteTaskStore>,
) -> Result<Option<hyperme_providers::mcp::RemoteServer>, String> {
    server::remote_server(connector, server, account, store)
}

/// The connectors changed (an account added, removed, switched): rebuild the job table.
pub fn jobs_changed(app: &tauri::AppHandle) {
    let Ok(tasks) = tasks_on(app) else {
        return;
    };
    // An account removed took its meetings with it (spec 1291, R-16).
    plan_nudges(app);
    let (commands, store, app) = (tasks.commands.clone(), tasks.store.clone(), app.clone());
    tauri::async_runtime::spawn(async move {
        match job_table(&app, &store).await {
            Ok(jobs) => {
                let _ = commands.send(hyperme_core::scheduler::Command::SetJobs { jobs });
            }
            Err(e) => tracing::warn!("jobs not rebuilt: {e}"),
        }
    });
}

// --- Commands from Home ----------------------------------------------------------------------

/// The app's one connection to `hyperme.sqlite3`, opened at start-up; `None` when it could not
/// open. The connectors keep their request counts and cached data in the same file.
pub fn shared_store<R: tauri::Runtime>(app: &tauri::AppHandle<R>) -> Option<Arc<SqliteTaskStore>> {
    use tauri::Manager;
    app.try_state::<Tasks>().map(|tasks| tasks.store.clone())
}

pub(crate) fn state(app: &tauri::AppHandle) -> Result<(Arc<SqliteTaskStore>, DayRules), String> {
    let tasks = tasks_on(app)?;
    Ok((tasks.store.clone(), tasks.rules()))
}

/// The day start and workdays a command or a question reads its date words by (spec 92, Day
/// start): Today's own rules while daily tasks run, so the two never disagree; else `config`'s.
pub(crate) fn command_rules(
    app: &tauri::AppHandle,
    config: &hyperme_core::config::Config,
) -> DayRules {
    state(app).map_or_else(|_| config.day_rules(), |(_, rules)| rules)
}

/// What "it" may mean among the `open` to-dos, in a reminder said now (specs/1291-alerts, R-42).
pub(crate) fn it(app: &tauri::AppHandle, open: &[hyperme_core::tasks::Task]) -> Vec<TaskId> {
    let open: Vec<TaskId> = open.iter().map(|task| task.id).collect();
    tasks_on(app).map_or_else(
        |_| Vec::new(),
        |tasks| tasks.alerts.it(AppClock.now(), &open),
    )
}

/// A voice command added or changed `ids`: for the next minutes "it" may mean them (R-42).
pub(crate) fn wrote_by_voice(app: &tauri::AppHandle, ids: &[TaskId]) {
    if let Ok(tasks) = tasks_on(app) {
        tasks.alerts.wrote_by_voice(ids, AppClock.now());
    }
}

/// Today was shown, in Home's Home page or the quick sheet's Today tab (R-21; spec 391, R-13):
/// what arrived until now is no longer "new", and Today's part of the mark on Hyper clears;
/// Home's dot follows the mark, so it stays while a waiting item is unseen (AC-12).
pub(crate) fn today_seen(app: &tauri::AppHandle) {
    // An alert that is up is being looked at (specs/1291-alerts, R-9).
    if let Ok(tasks) = tasks_on(app)
        && tasks.alerts.looked(AppClock.now())
    {
        plan_nudges(app);
    }
    today_shown(app, PageLook::Opened);
}

/// The user asked for Home's page that holds Today ([`Alerts::opens`]).
pub(crate) fn today_opens(app: &tauri::AppHandle) {
    if let Ok(tasks) = tasks_on(app) {
        tasks.alerts.opens();
    }
}

/// Today opens now for "Pick a day and time" on an alert ([`Alerts::asks_when`]).
pub(crate) fn asks_when(app: &tauri::AppHandle) {
    if let Ok(tasks) = tasks_on(app) {
        tasks.alerts.asks_when();
    }
}

/// What Home's Home page says of Today with `HomeBlockViewed`.
#[derive(Debug, PartialEq, Eq)]
enum PageLook {
    /// The user went to the page.
    Opened,
    /// HyperMe redrew it where it was, after a sync or a voice command.
    Redrawn,
    /// The user asked for the page where it already was. An alert that is up stays, as before.
    Again,
}

impl PageLook {
    /// The part of the mark on Hyper that was looked at. A redraw is nobody's look: a card that waits
    /// or was missed keeps its mark, and what is new in Today goes by itself.
    fn sees(&self) -> Option<MarkGroup> {
        match self {
            PageLook::Opened | PageLook::Again => Some(MarkGroup::Today),
            PageLook::Redrawn => None,
        }
    }
}

fn page_look(payload: &str) -> Option<PageLook> {
    match payload {
        "today" => Some(PageLook::Opened),
        "today-redrawn" => Some(PageLook::Redrawn),
        "today-again" => Some(PageLook::Again),
        _ => None,
    }
}

/// Today is on screen, opened or redrawn: what is new there clears. An alert that is up stays: a
/// Home left open behind another app is redrawn by every sync, and nobody looked (specs/1291-alerts,
/// R-9).
fn today_shown(app: &tauri::AppHandle, look: PageLook) {
    {
        // A read of Today that began before this look no longer sets the dot (review of PR 538).
        let mut reads = lock_reads();
        reads.look();
        if let Ok((store, rules)) = state(app) {
            let now = AppClock.now();
            let (today, _) = today_of(&AppClock, &rules, now);
            let _ = store.mark_seen(today, ms(now));
            crate::home::set_today_new(app, false);
        }
    }
    // Missed cards clear even with daily tasks off (review of PR 535).
    if let Some(group) = look.sees() {
        crate::waiting_mark::look(app, group);
    }
}

/// Today's looks and reads in this run (review of PR 538; #1134): a read of Today sets Home's dot
/// only if no look came while it ran, so it never relights the dot over a look, and only if no
/// read that began after it has set the dot already, so an older read never undoes a newer one.
static READS: std::sync::Mutex<Reads> = std::sync::Mutex::new(Reads {
    looks: 0,
    started: 0,
    applied: 0,
});

fn lock_reads() -> std::sync::MutexGuard<'static, Reads> {
    // A look keeps it while it writes to the store, and Home and the quick panel may both show Today.
    hyperme_platform::store_lock::lock(&READS)
}

/// How many times Today was looked at, how many reads of it began, and the newest read that set
/// Home's dot.
#[derive(Debug, Default)]
struct Reads {
    looks: u64,
    started: u64,
    applied: u64,
}

/// Where a read of Today began: the looks until then and the read's own number.
#[derive(Debug, Clone, Copy)]
struct Began {
    looks: u64,
    read: u64,
}

impl Reads {
    fn look(&mut self) {
        self.looks += 1;
    }

    fn begin(&mut self) -> Began {
        self.started += 1;
        Began {
            looks: self.looks,
            read: self.started,
        }
    }

    /// Home's dot after the read that began at `began`: on when Today holds something new, off
    /// when it does not (an undo took the new task away), and as it was when the read failed,
    /// Today was looked at meanwhile, or a read that began later already set it.
    fn end(&mut self, has_new: Result<bool, String>, began: Began) -> Option<bool> {
        if began.looks != self.looks || began.read < self.applied {
            return None;
        }
        let on = has_new.ok()?;
        self.applied = began.read;
        Some(on)
    }
}

/// Today's tasks changed outside Home's page (a scheduler job, a voice command or its undo):
/// Home reloads, the nudges are planned again, and Today's part of the mark follows whether Today
/// holds something new (R-21; [`Reads::end`]). Its change refreshes the mark on Hyper, which
/// decides Home's dot; without one the mark is still read, since a rolled-over task or a
/// connector's OK may have begun or ended (spec 391, slice 5, R-12).
pub(crate) fn today_changed(app: &tauri::AppHandle) {
    crate::home::refresh(app, "home");
    plan_nudges(app);
    today_follows(app);
}

/// A to-do was put off, came back or was put back with Home not asking (specs/1291-alerts, R-33):
/// an open Home reads its list again in place, so what is being typed stays, and the page does not
/// say it was looked at, which would let go of the alert that has just risen.
pub(crate) fn today_moved(app: &tauri::AppHandle) {
    crate::home::refresh(app, "today");
    today_follows(app);
}

/// What follows a change in Today outside Home's page: the quick panel and the mark.
fn today_follows(app: &tauri::AppHandle) {
    // Spec 1049 (#1107): the native panel's To do follows a task added or changed elsewhere.
    crate::quick_panel::mac::todo_changed(app);
    let began = lock_reads().begin();
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let has_new = page_now(&app).await.map(|page| page.has_new);
        let mut reads = lock_reads();
        match reads.end(has_new, began) {
            Some(on) => crate::home::set_today_new(&app, on),
            None => crate::waiting_mark::refresh(&app),
        }
    });
}

/// The store as the scheduler's job table.
struct SharedStore(Arc<SqliteTaskStore>);

impl JobStore for SharedStore {
    async fn jobs(&self) -> Result<Vec<Job>, hyperme_core::tasks::TaskError> {
        self.0.jobs().await
    }
    async fn save_job(&self, job: &Job) -> Result<(), hyperme_core::tasks::TaskError> {
        self.0.save_job(job).await
    }
}

struct AppUi(tauri::AppHandle);

impl Ui for AppUi {
    fn refresh(&self) {
        today_changed(&self.0);
    }
    fn came_back(&self) {
        today_moved(&self.0);
    }
    fn morning(&self, card: &MorningCard, update: bool, moments: Vec<String>) {
        let view = crate::pill::morning_view_in(card, crate::runtime::card_room(&self.0));
        let shown = crate::pill::moments_shown(card, &view, moments);
        let own = crate::pill::OwnCard::morning(shown);
        let view = crate::pill::Card::Morning(view);
        if update {
            crate::runtime::redraw_morning(&self.0, view, own);
        } else {
            crate::runtime::rise_on_its_own(&self.0, view, own);
        }
    }
    fn alerts(&self) {
        alerts_changed();
    }
    fn day_began(&self) {
        crate::meetings::tidy(&self.0);
    }
    fn sync_ended(&self, job: &str) {
        // ⌘R may start again, and an open Calendar reloads (spec 232, R-17, R-19).
        crate::calendar::sync_ended(&self.0, job);
    }
}

/// Asks the scheduler to plan the alerts again ([`Runner::plan_alerts`]). Called after every job
/// (a sync brings new meetings), after every change in Home and when an alert left the screen.
pub(crate) fn plan_nudges(app: &tauri::AppHandle) {
    if let Ok(tasks) = tasks_on(app) {
        let _ = tasks
            .commands
            .send(hyperme_core::scheduler::Command::PlanAlerts);
    }
}

/// Plans the alerts again before this returns, off the main thread. What they keep in memory holds the
/// to-dos' titles, and an alert that is asked for before the scheduler plans takes its words from there:
/// a to-do that was forgotten must not speak again (spec 12, R-19).
pub(crate) fn plan_alerts_now(app: &tauri::AppHandle) {
    if let Ok(tasks) = tasks_on(app) {
        tasks.alerts.plan(&AppClock);
    }
}

/// Whether today's morning card is still to rise and its time has come (specs/1291-alerts, R-12):
/// the to-dos wait for it. Not while its job builds it: an alert of to-dos that rises in that moment
/// gives its place to the card.
pub(crate) fn morning_due(app: &tauri::AppHandle) -> bool {
    let (Ok(tasks), Ok(config)) = (tasks_on(app), config(app)) else {
        return false;
    };
    morning_waits(
        &tasks.store,
        &config.tasks.morning(),
        &tasks.rules(),
        &AppClock,
    )
}

/// [`morning_due`] by `clock`. From its time on it reads the store each time it is asked.
fn morning_waits(
    store: &SqliteTaskStore,
    morning: &hyperme_core::schedule::Schedule,
    rules: &DayRules,
    clock: &dyn hyperme_core::alerts::PlanTime,
) -> bool {
    let now = clock.plan_now();
    let (today, _) = today_of(clock, rules, now);
    hyperme_core::schedule::on_presence(morning, now, clock) && store.morning_at(today) == Ok(None)
}

/// A row of Settings' Alerts group changed: the next moments, and the next day put off to, follow
/// at once (specs/1291-alerts, R-62).
pub(crate) fn follow_alert_settings(app: &tauri::AppHandle) {
    let (Ok(tasks), Ok(config)) = (tasks_on(app), config(app)) else {
        return;
    };
    tasks.lock_rules().no_hour = config.alerts.no_hour;
    tasks.store.plan_by_rules(config.alerts.rules);
    plan_nudges(app);
}

/// Whether the user paused the alerts (specs/1291-alerts, R-61).
pub(crate) fn alerts_paused(app: &tauri::AppHandle) -> bool {
    tasks_on(app).is_ok_and(|tasks| tasks.alerts.paused(AppClock.now()).is_some())
}

/// The menu's "Pause alerts for 1 hour" was pressed, or "Resume alerts" (`resume`), as the line
/// read then (specs/1291-alerts, R-61).
pub(crate) fn pause_or_resume(app: &tauri::AppHandle, resume: bool) {
    let Ok(tasks) = tasks_on(app) else {
        return;
    };
    // One resumed is over now: [`keep_the_alert`] ends it as it does at its hour.
    if let Some(until) = tasks.alerts.pressed(resume, AppClock.now()) {
        let _ = tasks
            .commands
            .send(hyperme_core::scheduler::Command::Pause { until });
        crate::runtime::show_pause(app);
    }
    alerts_changed();
}

/// A pause ended: the menu says so, and the scheduler, which woke for its hour or is told now,
/// shows the morning card and plans the alerts again.
fn pause_ended(app: &tauri::AppHandle) {
    crate::runtime::show_pause(app);
    if let Ok(tasks) = tasks_on(app) {
        let _ = tasks
            .commands
            .send(hyperme_core::scheduler::Command::Resume);
        // Paused again meanwhile: the scheduler has to wake for that end too.
        if let Some(until) = tasks.alerts.paused(AppClock.now()) {
            let _ = tasks
                .commands
                .send(hyperme_core::scheduler::Command::Pause { until });
        }
    }
}

/// Something the alert depends on changed: the plan, who is there, what is on the panel, a
/// dictation (specs/1291-alerts, section 5). Any thread, any lock held; many at once are one.
pub(crate) fn alerts_changed() {
    ALERTS_CHANGED.notify_one();
}

static ALERTS_CHANGED: tokio::sync::Notify = tokio::sync::Notify::const_new();

/// The one place that decides what alert is up, for the life of the app: asked by
/// [`alerts_changed`], and by its own wait only while an alert is up, or one waits for a work of
/// Hyper's, for a panel that refused it, for a card left alone or late to rise, or for the end of
/// its hour in a call (R-70).
async fn keep_the_alert(app: tauri::AppHandle, alerts: Arc<Alerts>) {
    let mut again: Option<std::time::Duration> = None;
    loop {
        match again {
            Some(wait) => {
                let _ = tokio::time::timeout(wait, ALERTS_CHANGED.notified()).await;
            }
            None => ALERTS_CHANGED.notified().await,
        }
        let resumed = alerts.pause_over(AppClock.now());
        if resumed {
            pause_ended(&app);
        }
        again = crate::runtime::say_alert(&app, &alerts);
        // After the alert: a card in its place first could keep a meeting's Join back (R-6). With
        // one up they rise when it goes.
        if resumed {
            crate::runtime::rise_held_when_free(&app);
        }
    }
}

/// Tells the alerts who uses the microphone, for the life of the app (specs/1291-alerts, R-60). The
/// sensor also tells of sound, and every 2 seconds while a meeting is recorded: only what is new of
/// a call asks for the alert.
async fn notice_calls(mut readings: watch::Receiver<Arc<Reading>>, alerts: Arc<Alerts>) {
    loop {
        let reading = readings.borrow_and_update().clone();
        if alerts.hear(&reading, crate::call_sense::now()) {
            alerts_changed();
        }
        if readings.changed().await.is_err() {
            return;
        }
    }
}

/// HyperMe records a meeting since `since`, on the clock of [`crate::call_sense::now`], or none any
/// more: that is a call for the alerts, with no 30 seconds (specs/1293-meetings, R-11). Any thread;
/// it waits for nothing, and does nothing while there are no daily tasks. The recorder says it at each
/// change (`meetings::wiring`).
pub(crate) fn meeting_recorded<R: tauri::Runtime>(app: &tauri::AppHandle<R>, since: Option<At>) {
    let Ok(tasks) = tasks_on(app) else {
        return;
    };
    if tasks.alerts.record(since, crate::call_sense::now()) {
        alerts_changed();
    }
}

/// The moments `keys` left, answered or let go (specs/1291-alerts, R-7, R-9): they never speak
/// again, and a to-do answered before it was due is silent at its time. Written before this
/// returns, so a quit cannot lose an answer.
pub(crate) fn alert_left(
    app: &tauri::AppHandle,
    keys: &[String],
    state: hyperme_core::alerts::State,
) {
    let Ok(tasks) = tasks_on(app) else {
        return;
    };
    tasks.alerts.left(keys, state, AppClock.now());
    if state == hyperme_core::alerts::State::Answered {
        for key in keys {
            crate::waiting_mark::answered(app, &crate::pill::alert_mark(key).0);
        }
    }
    plan_nudges(app);
}
