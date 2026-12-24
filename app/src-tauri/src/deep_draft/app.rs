//! The run of a deep draft in the app: what is looked up on this Mac, the one run, and its end.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use hyperme_core::config::{Config, DeepProject};
use hyperme_core::deep::asks::Reply;
use hyperme_core::deep::claude::{self, Claude};
use hyperme_core::deep::policy::RunPolicy;
use hyperme_core::deep::run::{Account, Action, Failure, RunSpec};
use hyperme_core::mail::deep;
use hyperme_core::mail::draft::{self, ReadForReply, WhileAllowed};
use hyperme_platform::agent::checked::{Checked, OURS};
use hyperme_platform::agent::{self, NotStarted, Say};
use tauri::{AppHandle, Manager};
use tokio::sync::mpsc;

use super::{
    ALREADY_RUNNING, NOT_LET_GO, Ready, Step, Told, Watch, failure_view, start_view, stopped_view,
};
use crate::mail_draft::{self, DraftCard, Target, failed_view, label_of};
use crate::pill::CommandView;
use crate::runtime;
use crate::voice_commands::{self, End, Said, Step as Command};

/// The record of the contract check (R-12), and the processes that live (R-43), the run's and a
/// short question's, in HyperMe's data folder.
const CHECKED: &str = "claude-code-checked.json";
const RUNNING: &str = "deep-run.json";
const ASKING: &str = "deep-question.json";

/// How long Claude Code may take over a short question about itself.
const QUESTION_LIMIT: Duration = Duration::from_secs(10);

/// Held from before a run starts until its last process is gone (R-6).
static ONE_RUN: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// Held while Claude Code is asked a short question: two at once would share one note.
static ONE_QUESTION: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// HyperMe is ending: no run starts any more.
static ENDING: AtomicBool = AtomicBool::new(false);

type Next = (Command, CommandView);

/// At launch: ends the run a crash left behind (R-43). No run starts until that is done.
pub fn launch(app: &AppHandle) {
    let data = runtime::data_dir(app);
    if !data.join(RUNNING).exists() && !data.join(ASKING).exists() {
        return;
    }
    tauri::async_runtime::spawn(async move {
        let _one = (ONE_RUN.lock().await, ONE_QUESTION.lock().await);
        let ended = tokio::task::spawn_blocking(move || end_left(&data)).await;
        if ended.unwrap_or(false) {
            tracing::warn!("deep draft: ended a run that was left behind");
        }
    });
}

/// At the end of HyperMe, which drops nothing: ends the run that lives. Claude Code would go on
/// without its host. `data` is HyperMe's data folder.
pub fn quit(data: &Path) {
    ENDING.store(true, Ordering::SeqCst);
    if end_left(data) {
        tracing::info!("deep draft: ended with HyperMe");
    }
}

/// Ends every process that is written down in `data`. Whether there was one.
fn end_left(data: &Path) -> bool {
    let end = |name: &str| {
        let record = data.join(name);
        record.exists() && agent::end_leftover(&record)
    };
    let (run, question) = (end(RUNNING), end(ASKING));
    run || question
}

/// ⌘↵ or Deep task on a quick Draft's card: the start card, unless the card was closed or
/// another came while Claude Code was looked at.
pub fn pressed(app: &AppHandle, card: DraftCard, mut said: Said) {
    let app = app.clone();
    let seen = runtime::shown_now(&app);
    said.steps.push("Deep task".to_owned());
    tauri::async_runtime::spawn(async move {
        let next = start_card(&app, card.target, said).await;
        if runtime::card_still_shown(&app, seen) {
            runtime::show_command_card(&app, next.0, next.1);
        } else {
            voice_commands::dropped(&app, next.0);
        }
    });
}

/// Enter on a deep draft's card.
pub async fn main(app: &AppHandle, step: Step, said: Said) -> Option<Next> {
    match step {
        Step::Failed(target) | Step::Stopped(target) => Some(start_card(app, target, said).await),
        Step::Start(target, told) => {
            let Some(id) = runtime::draft_write_begins(app, &target.account) else {
                voice_commands::ended(app, End::Dropped, &said, None);
                let mut view = runtime::writing_view(app);
                view.note = Some(ALREADY_RUNNING.to_owned());
                return Some((Command::Notice(None), view));
            };
            let (step, mut view) = run(app, id, target, *told, said).await;
            view.write = std::num::NonZeroU64::new(id);
            Some((step, view))
        }
    }
}

fn deep(step: Step, said: Said) -> Command {
    Command::Mail {
        step: mail_draft::Step::Deep(step),
        said: Some(said),
    }
}

/// The first project of the config, while the switch is on.
fn project(app: &AppHandle) -> Result<(Option<String>, DeepProject), String> {
    let config = runtime::config(app).map_err(|e| e.to_string())?;
    project_of(&config)
}

fn project_of(config: &Config) -> Result<(Option<String>, DeepProject), String> {
    let project = config.deep_runs.usable().first().cloned();
    let project = project.ok_or("Deep tasks are off, or have no project, in the config")?;
    Ok((config.deep_runs.claude_path.clone(), project))
}

async fn start_card(app: &AppHandle, target: Target, said: Said) -> Next {
    let (given, project) = match project(app) {
        Ok(found) => found,
        Err(why) => return off(app, said, &why),
    };
    let ready = match account(app) {
        Some(account) => look(&checked(app), &account, given.as_deref()).await.0,
        None => Ready::Missing,
    };
    told(app, target, project, &ready, said)
}

fn told(app: &AppHandle, target: Target, project: DeepProject, ready: &Ready, said: Said) -> Next {
    let view = start_view(&project, ready);
    match ready {
        Ready::Yes(sign_in) if view.main.is_some() => {
            let sign_in = *sign_in;
            let told = Box::new(Told { project, sign_in });
            (deep(Step::Start(target, told), said), view)
        }
        _ => {
            // Nothing to start: the card only says why.
            voice_commands::ended(app, End::Failed, &said, None);
            (Command::Notice(None), view)
        }
    }
}

fn off(app: &AppHandle, said: Said, why: &str) -> Next {
    voice_commands::ended(app, End::Failed, &said, None);
    (
        Command::Notice(None),
        failed_view("No draft from the deep task", why, false),
    )
}

/// A path of the config's, whose `~/` is the home folder.
fn whole(path: &str, home: &Path) -> PathBuf {
    match path.strip_prefix("~/") {
        Some(rest) => home.join(rest),
        None => PathBuf::from(path),
    }
}

fn account(app: &AppHandle) -> Option<Account> {
    Some(Account {
        home: app.path().home_dir().ok()?,
        user: std::env::var("USER").unwrap_or_default(),
        language: std::env::var("LANG").unwrap_or_else(|_| "en_US.UTF-8".to_owned()),
        temporary: std::env::temp_dir(),
    })
}

fn checked(app: &AppHandle) -> PathBuf {
    runtime::data_dir(app).join(CHECKED)
}

/// Claude Code as it is on this Mac now, and what to start when it is the one that passed the
/// check. It is asked nothing but its version until it is.
async fn look(
    record: &Path,
    account: &Account,
    given: Option<&str>,
) -> (Ready, Option<(PathBuf, String)>) {
    let given = given.map(|path| whole(path, &account.home));
    let Some(program) = agent::find_program("claude", given.as_deref(), &account.home) else {
        return (Ready::Missing, None);
    };
    let _one = ONE_QUESTION.lock().await;
    let note = record.with_file_name(ASKING);
    // An answer of nothing when it says none.
    let ask = async |args: &[&str]| {
        if ENDING.load(Ordering::SeqCst) {
            return Ok(String::new());
        }
        let Some(question) = claude::question(&program, account, args) else {
            return Ok(String::new());
        };
        match agent::ask(&question, QUESTION_LIMIT, &note).await {
            Ok(lines) => Ok(lines.join("\n")),
            Err(NotStarted::NotLetGo(_)) => {
                tracing::warn!("deep draft: not asked, not let go");
                Err((Ready::NotLetGo, None))
            }
            Err(_) => Ok(String::new()),
        }
    };
    let Some(version) = Checked::version_of(record, &program, OURS) else {
        return match ask(&["--version"]).await {
            Ok(says) => {
                let version = says.split_whitespace().next().map(deep::shown);
                (Ready::Unchecked(version), None)
            }
            Err(not) => not,
        };
    };
    let sign_in = match ask(claude::SIGN_IN).await {
        Ok(answer) => claude::sign_in(&answer),
        Err(not) => return not,
    };
    (Ready::Yes(sign_in), Some((program, version)))
}

/// Looks again at Enter: the program to start, when all is still as the start card told. It may
/// have been updated since (R-12).
async fn as_told(
    record: &Path,
    account: &Account,
    given: Option<&str>,
    project: &DeepProject,
    told: &Told,
) -> Result<(PathBuf, String), Not> {
    let (ready, program) = look(record, account, given).await;
    let same = *project == told.project && ready == Ready::Yes(told.sign_in);
    program.filter(|_| same).ok_or(Not::Changed(ready))
}

/// What starts is what passed the check.
fn still(record: &Path, (program, version): &(PathBuf, String)) -> Result<(), Not> {
    if Checked::version_of(record, program, OURS).as_ref() == Some(version) {
        Ok(())
    } else {
        Err(Not::Changed(Ready::Unchecked(None)))
    }
}

/// The program that passed the check, with what `gather` brings: looked at before it, and once more
/// after, since the read of the mail may wait.
async fn as_checked<T>(
    record: &Path,
    account: &Account,
    given: Option<&str>,
    project: &DeepProject,
    told: &Told,
    gather: impl Future<Output = Result<T, Not>>,
) -> Result<((PathBuf, String), T), Not> {
    let claude = as_told(record, account, given, project, told).await?;
    let gathered = gather.await?;
    still(record, &claude)?;
    Ok((claude, gathered))
}

/// Why a run gave no reply.
#[derive(Debug)]
enum Not {
    Stopped,
    /// A card of its own.
    View(Box<CommandView>),
    /// It is no longer as the start card told: that card again.
    Changed(Ready),
    /// In a line, before Claude Code was started.
    Before(String),
}

/// The run `id`, from Enter to the card with its reply.
async fn run(app: &AppHandle, id: u64, target: Target, was: Told, said: Said) -> Next {
    let (given, project) = match project(app) {
        Ok(found) => found,
        Err(why) => return off(app, said, &why),
    };
    let (say, mut heard) = mpsc::channel(32);
    let weak = say.downgrade();
    let running = Running::start(app, id, &project.name, say);
    let went = tokio::select! {
        biased;
        // Nothing is said before the run listens but that it is over.
        _ = heard.recv() => Err(Not::Stopped),
        ready = prepare(app, &target, given.as_deref(), &project, &was) => ready,
    };
    let went = match went {
        Ok((spec, connector, read)) => {
            let limit = Duration::from_secs(u64::from(project.time_limit_min) * 60);
            let record = runtime::data_dir(app).join(RUNNING);
            let drawn: Drawn<'_> = (&running.watch, &|| running.draw());
            drive(spec, limit, &project, &record, drawn, weak, &mut heard)
                .await
                .map(|reply| (reply, connector, read))
        }
        Err(not) => Err(not),
    };
    let watch = running.end();
    match went {
        Ok((reply, connector, read)) => {
            tracing::info!("deep draft: a reply");
            finished(app, target, said, connector, read, reply, watch)
        }
        Err(Not::Stopped) => {
            tracing::info!("deep draft: stopped");
            // Said already where it was stopped: this result is no longer wanted.
            (deep(Step::Stopped(target), said), stopped_view())
        }
        Err(Not::Changed(ready)) => told(app, target, project, &ready, said),
        Err(Not::View(view)) => (deep(Step::Failed(target), said), *view),
        Err(Not::Before(why)) => (
            deep(Step::Failed(target), said),
            failed_view("No draft from the deep task", &why, true),
        ),
    }
}

/// The Draft card with the reply, as a quick draft's but for its header and its notes.
fn finished(
    app: &AppHandle,
    target: Target,
    said: Said,
    connector: String,
    read: ReadForReply,
    reply: deep::DeepReply,
    watch: Watch,
) -> Next {
    if let Some(chat) = &target.chat {
        crate::mail_summary::shown(
            chat.thread,
            &crate::mail_summary::mail_of(&target),
            &reply.body,
        );
    }
    let card = card_of(target, connector, read, reply, watch);
    match mail_draft::rebuilt(app, &card) {
        Ok(view) => (
            Command::Mail {
                step: mail_draft::Step::Card(Box::new(card)),
                said: Some(said),
            },
            view,
        ),
        Err(why) => off(app, said, &why),
    }
}

/// Who it goes to, its subject and its thread are what HyperMe read, never the agent's (R-8).
fn card_of(
    target: Target,
    connector: String,
    read: ReadForReply,
    reply: deep::DeepReply,
    watch: Watch,
) -> DraftCard {
    let notes = watch.notes(&reply);
    DraftCard {
        target,
        connector,
        fields: read.fields,
        original: reply.body.clone(),
        body: reply.body,
        thread: read.thread,
        deep: Some(Box::new(notes)),
    }
}

/// Reads the thread as a quick draft does (R-8) and builds the run. Enter on the start card was
/// the user's yes to the read.
async fn prepare(
    app: &AppHandle,
    target: &Target,
    given: Option<&str>,
    project: &DeepProject,
    told: &Told,
) -> Result<(RunSpec, String, ReadForReply), Not> {
    let before = Not::Before;
    let account = account(app).ok_or_else(|| before("There is no home folder".to_owned()))?;
    let record = checked(app);
    let gather = async {
        let mut folders = Vec::new();
        for folder in &project.folders {
            let real = std::fs::canonicalize(whole(folder, &account.home));
            folders.push(real.map_err(|_| before(format!("{folder} is not there")))?);
        }
        let policy = RunPolicy::new(folders, project.presets.clone(), &project.secret_patterns)
            .map_err(|error| before(error.to_string()))?;
        let schema =
            deep::schema().ok_or_else(|| before("HyperMe can't check a draft".to_owned()))?;

        let place = mail_draft::place(app, &target.account).map_err(before)?;
        let connector = place.connector().map_err(before)?;
        let cards = hyperme_core::approval::OpenCards::default();
        let (caller, pull) =
            mail_draft::mail_caller(app, &place, &target.account, &cards, false).map_err(before)?;
        let tool = pull.body_tool.clone().unwrap_or_default();
        if let Err(refusal) = draft::checks(connector, &place.entry, &tool) {
            return Err(before(refusal.words(label_of(&target.account))));
        }
        let (cached, fallback, today) = mail_draft::cached(app, target);
        let go_on = || mail_draft::may_draft_now(app, &target.account);
        let caller = WhileAllowed::new(&caller, &go_on);
        let read = hyperme_core::approval::within(
            mail_draft::DEADLINE,
            &cards,
            draft::read_for_reply(&caller, pull, &target.thread, &fallback, &cached),
        )
        .await
        .ok_or_else(|| before("The mail was not read in time".to_owned()))?
        .map_err(|error| before(error.words(label_of(&target.account))))?;
        Ok((policy, schema, place.entry.connector.clone(), read, today))
    };
    let ((program, version), (policy, schema, connector, read, today)) =
        as_checked(&record, &account, given, project, told, gather).await?;
    let words = target.chat.as_ref().map(|chat| chat.words.as_str());
    let input = deep::parts(&read, words, today);
    let spec = RunSpec {
        program,
        version,
        mcp_config: project
            .mcp_config
            .iter()
            .map(|path| whole(path, &account.home))
            .collect(),
        account,
        model: project.model.clone(),
        max_usd: project.budget_usd,
        max_turns: project.max_turns,
        keep_thread: project.keep_thread,
        schema,
        input,
        policy,
    };
    Ok((spec, connector, read))
}

/// What the running card shows, and what draws it again.
type Drawn<'a> = (&'a Mutex<Watch>, &'a (dyn Fn() + Sync));

/// The run itself, once the one before is gone.
async fn drive(
    spec: RunSpec,
    limit: Duration,
    project: &DeepProject,
    record: &Path,
    (watch, draw): Drawn<'_>,
    say: mpsc::WeakSender<Say>,
    heard: &mut mpsc::Receiver<Say>,
) -> Result<deep::DeepReply, Not> {
    let claude = Claude::new(spec).map_err(|error| Not::Before(error.to_string()))?;
    let _one = tokio::select! {
        biased;
        _ = heard.recv() => return Err(Not::Stopped),
        one = ONE_RUN.lock() => one,
    };
    if ENDING.load(Ordering::SeqCst) {
        return Err(Not::Stopped);
    }
    let mut last = None;
    let mut tell = |action: Action| match action {
        Action::Step(step) => {
            locked(watch).step(&step);
            draw();
        }
        // No card asks the user yet (slice 7): every ask is refused.
        Action::Show(ask) => {
            locked(watch).asked(&ask.what);
            draw();
            if let Some(say) = say.upgrade() {
                let _ = say.try_send(Say::Answer {
                    id: ask.id,
                    reply: Reply::Refuse,
                });
            }
        }
        Action::Stopped => last = Some(Err(Not::Stopped)),
        Action::Done(result) => {
            last = Some(
                deep::reply(&result.0)
                    .ok_or_else(|| Not::View(Box::new(failure_view(Failure::NoResult, project)))),
            );
        }
        Action::Failed(failure) => {
            tracing::warn!("deep draft: {failure:?}");
            last = Some(Err(Not::View(Box::new(failure_view(failure, project)))));
        }
        Action::Write(_) | Action::Kill | Action::Close | Action::Hide => {}
    };
    let started = agent::drive(claude, limit, record, heard, &mut tell).await;
    if let Err(error) = started {
        let (kind, words) = not_started(&error);
        tracing::warn!("deep draft: not started, {kind}");
        return Err(Not::Before(words.to_owned()));
    }
    last.unwrap_or(Err(Not::Stopped))
}

/// Why the run did not start: for the log, and for the card.
fn not_started(why: &NotStarted) -> (&'static str, &'static str) {
    match why {
        NotStarted::Unguarded => (
            "unguarded",
            "HyperMe can't guard this run. Nothing was sent to it.",
        ),
        NotStarted::NotLetGo(_) => ("not let go", NOT_LET_GO),
        NotStarted::Program(_) => (
            "program",
            "Claude Code did not start. Nothing was sent to it.",
        ),
        NotStarted::Record(_) => (
            "record",
            "HyperMe could not write down the run. Nothing was sent to it.",
        ),
    }
}

/// The running card, drawn again at each step and each second while the run lives.
struct Running {
    app: AppHandle,
    id: u64,
    started: Instant,
    watch: Arc<Mutex<Watch>>,
    ticks: tauri::async_runtime::JoinHandle<()>,
}

impl Running {
    fn start(app: &AppHandle, id: u64, project: &str, say: mpsc::Sender<Say>) -> Running {
        let watch = Watch::new(project);
        let started = Instant::now();
        // Shown first: kept without it when the user closed the card at once.
        runtime::deep_run_begins(app, id, say, watch.view(Duration::ZERO));
        let watch = Arc::new(Mutex::new(watch));
        let ticks = {
            let (app, watch) = (app.clone(), Arc::clone(&watch));
            tauri::async_runtime::spawn(async move {
                loop {
                    tokio::time::sleep(Duration::from_secs(1)).await;
                    let view = locked(&watch).view(started.elapsed());
                    runtime::deep_run_moved(&app, id, view);
                }
            })
        };
        Running {
            app: app.clone(),
            id,
            started,
            watch,
            ticks,
        }
    }

    fn draw(&self) {
        let view = locked(&self.watch).view(self.started.elapsed());
        runtime::deep_run_moved(&self.app, self.id, view);
    }

    fn end(self) -> Watch {
        self.ticks.abort();
        std::mem::take(&mut *locked(&self.watch))
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.ticks.abort();
    }
}

fn locked(watch: &Mutex<Watch>) -> std::sync::MutexGuard<'_, Watch> {
    watch.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
pub mod tests;
