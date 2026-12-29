//! The run of a deep draft in the app: what is looked up on this Mac, the one run, and its end.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use hyperme_core::config::{Config, DeepProject, deep_folder};
use hyperme_core::deep::asks::{AskRequest, Asked, Reply};
use hyperme_core::deep::claude::{self, Claude, SignIn};
use hyperme_core::deep::policy::RunPolicy;
use hyperme_core::deep::run::{self as deep_run, Account, Action, Failure, RunSpec};
use hyperme_core::deep::servers::Server;
use hyperme_core::mail::deep;
use hyperme_core::mail::draft::{self, ReadForReply, WhileAllowed};
use hyperme_deep_check::contract::Limits;
use hyperme_platform::agent::{self, NotStarted, Say};
use tauri::{AppHandle, Manager};
use tokio::sync::mpsc;

use super::servers::{self, Found, RunFile};
use super::{
    ALREADY_RUNNING, Next, Quick, Ready, SIGN_IN_THERE, Step, Told, Watch, checking_view,
    failure_view, no_reply_view, other_account, start_view, stopped_view,
};
use crate::deep_check::{self, Ended, KNOWS, Knows, NOT_LET_GO, NotUsed, Passed};
use crate::mail_draft::{self, DraftCard, Target, failed_view, label_of};
use crate::pill::CommandView;
use crate::runtime;
use crate::voice_commands::{Said, Step as Command};

/// The processes that live (R-43), the run's and a short question's, in HyperMe's data folder.
const RUNNING: &str = "deep-run.json";
const ASKING: &str = "deep-question.json";

/// How long Claude Code may take over a short question about itself.
const QUESTION_LIMIT: Duration = Duration::from_secs(10);

/// Held while Claude Code is asked a short question: two at once would share one note.
static ONE_QUESTION: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// What Claude Code answered when it was asked who is signed in, and what the start after it said a
/// task uses instead: the next cards say that one from the start. Each start still compares.
static LEARNED: Mutex<Option<(SignIn, SignIn)>> = Mutex::new(None);

/// At launch: ends the run or the check a crash left behind (R-43). None starts until that is done.
pub fn launch(app: &AppHandle) {
    let data = runtime::data_dir(app);
    servers::clear(&data);
    if !data.join(RUNNING).exists()
        && !data.join(ASKING).exists()
        && !deep_check::place(&data).exists()
    {
        return;
    }
    tauri::async_runtime::spawn(async move {
        let _one = (KNOWS.alone().await, ONE_QUESTION.lock().await);
        let ended = tokio::task::spawn_blocking(move || {
            deep_check::clear(&data);
            end_left(&data)
        })
        .await;
        if ended.unwrap_or(false) {
            tracing::warn!("deep task: ended a run that was left behind");
        }
    });
}

/// At the end of HyperMe, which drops nothing: ends the run or the check that lives. Claude Code
/// would go on without its host. `data` is HyperMe's data folder.
pub fn quit(data: &Path) {
    agent::no_more_starts();
    KNOWS.end();
    if end_left(data) {
        tracing::info!("deep task: ended with HyperMe");
    }
    servers::clear(data);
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

/// Deep task on a quick Draft's card, or Retry: the start card, once Claude Code was looked at, and
/// checked first when no check of it counts (R-18 of specs/507-check-it).
/// When the card on the panel was closed meanwhile, or another came, the quick draft comes back
/// instead. Nothing when drafts were turned off meanwhile, or another Draft's card was closed.
pub fn pressed(app: &AppHandle, quick: Quick, mut said: Said) {
    let app = app.clone();
    let seen = runtime::shown_now(&app);
    said.steps.push("Deep task".to_owned());
    let Some(id) = runtime::deep_look_begins(&app, quick, said) else {
        return;
    };
    tauri::async_runtime::spawn(async move {
        let mut looked = look_for(&app).await;
        let mut checked = false;
        if let Ok((_, ready @ Ready::Unchecked { .. }, _)) = &mut looked
            && runtime::card_still_shown(&app, seen)
        {
            let Some(quick) = runtime::deep_run_ends(&app, id) else {
                return;
            };
            checked = true;
            match check_first(&app, id, quick, ready).await {
                None => return,
                Some(Ended::Not(why)) => *ready = Ready::Not(why),
                // It says whether it is still the file that passed.
                Some(Ended::Passed | Ended::Cancelled) => looked = look_for(&app).await,
            }
        }
        let Some((quick, said)) = runtime::deep_run_ends(&app, id) else {
            return;
        };
        // The check's own card gives its place to this one, as a run's does to its result.
        if checked || runtime::card_still_shown(&app, seen) {
            let (step, mut view) = start_card(quick, looked, said);
            view.write = std::num::NonZeroU64::new(id);
            runtime::show_command_card(&app, step, view);
        } else {
            runtime::quick_draft_back(&app, id, quick.back(said));
        }
    });
}

/// Checks Claude Code for the look `id`, with a card that says so and why: how it ended, or None when
/// that card was closed or HyperMe took it away. Whoever did that has `quick`, and the check ends.
async fn check_first(
    app: &AppHandle,
    id: u64,
    quick: (Quick, Said),
    ready: &Ready,
) -> Option<Ended> {
    let found = projects(app).ok().zip(account(app));
    let program = found.and_then(|((given, _), account)| find(&account, given.as_deref()));
    let updated = matches!(ready, Ready::Unchecked { updated: true });
    let asks = program.as_deref().map(agent::macos_will_ask);
    let asks = asks.is_some_and(|asks| asks.unwrap_or(false));
    let (say, mut heard) = mpsc::channel(1);
    runtime::deep_run_begins(app, id, say, checking_view(updated, asks), quick);
    // Gone since the look, which is then made again.
    let Some(program) = program else {
        return Some(Ended::Cancelled);
    };
    let place = deep_check::place(&runtime::data_dir(app));
    checked(&KNOWS, &program, place, &mut heard).await
}

/// The check of `program`, after the run or the check before it. None when `heard` closes first.
async fn checked(
    knows: &'static Knows,
    program: &Path,
    place: PathBuf,
    heard: &mut mpsc::Receiver<Say>,
) -> Option<Ended> {
    let alone = tokio::select! {
        biased;
        _ = heard.recv() => return None,
        alone = knows.alone() => alone,
    };
    // The one before it may have been the page's.
    if knows.passed(program).is_some() {
        return Some(Ended::Passed);
    }
    let mut ended = knows.check(alone, program, place, Limits::default());
    tokio::select! {
        biased;
        _ = heard.recv() => {
            knows.cancel();
            None
        }
        ended = &mut ended => Some(ended.unwrap_or(Ended::Not(NotUsed::NotFinished))),
    }
}

/// Enter on a deep draft's card.
pub async fn main(app: &AppHandle, step: Step, said: Said) -> Option<Next> {
    match step {
        // Retry looks at Claude Code first ([`pressed`]).
        Step::Failed(quick) | Step::Says(quick) => Some(quick.back(said)),
        Step::Start(quick, told) => Some(start(app, quick, *told, said, false).await),
    }
}

/// ⌘K on the start card: the card of the project's servers again, to change the answer (R-67). Esc
/// there changes nothing, and no program starts before an answer.
pub async fn with_servers(app: &AppHandle, step: Step, said: Said) -> Next {
    match step {
        Step::Start(quick, told) => start(app, quick, *told, said, true).await,
        step => step.into_quick().back(said),
    }
}

/// `again`: the servers' card shows though each has its answer.
async fn start(app: &AppHandle, quick: Quick, told: Told, said: Said, again: bool) -> Next {
    let Some(id) = runtime::draft_write_begins(app, &quick.target().account) else {
        return quick.noted(ALREADY_RUNNING).back(said);
    };
    let (step, mut view) = run(app, id, quick, told, said, again).await;
    view.write = std::num::NonZeroU64::new(id);
    (step, view)
}

/// 1 to 4 on the start card: that project is the chosen one (R-4a). Nothing starts.
pub fn pick(step: Step, said: Said, n: u8) -> Next {
    match step {
        Step::Start(quick, mut told) => {
            told.pick(n);
            let view = told.view();
            (deep(Step::Start(quick, told), said), view)
        }
        step => step.into_quick().back(said),
    }
}

fn deep(step: Step, said: Said) -> Command {
    Command::Mail {
        step: mail_draft::Step::Deep(step),
        said: Some(said),
    }
}

/// The projects of the config, at least one, while the switch is on.
fn projects(app: &AppHandle) -> Result<(Option<String>, Vec<DeepProject>), String> {
    let config = runtime::config(app).map_err(|e| e.to_string())?;
    projects_of(&config)
}

fn projects_of(config: &Config) -> Result<(Option<String>, Vec<DeepProject>), String> {
    let projects = config.deep_runs.usable().to_vec();
    if projects.is_empty() {
        return Err("Deep tasks are off, or have no project, in the config".to_owned());
    }
    Ok((config.deep_runs.claude_path.clone(), projects))
}

/// What the start card tells: the projects, Claude Code as it is now, and each project's servers.
type Looked = (Vec<DeepProject>, Ready, Vec<Found>);

async fn look_for(app: &AppHandle) -> Result<Looked, String> {
    let (given, projects) = projects(app)?;
    let ready = match account(app) {
        Some(account) => {
            let data = runtime::data_dir(app);
            look(&KNOWS, &data, &account, given.as_deref()).await.0
        }
        None => Ready::Missing,
    };
    let servers = servers_of(app, &projects, &ready).await;
    Ok((projects, ready, servers))
}

/// Read apart: macOS may ask the user before HyperMe reads a folder such as Documents, and waits.
async fn servers_of(app: &AppHandle, projects: &[DeepProject], ready: &Ready) -> Vec<Found> {
    let (Some(account), Ready::Yes(_)) = (account(app), ready) else {
        return Vec::new();
    };
    let Ok(env) = claude::environment(&account) else {
        return Vec::new();
    };
    let data = runtime::data_dir(app);
    let first = projects.iter().map(|project| &project.folders[0]);
    let folders: Vec<PathBuf> = first.map(|path| whole(path, &account.home)).collect();
    let read = move || {
        let found = |folder: &PathBuf| Found::read(folder, &account.home, &env, &data);
        folders.iter().map(found).collect()
    };
    tokio::task::spawn_blocking(read).await.unwrap_or_default()
}

fn start_card(quick: Quick, looked: Result<Looked, String>, said: Said) -> Next {
    match looked {
        Ok((projects, ready, servers)) => told(quick, projects, 0, &ready, servers, said),
        Err(why) => off(quick, said, &why),
    }
}

fn told(
    quick: Quick,
    projects: Vec<DeepProject>,
    chosen: usize,
    ready: &Ready,
    servers: Vec<Found>,
    said: Said,
) -> Next {
    let shown = as_learned(ready, *locked(&LEARNED));
    let view = start_view(&projects, chosen, &shown);
    match (ready, shown) {
        (&Ready::Yes(asked), Ready::Yes(sign_in)) if view.main.is_some() => {
            let told = Told {
                projects,
                chosen,
                asked,
                sign_in,
                servers,
            };
            let view = told.view();
            (deep(Step::Start(quick, Box::new(told)), said), view)
        }
        // Nothing to start: the card only says why.
        _ => (deep(Step::Says(quick), said), view),
    }
}

/// `ready`, with the account a start is known to use after that answer.
fn as_learned(ready: &Ready, learned: Option<(SignIn, SignIn)>) -> Ready {
    match (ready, learned) {
        (Ready::Yes(asked), Some((answer, uses))) if *asked == answer => Ready::Yes(uses),
        _ => ready.clone(),
    }
}

fn off(quick: Quick, said: Said, why: &str) -> Next {
    let view = failed_view("No draft from the deep task", why, false);
    (deep(Step::Says(quick), said), view)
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

/// The user's Claude Code, if there is one. `given`: the config's path.
fn find(account: &Account, given: Option<&str>) -> Option<PathBuf> {
    let given = given.map(|path| whole(path, &account.home));
    agent::find_program("claude", given.as_deref(), &account.home)
}

/// The same for the page of Settings, which looks while the switch is off too.
pub fn installed(app: &AppHandle, config: &Config) -> Option<PathBuf> {
    find(&account(app)?, config.deep_runs.claude_path.as_deref())
}

/// Claude Code as it is on this Mac now, and what to start when it is the one that passed the
/// check. No other is started, nor asked anything.
async fn look(
    knows: &Knows,
    data: &Path,
    account: &Account,
    given: Option<&str>,
) -> (Ready, Option<Arc<Passed>>) {
    let _one = ONE_QUESTION.lock().await;
    let Some(program) = find(account, given) else {
        return (Ready::Missing, None);
    };
    let Some(passed) = knows.passed(&program) else {
        return (unchecked(knows, &program), None);
    };
    // An answer of nothing when it says none.
    let answer = match claude::question(passed.program(), account, claude::SIGN_IN) {
        Some(question) => agent::ask(&question, QUESTION_LIMIT, &data.join(ASKING)).await,
        None => Ok(Vec::new()),
    };
    if let Err(NotStarted::NotLetGo(_)) = answer {
        tracing::warn!("deep task: not asked, not let go");
        return (Ready::Not(NotUsed::NotLetGo), None);
    }
    let sign_in = claude::sign_in(&answer.unwrap_or_default().join("\n"));
    (Ready::Yes(sign_in), Some(passed))
}

/// Why `program`, which no check counts for, is not started now.
fn unchecked(knows: &Knows, program: &Path) -> Ready {
    match knows.refused(program) {
        Some(why) => Ready::Not(why),
        None if knows.checking() => Ready::Checking,
        None => Ready::Unchecked {
            updated: knows.updated(program),
        },
    }
}

/// Looks again at Enter: the program to start, when all is still as the start card told. It may
/// have been updated since (R-12).
async fn as_told(
    knows: &Knows,
    data: &Path,
    account: &Account,
    given: Option<&str>,
    project: &DeepProject,
    told: &Told,
) -> Result<Arc<Passed>, Not> {
    let (ready, passed) = look(knows, data, account, given).await;
    let same = project == told.project() && ready == Ready::Yes(told.asked);
    passed.filter(|_| same).ok_or(Not::Changed(ready))
}

/// What starts is what passed the check.
fn still(knows: &Knows, passed: &Arc<Passed>) -> Result<(), Not> {
    if knows.holds(passed) {
        Ok(())
    } else {
        Err(Not::Changed(unchecked(knows, passed.program())))
    }
}

/// The program that passed the check, with what `gather` brings: looked at before it, and once more
/// after, since the read of the mail may wait.
async fn as_checked<T>(
    knows: &Knows,
    data: &Path,
    account: &Account,
    given: Option<&str>,
    project: &DeepProject,
    told: &Told,
    gather: impl Future<Output = Result<T, Not>>,
) -> Result<(Arc<Passed>, T), Not> {
    let passed = as_told(knows, data, account, given, project, told).await?;
    let gathered = gather.await?;
    still(knows, &passed)?;
    Ok((passed, gathered))
}

/// Why a run gave no reply.
#[derive(Debug)]
enum Not {
    Stopped,
    /// A card of its own.
    View(Box<CommandView>),
    /// It is no longer as the start card told: that card again.
    Changed(Ready),
    /// Claude Code would have used this account, which is not the one the card told of.
    Pays(SignIn),
    /// In a line, before Claude Code was started.
    Before(String),
}

/// The run `id`, from Enter to the card with its reply. `again`: [`start`].
async fn run(app: &AppHandle, id: u64, quick: Quick, was: Told, said: Said, again: bool) -> Next {
    let (given, projects) = match projects(app) {
        Ok(found) => found,
        Err(why) => return off(quick, said, &why),
    };
    // One that is not there any more, or changed, is not what the card told: it shows again.
    let same = projects.iter().position(|project| project == was.project());
    let chosen = same.unwrap_or(0);
    let project = projects[chosen].clone();
    let target = quick.target().clone();
    let (say, mut heard) = mpsc::channel(32);
    let running = Running::start(app, id, &project.name, say, (quick, said));
    let data = runtime::data_dir(app);
    // Before the mail is read, and for the project the card told of, if it is still the same.
    let allowed = match was.servers().filter(|_| same.is_some()) {
        Some(found) => {
            let ask = |card| runtime::deep_run_asks_servers(app, id, card);
            let allowed = found.settle(&project.name, again, &data, &ask, &mut heard);
            let allowed = allowed.await;
            runtime::deep_run_asked(app, id);
            running.draw();
            allowed.ok_or(Not::Stopped)
        }
        None => Ok(Vec::new()),
    };
    let went = match allowed {
        Ok(allowed) => tokio::select! {
            biased;
            // Nothing is said before the run listens but that it is over.
            _ = heard.recv() => Err(Not::Stopped),
            ready = prepare(app, &target, given.as_deref(), &projects, chosen, &was, &allowed) => ready,
        },
        Err(not) => Err(not),
    };
    let went = match went {
        Ok((spec, passed, servers, connector, read)) => {
            let words = target.chat.as_ref().map(|chat| chat.words.as_str());
            let card = RunCard {
                watch: &running.watch,
                draw: &|| running.draw(),
                asks: &|ask| runtime::deep_run_asks(app, id, &project.name, ask),
                asked: &|| runtime::deep_run_asked(app, id),
                servers,
            };
            let start = Start {
                spec,
                pays: was.sign_in,
                knows: &KNOWS,
                passed,
            };
            drive(start, words, &project, &data, card, &mut heard)
                .await
                .map(|result| (result, connector, read))
        }
        Err(not) => Err(not),
    };
    let watch = running.end();
    let Some((quick, said)) = runtime::deep_run_ends(app, id) else {
        // The quick draft came back, or ended, where it was stopped: this result is not wanted.
        tracing::info!("deep task: stopped");
        return (Command::Notice(None), stopped_view());
    };
    let failed = |quick: Quick, view: CommandView| {
        let why = view.lines.first().map_or("", String::as_str);
        let quick = quick.noted(&format!("{}. {why}", view.title));
        (deep(Step::Failed(quick), said.clone()), view)
    };
    match went {
        Ok((deep::Answer::Reply(reply), connector, read)) => {
            tracing::info!("deep task: a reply");
            let body = reply.body.clone();
            let card = card_of(target, connector, read, reply, watch);
            match mail_draft::rebuilt(app, &card) {
                Ok(view) => {
                    if let Some(chat) = &card.target.chat {
                        let mail = crate::mail_summary::mail_of(&card.target);
                        crate::mail_summary::shown(chat.thread, &mail, &body);
                    }
                    let step = mail_draft::Step::Card(Box::new(card));
                    let said = Some(said);
                    (Command::Mail { step, said }, view)
                }
                Err(why) => off(quick, said, &why),
            }
        }
        Ok((deep::Answer::NoReply(why), _, read)) => {
            tracing::info!("deep task: no reply needed");
            let quick = quick.noted(mail_draft::NO_REPLY_LINE);
            (
                deep(Step::Says(quick), said),
                no_reply_view(&read, &why, watch),
            )
        }
        // HyperMe is ending, or the servers' card was cancelled.
        Err(Not::Stopped) => quick.stopped(said),
        Err(Not::Changed(ready)) => {
            let servers = servers_of(app, &projects, &ready).await;
            told(quick, projects, chosen, &ready, servers, said)
        }
        Err(Not::Pays(SignIn::Unknown)) => {
            let line = other_account(was.sign_in, SignIn::Unknown);
            let view = failed_view("No draft from the deep task", &line, true);
            failed(quick, view)
        }
        Err(Not::Pays(uses)) => {
            // Nobody is not learned: the user signs in, and the answer may stay the same.
            let nobody = uses == SignIn::Nobody;
            *locked(&LEARNED) = (!nobody).then_some((was.asked, uses));
            let ready = Ready::Yes(if nobody { uses } else { was.asked });
            let servers = servers_of(app, &projects, &ready).await;
            let (step, mut view) = told(quick, projects, chosen, &ready, servers, said);
            if nobody {
                view.lines = vec![SIGN_IN_THERE.to_owned()];
            }
            view.lines.insert(0, other_account(was.sign_in, uses));
            (step, view)
        }
        Err(Not::View(view)) => failed(quick, *view),
        Err(Not::Before(why)) => failed(
            quick,
            failed_view("No draft from the deep task", &why, true),
        ),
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
/// the user's yes to the read. `allowed`: the project's servers that this run starts.
async fn prepare(
    app: &AppHandle,
    target: &Target,
    given: Option<&str>,
    projects: &[DeepProject],
    chosen: usize,
    told: &Told,
    allowed: &[Server],
) -> Result<(RunSpec, Arc<Passed>, Option<RunFile>, String, ReadForReply), Not> {
    let project = &projects[chosen];
    let before = Not::Before;
    let account = account(app).ok_or_else(|| before("There is no home folder".to_owned()))?;
    let data = runtime::data_dir(app);
    let (knowledge, _) = crate::remember_card::places(app).map_err(before)?;
    let gather = async {
        let mut folders = Vec::new();
        // Judged as when it was added, by where it leads now (specs/507-check-it, R-8).
        for folder in &project.folders {
            let real = deep_folder(
                &whole(folder, &account.home),
                &account.home,
                &[&data, &knowledge],
            );
            folders.push(real.map_err(|why| before(format!("{folder}: {why}")))?);
        }
        // The user's yes was for the servers of that folder.
        let same = told.servers().is_none_or(|found| found.is_of(&folders[0]));
        if !allowed.is_empty() && !same {
            return Err(before("The project's folder changed. Try again".to_owned()));
        }
        let mcp_config = mcp_config(projects, project, &account.home).map_err(before)?;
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
        let connector = place.entry.connector.clone();
        Ok((policy, mcp_config, schema, connector, read, today))
    };
    let (passed, (policy, mut mcp_config, schema, connector, read, today)) =
        as_checked(&KNOWS, &data, &account, given, project, told, gather).await?;
    let words = target.chat.as_ref().map(|chat| chat.words.as_str());
    let input = deep::parts(&read, words, today);
    let servers = RunFile::new(allowed, &data);
    mcp_config.extend(servers.iter().map(|file| file.path.clone()));
    let in_run = servers.as_ref().map(|file| file.in_run.clone());
    let spec = RunSpec {
        program: passed.program().to_owned(),
        version: passed.version().to_owned(),
        mcp_config,
        project: in_run.unwrap_or_default(),
        account,
        model: project.model.clone(),
        max_usd: project.budget_usd,
        max_turns: project.max_turns,
        keep_thread: project.keep_thread,
        schema,
        input,
        policy,
    };
    Ok((spec, passed, servers, connector, read))
}

/// The files that name the user's own servers, with their links resolved. One in a project's folder,
/// or elsewhere in its repository, is refused: whoever changes the project would choose what starts,
/// with no card (R-61).
fn mcp_config(
    projects: &[DeepProject],
    project: &DeepProject,
    home: &Path,
) -> Result<Vec<PathBuf>, String> {
    if project.mcp_config.is_empty() {
        return Ok(Vec::new());
    }
    let real = |path: &String| std::fs::canonicalize(whole(path, home));
    let real_home = std::fs::canonicalize(home).unwrap_or_else(|_| home.to_owned());
    let mut own = Vec::new();
    for path in projects.iter().flat_map(|project| &project.folders) {
        // One that is not there holds no file.
        let Ok(folder) = real(path) else { continue };
        let folders = servers::projects_own(&folder, &real_home);
        own.extend(folders.map_err(|_| format!("The repository of {path} can't be read"))?);
    }
    let files = project.mcp_config.iter().map(|path| {
        let file = real(path).map_err(|_| format!("{path} is not there"))?;
        if own.iter().any(|folder| servers::within(&file, folder)) {
            return Err(format!(
                "{path} is in a project's folder or repository, so its tool servers would start \
                 without asking you. Take it out of mcp_config"
            ));
        }
        Ok(file)
    });
    files.collect()
}

/// What the running card shows, and what draws it again.
struct RunCard<'a> {
    watch: &'a Mutex<Watch>,
    draw: &'a (dyn Fn() + Sync),
    /// Asks the user: an answer comes back to the run as [`Say::Answer`].
    asks: &'a (dyn Fn(AskRequest) + Sync),
    /// That ask is over: what was asked, and what the user answered, if they did.
    asked: &'a (dyn Fn() -> Option<(Asked, Option<Reply>)> + Sync),
    /// The project's servers, for as long as Claude Code needs their file (R-62).
    servers: Option<RunFile>,
}

/// What starts, and that its program passed the check.
struct Start<'a> {
    spec: RunSpec,
    /// Who pays, as the card told.
    pays: SignIn,
    knows: &'a Knows,
    passed: Arc<Passed>,
}

/// The run itself, once the run or the check before is gone. That the mail needs no reply is an
/// answer (R-44), but not to a user who asked for one in `words` of their own. `data` is HyperMe's
/// data folder.
async fn drive(
    start: Start<'_>,
    words: Option<&str>,
    project: &DeepProject,
    data: &Path,
    card: RunCard<'_>,
    heard: &mut mpsc::Receiver<Say>,
) -> Result<deep::Answer, Not> {
    let Start {
        spec,
        pays,
        knows,
        passed,
    } = start;
    // Whatever the spec says: only what passed is ever started.
    let spec = RunSpec {
        program: passed.program().to_owned(),
        version: passed.version().to_owned(),
        ..spec
    };
    let claude = Claude::new(spec, pays).map_err(|error| Not::Before(error.to_string()))?;
    let other_account = claude.other_account();
    let _one = tokio::select! {
        biased;
        _ = heard.recv() => return Err(Not::Stopped),
        one = knows.alone() => one,
    };
    // The one before may have taken a while to go.
    still(knows, &passed)?;
    let file = card.servers.as_ref().map(RunFile::write).transpose();
    let mut file =
        file.map_err(|_| Not::Before("HyperMe could not write down the tool servers".to_owned()))?;
    let limit = Duration::from_secs(u64::from(project.time_limit_min) * 60);
    let mut last = None;
    let (mut works, mut failed) = (false, None);
    let mut tell = |action: Action| match action {
        Action::Step(step) => {
            // Said before it has the task: a server that did not start.
            works |= !matches!(step, deep_run::Step::NotReady(_));
            locked(card.watch).step(&step);
            (card.draw)();
        }
        Action::Show(ask) => {
            works = true;
            (card.asks)(ask);
        }
        Action::Hide => {
            if let Some((ask, reply)) = (card.asked)() {
                locked(card.watch).asked(&ask, reply.as_ref());
            }
            (card.draw)();
        }
        Action::Ready => drop(file.take()),
        Action::Stopped => last = Some(Err(Not::Stopped)),
        Action::Done(result) => {
            works = true;
            last = Some(
                deep::answer(&result.0, words.is_none())
                    .ok_or_else(|| Not::View(Box::new(failure_view(Failure::NoResult, project)))),
            );
        }
        Action::Failed(failure) => {
            tracing::warn!("deep task: {failure:?}");
            failed = Some(failure);
            last = Some(Err(Not::View(Box::new(failure_view(failure, project)))));
        }
        Action::Write(_) | Action::Kill | Action::Close => {}
    };
    let started = agent::drive(claude, limit, &data.join(RUNNING), heard, &mut tell).await;
    // What a real task shows counts more than the check (specs/507-check-it, R-14a).
    if works {
        knows.started_well();
    }
    match failed {
        Some(Failure::NeverAllowed | Failure::SecretShown) => knows.broke_a_rule(&passed),
        // Another account than the card's is no wrong start.
        Some(Failure::Start { .. }) if other_account.get().is_none() => {
            knows.started_wrong(&passed);
        }
        _ => {}
    }
    if let Err(NotStarted::Ending) = started {
        return Err(Not::Stopped);
    }
    if let Err(error) = started {
        let (kind, words) = not_started(&error);
        tracing::warn!("deep task: not started, {kind}");
        return Err(Not::Before(words.to_owned()));
    }
    if let Some(&uses) = other_account.get() {
        return Err(Not::Pays(uses));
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
        NotStarted::Ending => ("ending", "HyperMe is closing. Nothing was sent to it."),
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
    fn start(
        app: &AppHandle,
        id: u64,
        project: &str,
        say: mpsc::Sender<Say>,
        quick: (Quick, Said),
    ) -> Running {
        let watch = Watch::new(project);
        let started = Instant::now();
        // Shown first: kept without it when the user closed the card at once.
        runtime::deep_run_begins(app, id, say, watch.view(Duration::ZERO), quick);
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

fn locked<T>(what: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    what.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
pub mod tests;
