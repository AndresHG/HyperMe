//! Starts a deep run's agent, drives it and ends it (spec 507, R-10, R-11, R-20, R-35, R-36,
//! R-43). What it says and what it may do are decided in `hyperme_core::deep`; here are the
//! process, its group, its pipes and the disk.

use std::collections::VecDeque;
use std::io;
use std::path::{Component, Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use hyperme_core::deep::asks::Reply;
use hyperme_core::deep::run::{
    Action, AgentAdapter, Command, Failure, Run, State, install_folders,
};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, ChildStdout};
use tokio::sync::mpsc;
use tokio::time::Instant;

use crate::power::KeepAwake;

pub mod checked;
mod group;
#[cfg(target_os = "macos")]
mod let_go;
#[cfg(target_os = "macos")]
mod mark;

pub use group::{Leftover, end_leftover};
#[cfg(target_os = "macos")]
pub use mark::macos_will_ask;

/// Between asking a run's processes to end and ending them (R-20).
const GRACE: Duration = Duration::from_secs(2);

/// How long the last lines of an agent that ended may take to arrive.
const LAST_LINES: Duration = Duration::from_millis(500);

/// A longer line is one HyperMe does not read.
const LINE_LIMIT: u64 = 32 << 20;

/// The most of an answer to a short question that is kept.
const ANSWER_LIMIT: usize = 64 << 10;

/// HyperMe is ending.
static ENDING: AtomicBool = AtomicBool::new(false);

/// No program runs any more from here on. One that is being started either has its note by now, for
/// [`end_leftover`], or ends without having run.
pub fn no_more_starts() {
    ENDING.store(true, Ordering::SeqCst);
}

/// What the user does while a run lives.
#[derive(Debug)]
pub enum Say {
    Answer { id: String, reply: Reply },
    Stop,
}

/// Why a run never started. Nothing of the task was given.
#[derive(Debug)]
pub enum NotStarted {
    /// The adapter cannot promise what the policy needs.
    Unguarded,
    /// macOS did not let go of it, so it would have had HyperMe's own permissions (R-72).
    NotLetGo(io::Error),
    Program(io::Error),
    /// Its process could not be written down for the next launch (R-43), so it was ended.
    Record(io::Error),
    /// HyperMe is ending ([`no_more_starts`]).
    Ending,
}

/// One run, from its start until its last process is gone. `tell` hears what the screen shows;
/// the last thing it hears is how the run ended. A dropped `say` stops the run, and so does
/// dropping this future. `record` is where the process is written down while it lives.
pub async fn drive<A>(
    agent: A,
    limit: Duration,
    record: &Path,
    say: &mut mpsc::Receiver<Say>,
    tell: &mut (dyn FnMut(Action) + Send),
) -> Result<(), NotStarted>
where
    A: AgentAdapter + Send + 'static,
{
    let (run, command, first) = Run::start(agent, limit).map_err(|_| NotStarted::Unguarded)?;
    let _awake = KeepAwake::hold("HyperMe deep task");
    let mut process = Process::begin(&command, record).await?;
    for line in first {
        process.write(line);
    }
    let last = follow(run, limit, &command, &mut process, say, tell).await;
    if last == State::Done {
        process.finish().await;
    }
    process.end().await;
    // Kept if it cannot be removed: the next launch finds the process gone.
    let _ = std::fs::remove_file(record);
    Ok(())
}

/// What a program says when it is asked one thing about itself, such as its version: its lines,
/// until it ends or `limit` has passed. It starts as a run's does, and `record` is as a run's:
/// never the file of one that lives, whose note would be lost.
pub async fn ask(
    command: &Command,
    limit: Duration,
    record: &Path,
) -> Result<Vec<String>, NotStarted> {
    let mut process = Process::begin(command, record).await?;
    process.input = None;
    let until = Instant::now() + limit;
    let (mut said, mut left) = (Vec::new(), ANSWER_LIMIT);
    while let Ok(Some(line)) = tokio::time::timeout_at(until, process.lines.recv()).await {
        left = left.saturating_sub(line.len() + 1);
        if left == 0 {
            break;
        }
        said.push(line);
    }
    process.end().await;
    let _ = std::fs::remove_file(record);
    Ok(said)
}

/// The run until it is over.
async fn follow<A>(
    mut run: Run<A>,
    limit: Duration,
    command: &Command,
    process: &mut Process,
    say: &mut mpsc::Receiver<Say>,
    tell: &mut (dyn FnMut(Action) + Send),
) -> State
where
    A: AgentAdapter + Send + 'static,
{
    let started = Instant::now();
    // The run's own hard limit (R-30), for when it is away deciding a call.
    let hard = started + limit * 2;
    let home = PathBuf::from(command.env.get("HOME").cloned().unwrap_or_default());
    let mut waiting: VecDeque<(String, Reply)> = VecDeque::new();
    let mut gone: Option<Instant> = None;
    loop {
        let tick = run.next_tick().map(|at| started + at);
        let actions = if let Some((id, reply)) = waiting.pop_front() {
            run.answer(started.elapsed(), &id, &reply)
        } else {
            tokio::select! {
                // What the agent said is read before its time is up (R-69), and the user goes first.
                biased;
                said = say.recv() => match said {
                    Some(Say::Answer { id, reply }) => run.answer(started.elapsed(), &id, &reply),
                    Some(Say::Stop) | None => run.stop(),
                },
                line = process.lines.recv() => match line {
                    Some(line) => 'heard: {
                        // It may compare long texts and look at the disk: Esc is still heard.
                        let (folder, home) = (command.folder.clone(), home.clone());
                        let now = started.elapsed();
                        let mut work = tokio::task::spawn_blocking(move || {
                            let actions = run.on_line(now, &line, &|path| {
                                real_place(path, &folder, &home)
                            });
                            (run, actions)
                        });
                        let mut stopped: Option<Instant> = None;
                        let done = loop {
                            tokio::select! {
                                done = &mut work => break done.ok(),
                                said = say.recv(), if stopped.is_none() => match said {
                                    Some(Say::Answer { id, reply }) => waiting.push_back((id, reply)),
                                    Some(Say::Stop) | None => {
                                        process.signal(libc::SIGTERM);
                                        stopped = Some(Instant::now() + GRACE);
                                    }
                                },
                                // It may hang, on a disk that is gone for one. It is not waited for.
                                () = sleep_until(stopped.or(Some(hard))) => {
                                    process.signal(libc::SIGKILL);
                                    break None;
                                }
                            }
                        };
                        // Esc ends it as stopped, also when the call was the result.
                        let (state, action) = match (stopped, done) {
                            (None, Some((back, actions))) => {
                                run = back;
                                break 'heard actions;
                            }
                            (Some(_), _) => (State::Stopped, Action::Stopped),
                            (None, None) if Instant::now() >= hard => {
                                (State::Failed, Action::Failed(Failure::Time))
                            }
                            (None, None) => (State::Failed, Action::Failed(Failure::Agent)),
                        };
                        tell(Action::Hide);
                        tell(action);
                        return state;
                    }
                    None => run.exited(),
                },
                _ = process.child.wait(), if gone.is_none() => {
                    gone = Some(Instant::now() + LAST_LINES);
                    continue;
                }
                () = sleep_until(gone), if gone.is_some() => run.exited(),
                () = sleep_until(tick) => run.tick(started.elapsed()),
            }
        };
        for action in actions {
            match action {
                Action::Write(line) => process.write(line.0),
                // Both follow from how the run ended, below.
                Action::Kill | Action::Close => {}
                action => tell(action),
            }
        }
        let state = run.state();
        if over(state) {
            return state;
        }
    }
}

fn over(state: State) -> bool {
    matches!(state, State::Done | State::Stopped | State::Failed)
}

async fn sleep_until(at: Option<Instant>) {
    match at {
        Some(at) => tokio::time::sleep_until(at).await,
        None => std::future::pending().await,
    }
}

#[cfg(target_os = "macos")]
use let_go::System;

/// Elsewhere a program has no permissions of HyperMe's to use.
#[cfg(not(target_os = "macos"))]
struct System;

#[cfg(not(target_os = "macos"))]
impl System {
    fn find() -> io::Result<System> {
        Ok(System)
    }

    fn let_go(&self, _: &Command, _: &mut tokio::process::Command) -> Result<(), NotStarted> {
        Ok(())
    }

    async fn check(&self, _: libc::pid_t) -> io::Result<()> {
        Ok(())
    }
}

/// The agent and everything it started, in a process group of its own (R-35). Dropping it ends
/// them all.
struct Process {
    child: Child,
    group: libc::pid_t,
    /// Lines to write, in order. None once its input is closed.
    input: Option<mpsc::UnboundedSender<String>>,
    lines: mpsc::Receiver<String>,
    /// Where it is written down, and what is.
    noted: Option<(PathBuf, Leftover)>,
    /// When it was first asked to end.
    asked: Option<Instant>,
    ended: bool,
}

impl Process {
    /// The program, let go, written down and running. Dropped before that, it ends without having
    /// run.
    async fn begin(command: &Command, record: &Path) -> Result<Process, NotStarted> {
        let mut process = Process::start(command).await?;
        process.note(record).await.map_err(NotStarted::Record)?;
        // Read after the note is there, as a quit reads the note after it has said so.
        if ENDING.load(Ordering::SeqCst) {
            drop(process);
            let _ = std::fs::remove_file(record);
            return Err(NotStarted::Ending);
        }
        process.go();
        Ok(process)
    }

    /// The program, let go (R-72). On macOS it is held: nothing of it runs before [`Process::go`].
    async fn start(command: &Command) -> Result<Process, NotStarted> {
        let system = System::find().map_err(NotStarted::NotLetGo)?;
        Process::start_on(system, command).await
    }

    async fn start_on(system: System, command: &Command) -> Result<Process, NotStarted> {
        // Any other is looked for in the project's folder, or along a list of folders.
        if !command.program.is_absolute() {
            let error = io::Error::other("the program is not given by its whole path");
            return Err(NotStarted::Program(error));
        }
        let mut start = tokio::process::Command::new(&command.program);
        start
            .args(&command.args)
            .env_clear()
            .envs(&command.env)
            .current_dir(&command.folder)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .process_group(0);
        system.let_go(command, &mut start)?;
        let process = Process::of(start.spawn().map_err(NotStarted::Program)?)
            .map_err(NotStarted::Program)?;
        // On an error it is dropped, which ends it: it has not run.
        system
            .check(process.group)
            .await
            .map_err(NotStarted::NotLetGo)?;
        Ok(process)
    }

    fn of(mut child: Child) -> io::Result<Process> {
        let group = child
            .id()
            .and_then(|id| libc::pid_t::try_from(id).ok())
            .ok_or_else(|| io::Error::other("the program ended at once"))?;
        let (input, to_write) = mpsc::unbounded_channel();
        let (heard, lines) = mpsc::channel(1);
        if let Some(stdin) = child.stdin.take() {
            tokio::spawn(write_lines(stdin, to_write));
        }
        if let Some(stdout) = child.stdout.take() {
            tokio::spawn(read_lines(stdout, heard));
        }
        // Read so the agent never waits on it, and kept nowhere: it may hold the task's words.
        if let Some(mut stderr) = child.stderr.take() {
            tokio::spawn(async move { tokio::io::copy(&mut stderr, &mut tokio::io::sink()).await });
        }
        Ok(Process {
            child,
            group,
            input: Some(input),
            lines,
            noted: None,
            asked: None,
            ended: false,
        })
    }

    /// Lets a program that is held run.
    fn go(&self) {
        group::signal(self.group, libc::SIGCONT);
    }

    /// Writes it down for the next launch (R-43). One that has ended already needs no note.
    async fn note(&mut self, record: &Path) -> io::Result<()> {
        match Leftover::of(self.group) {
            Some(leader) => {
                leader.write(record)?;
                self.noted = Some((record.to_owned(), leader));
                Ok(())
            }
            // While it ends the system tells nothing of it, a moment before it can be waited for.
            None => match tokio::time::timeout(GRACE, self.child.wait()).await {
                Ok(ended) => ended.map(drop),
                Err(_) => Err(io::Error::other("the system does not know the program")),
            },
        }
    }

    /// Writes down the whole group, once it is about to end: what it started may outlive it, and
    /// HyperMe may be gone by then. The note of the leader stays when this one can't be written.
    fn note_all(&self) {
        if let Some((record, leader)) = &self.noted {
            let _ = leader.with_others().write(record);
        }
    }

    fn write(&self, line: String) {
        // Nobody reads once the agent is gone, which `exited` tells.
        if let Some(input) = &self.input {
            let _ = input.send(line);
        }
    }

    fn signal(&mut self, signal: libc::c_int) {
        if self.asked.is_none() {
            self.note_all();
            self.asked = Some(Instant::now());
        }
        group::signal(self.group, signal);
    }

    /// Closes its input and lets it end by itself.
    async fn finish(&mut self) {
        self.note_all();
        self.input = None;
        let _ = tokio::time::timeout(GRACE, self.child.wait()).await;
    }

    /// Asks the whole group to end, and ends what is left of it [`GRACE`] after it was first asked.
    async fn end(&mut self) {
        self.input = None;
        for signal in [libc::SIGTERM, libc::SIGKILL] {
            self.signal(signal);
            let from = match signal {
                libc::SIGTERM => self.asked,
                _ => None,
            };
            let until = from.unwrap_or_else(Instant::now) + GRACE;
            while Instant::now() < until {
                // The leader stays in its group until it is waited for.
                let _ = self.child.try_wait();
                if !group::lives(self.group) {
                    self.ended = true;
                    return;
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        }
        self.ended = true;
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        if !self.ended {
            self.signal(libc::SIGKILL);
        }
    }
}

async fn write_lines(mut stdin: ChildStdin, mut lines: mpsc::UnboundedReceiver<String>) {
    while let Some(line) = lines.recv().await {
        let line = format!("{line}\n");
        if stdin.write_all(line.as_bytes()).await.is_err() || stdin.flush().await.is_err() {
            return;
        }
    }
}

/// Each line as it comes. One that is too long or not text is passed on empty, which no agent
/// sends and ends the run (R-21a).
async fn read_lines(stdout: ChildStdout, heard: mpsc::Sender<String>) {
    let mut from = BufReader::new(stdout);
    loop {
        let mut line = Vec::new();
        match (&mut from)
            .take(LINE_LIMIT)
            .read_until(b'\n', &mut line)
            .await
        {
            Ok(0) | Err(_) => return,
            Ok(_) => {}
        }
        let whole =
            line.pop_if(|last| *last == b'\n').is_some() || (line.len() as u64) < LINE_LIMIT;
        let text = String::from_utf8(line).ok().filter(|_| whole);
        if heard.send(text.unwrap_or_default()).await.is_err() {
            return;
        }
    }
}

/// The agent's program (R-11): the path the user gave, or the first of the known install folders
/// that has it. Never a shell's `PATH`.
pub fn find_program(name: &str, given: Option<&Path>, home: &Path) -> Option<PathBuf> {
    let there = |path: &PathBuf| path.is_absolute() && path.is_file();
    match given {
        Some(path) => Some(path.to_owned()).filter(there),
        None => install_folders(home)
            .into_iter()
            .map(|folder| folder.join(name))
            .find(there),
    }
}

/// The real place of a path the agent wrote (`hyperme_core::deep::run::Resolve`). A program may
/// take `..` after a link in two ways, along the text or along the disk: when they differ, none.
fn real_place(path: &str, folder: &Path, home: &Path) -> Option<PathBuf> {
    let whole = match path.strip_prefix('~') {
        Some("") => home.to_owned(),
        Some(rest) => home.join(rest.strip_prefix('/')?),
        None => folder.join(path),
    };
    let real = follow_links(&whole)?;
    if !whole.components().any(|part| part == Component::ParentDir) {
        return Some(real);
    }
    let mut as_text = PathBuf::new();
    for part in whole.components() {
        match part {
            Component::ParentDir => {
                as_text.pop();
            }
            part => as_text.push(part),
        }
    }
    (follow_links(&as_text)? == real).then_some(real)
}

/// Follows each link from the root on. From the first part that does not exist, the rest stays
/// as written.
fn follow_links(path: &Path) -> Option<PathBuf> {
    // As the disk spells it: some disks take several names for one file.
    let spelled = |real: &Path| std::fs::canonicalize(real).ok();
    let mut real = PathBuf::new();
    let mut parts = path.components();
    while let Some(part) = parts.next() {
        if part == Component::ParentDir {
            real.pop();
            continue;
        }
        real.push(part);
        match std::fs::symlink_metadata(&real) {
            Ok(found) if found.is_symlink() => real = std::fs::canonicalize(&real).ok()?,
            Ok(_) => {}
            Err(error) => {
                let missing = matches!(
                    error.kind(),
                    io::ErrorKind::NotFound
                        | io::ErrorKind::NotADirectory
                        | io::ErrorKind::InvalidFilename
                );
                if !missing {
                    return None;
                }
                real.pop();
                return Some(spelled(&real)?.join(part).join(parts.as_path()));
            }
        }
    }
    spelled(&real)
}

#[cfg(test)]
mod tests;
