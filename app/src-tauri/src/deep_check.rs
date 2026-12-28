//! What HyperMe knows of the user's Claude Code while it runs (specs/507-check-it, sections 4 and
//! 5): that it passed the check, or why it is not used, and the one check that runs. In memory only,
//! so nothing on disk can stand for a check. A deep task starts with a [`Passed`] from here.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

use hyperme_deep_check::contract::{Found, Limits, Proof, Unfinished};
use hyperme_deep_check::judged::unconfirmed;
use hyperme_deep_check::running::{self, Running};
use hyperme_platform::agent;
use hyperme_platform::agent::checked::Checked;
use tokio::sync::oneshot;

/// The line when macOS does not let go of Claude Code at its start (the trial's R-72).
pub const NOT_LET_GO: &str =
    "Deep tasks can't start safely on this version of macOS, so nothing was started.";

/// The end of what is said of a file that a real task showed to be unfit.
const REFUSED: &str =
    "HyperMe won't use it again until Claude Code is updated or HyperMe is opened again.";

/// HyperMe's own.
pub static KNOWS: Knows = Knows::new();

/// Held from before a run or a check starts until its last process is gone (R-22).
pub type Alone<'a> = tokio::sync::MutexGuard<'a, ()>;

/// A program that passed the check. Outside the tests only the check can make one (R-14).
#[derive(Debug)]
pub enum Passed {
    Proof(Proof),
    #[cfg(test)]
    Invented(Checked),
}

impl Passed {
    /// The file to start, never a link to it (R-13).
    pub fn program(&self) -> &Path {
        match self {
            Passed::Proof(proof) => proof.program(),
            #[cfg(test)]
            Passed::Invented(file) => &file.program,
        }
    }

    pub fn version(&self) -> &str {
        match self {
            Passed::Proof(proof) => proof.version(),
            #[cfg(test)]
            Passed::Invented(file) => &file.version,
        }
    }

    /// Whether `program` is still that file: its path with links resolved, size and date.
    fn counts_for(&self, program: &Path) -> bool {
        match self {
            Passed::Proof(proof) => proof.counts_for(program),
            #[cfg(test)]
            Passed::Invented(file) => {
                Checked::of(program, &file.version).is_ok_and(|now| now == *file)
            }
        }
    }
}

/// Why Claude Code is not used, though it is there (R-4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotUsed {
    /// `why`: the words of each group with a row that does not hold (R-5).
    DidNotPass {
        version: String,
        why: Vec<&'static str>,
    },
    /// In a deep task it did what it never may (R-14a).
    BrokeARule(String),
    /// Twice (R-14a).
    StartedWrong(String),
    NotFinished,
    /// It never answered, and has macOS's download mark (R-17).
    KeptShut,
    NotLetGo,
}

impl NotUsed {
    pub fn lines(&self) -> Vec<String> {
        match self {
            NotUsed::DidNotPass { version, why } => {
                let first =
                    format!("Claude Code {version} did not pass, so deep tasks can't use it.");
                let why = why
                    .iter()
                    .map(|why| format!("HyperMe could not confirm that {why}."));
                let last = "You can try again. If it stays, it needs an update of HyperMe or \
                            Claude Code.";
                std::iter::once(first)
                    .chain(why)
                    .chain([last.to_owned()])
                    .collect()
            }
            NotUsed::BrokeARule(version) => vec![
                format!(
                    "Claude Code {version} did something in a deep task that it must not, and \
                     HyperMe stopped it."
                ),
                REFUSED.to_owned(),
            ],
            NotUsed::StartedWrong(version) => vec![
                format!(
                    "Claude Code {version} started twice in a way HyperMe does not know, and \
                     HyperMe stopped it."
                ),
                REFUSED.to_owned(),
            ],
            NotUsed::NotFinished => {
                vec!["The check did not finish, so it does not count. Try again.".to_owned()]
            }
            NotUsed::KeptShut => vec![
                "macOS did not open Claude Code.".to_owned(),
                "Open Terminal, run claude once, then try again.".to_owned(),
            ],
            NotUsed::NotLetGo => vec![NOT_LET_GO.to_owned()],
        }
    }
}

/// How a check ended.
#[derive(Debug, PartialEq, Eq)]
pub enum Ended {
    Passed,
    Cancelled,
    Not(NotUsed),
}

/// What the page says of a Claude Code that is there (R-4).
#[derive(Debug)]
pub enum State {
    NotChecked,
    Checking,
    Passed(Arc<Passed>),
    Not(NotUsed),
}

pub struct Knows {
    alone: tokio::sync::Mutex<()>,
    known: Mutex<Known>,
    /// Told after each change of what is known, for a page that shows it.
    changed: OnceLock<Box<dyn Fn() + Send + Sync>>,
}

struct Known {
    /// What counts now, if anything does.
    passed: Option<Arc<Passed>>,
    /// What passed last, whether it still counts or not.
    last: Option<Arc<Passed>>,
    /// The file of the last check, and why it is not used if that is how it ended. The words alone:
    /// nothing starts by this.
    tried: Option<(Checked, Option<NotUsed>)>,
    /// Files that a real task showed to be unfit, until HyperMe is opened again (R-14a).
    refused: Vec<(Arc<Passed>, NotUsed)>,
    /// One whose last task started in a way HyperMe does not know.
    wrong: Option<Arc<Passed>>,
    running: Option<Running>,
}

impl Knows {
    pub const fn new() -> Knows {
        Knows {
            alone: tokio::sync::Mutex::const_new(()),
            known: Mutex::new(Known {
                passed: None,
                last: None,
                tried: None,
                refused: Vec::new(),
                wrong: None,
                running: None,
            }),
            changed: OnceLock::new(),
        }
    }

    fn known(&self) -> MutexGuard<'_, Known> {
        self.known.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub async fn alone(&self) -> Alone<'_> {
        self.alone.lock().await
    }

    /// The same, or None at once while a run or a check has it.
    pub fn alone_now(&self) -> Option<Alone<'_>> {
        self.alone.try_lock().ok()
    }

    /// Who hears of each change. The first one stays.
    pub fn on_change(&self, tell: impl Fn() + Send + Sync + 'static) {
        let _ = self.changed.set(Box::new(tell));
    }

    /// Never while [`Known`] is held.
    fn changed(&self) {
        if let Some(tell) = self.changed.get() {
            tell();
        }
    }

    /// That `program` passed the check and is still that file. Never one that is refused: a link may
    /// have led back to it while its check began.
    pub fn passed(&self, program: &Path) -> Option<Arc<Passed>> {
        let passed = self.known().passed.clone()?;
        (passed.counts_for(program) && self.refused(program).is_none()).then_some(passed)
    }

    /// Whether `passed` counts still: no check or task took it away, and its file is as it was.
    pub fn holds(&self, passed: &Arc<Passed>) -> bool {
        let now = self.passed(passed.program());
        now.is_some_and(|now| Arc::ptr_eq(&now, passed))
    }

    /// Why no check can bring `program` back while HyperMe runs.
    pub fn refused(&self, program: &Path) -> Option<NotUsed> {
        // The disk is looked at without the lock, which the end of HyperMe needs.
        let refused = self.known().refused.clone();
        let mut refused = refused.into_iter();
        let (_, why) = refused.find(|(file, _)| file.counts_for(program))?;
        Some(why)
    }

    /// Whether `program` is another file than the one that passed since HyperMe opened.
    pub fn updated(&self, program: &Path) -> bool {
        let last = self.known().last.clone();
        last.is_some_and(|last| !last.counts_for(program))
    }

    pub fn checking(&self) -> bool {
        self.known().running.is_some()
    }

    /// What is known of `program` as it is on disk now. A refusal comes before all else (R-4).
    pub fn state(&self, program: &Path) -> State {
        if let Some(why) = self.refused(program) {
            return State::Not(why);
        }
        if self.checking() {
            return State::Checking;
        }
        if let Some(passed) = self.passed(program) {
            return State::Passed(passed);
        }
        let tried = self.known().tried.clone();
        match tried {
            Some((file, Some(why))) if Checked::of(program, "").is_ok_and(|now| now == file) => {
                State::Not(why)
            }
            _ => State::NotChecked,
        }
    }

    /// Begins the check of `program` in `place`. What counted before does not from here on. The
    /// answer comes once nothing of the check is left; none at all is one that did not finish.
    pub fn check(
        &'static self,
        alone: Alone<'static>,
        program: &Path,
        place: PathBuf,
        limits: Limits,
    ) -> oneshot::Receiver<Ended> {
        let (say, ended) = oneshot::channel();
        if let Some(why) = self.refused(program) {
            let _ = say.send(Ended::Not(why));
            return ended;
        }
        let tried = Checked::of(program, "").ok();
        // Held until the check is written down: its end waits for this.
        let mut known = self.known();
        known.passed = None;
        known.tried = tried.map(|file| (file, None));
        let its = program.to_owned();
        let done = move |found| {
            let ended = self.over(&its, found);
            drop(alone);
            let _ = say.send(ended);
            self.changed();
        };
        match Running::begin(program.to_owned(), place, limits, done) {
            Ok(running) => known.running = Some(running),
            Err(error) => {
                tracing::warn!("deep check: not started, {error}");
                known.not_used(&NotUsed::NotFinished);
            }
        }
        drop(known);
        self.changed();
        ended
    }

    /// Cancel. The check's answer still comes.
    pub fn cancel(&self) {
        if let Some(running) = &mut self.known().running {
            running.cancel();
        }
    }

    /// At the end of HyperMe: ends the check that runs, and waits for it.
    pub fn end(&self) {
        // Not in the condition: the check's end needs the lock.
        let running = self.known().running.take();
        if let Some(running) = running {
            running.end();
        }
    }

    fn over(&self, program: &Path, found: Option<Result<Found, Unfinished>>) -> Ended {
        let kept_shut = matches!(found, Some(Err(Unfinished::Silent)))
            && agent::macos_will_ask(program).unwrap_or(false);
        let mut known = self.known();
        known.running = None;
        let not = match found {
            None => return Ended::Cancelled,
            Some(Ok(Found {
                proof: Some(proof), ..
            })) => {
                tracing::info!("deep check: passed");
                let passed = Arc::new(Passed::Proof(proof));
                known.last = Some(Arc::clone(&passed));
                known.passed = Some(passed);
                return Ended::Passed;
            }
            Some(Ok(found)) => {
                let broken = found.rows.iter().filter(|row| !row.holds);
                let broken: Vec<&str> = broken.map(|row| row.name).collect();
                tracing::warn!("deep check: not passed, {broken:?}");
                // One that changed meanwhile has every row and no proof.
                let why = unconfirmed(&found.rows);
                if why.is_empty() {
                    NotUsed::NotFinished
                } else {
                    NotUsed::DidNotPass {
                        version: found.version,
                        why: why.into_iter().map(|group| group.words()).collect(),
                    }
                }
            }
            Some(Err(Unfinished::NotLetGo)) => NotUsed::NotLetGo,
            Some(Err(Unfinished::Silent)) if kept_shut => NotUsed::KeptShut,
            Some(Err(why)) => {
                // The kind alone: the rest may hold words of the program's.
                let kind = match why {
                    Unfinished::Silent => "no answer",
                    Unfinished::TooLong => "too long",
                    Unfinished::NotLetGo | Unfinished::Other(_) => "broke off",
                };
                tracing::warn!("deep check: not finished, {kind}");
                NotUsed::NotFinished
            }
        };
        known.not_used(&not);
        Ended::Not(not)
    }

    /// A deep task ended because the program did what it never may: that file is not used again,
    /// whatever a check says (R-14a). Said while the task's [`Alone`] is held.
    pub fn broke_a_rule(&self, passed: &Arc<Passed>) {
        let why = NotUsed::BrokeARule(passed.version().to_owned());
        self.known().refuse(passed, why);
        self.changed();
    }

    /// A deep task started in a way HyperMe does not know. A new check is made; a second time in a
    /// row that file is refused too (R-14a).
    pub fn started_wrong(&self, passed: &Arc<Passed>) {
        let before = self.known().wrong.take();
        let again = before.is_some_and(|file| file.counts_for(passed.program()));
        let mut known = self.known();
        if again {
            let why = NotUsed::StartedWrong(passed.version().to_owned());
            known.refuse(passed, why);
        } else {
            known.passed = None;
            known.wrong = Some(Arc::clone(passed));
        }
        drop(known);
        self.changed();
    }

    /// A deep task got past its start.
    pub fn started_well(&self) {
        self.known().wrong = None;
    }

    /// `program` passes, with no check.
    #[cfg(test)]
    pub fn invent(&self, program: &Path, version: &str) -> Arc<Passed> {
        let file = Checked::of(program, version).unwrap();
        let passed = Arc::new(Passed::Invented(file));
        let mut known = self.known();
        known.last = Some(Arc::clone(&passed));
        known.passed = Some(Arc::clone(&passed));
        passed
    }
}

impl Known {
    /// How the last check ended, when it did not pass.
    fn not_used(&mut self, why: &NotUsed) {
        if let Some((_, said)) = &mut self.tried {
            *said = Some(why.clone());
        }
    }

    fn refuse(&mut self, passed: &Arc<Passed>, why: NotUsed) {
        self.passed = None;
        self.refused.push((Arc::clone(passed), why));
    }
}

/// The check's one folder. `data` is HyperMe's data folder.
pub fn place(data: &Path) -> PathBuf {
    running::place(&std::env::temp_dir(), data)
}

/// At launch: ends and takes away what a crash left (R-20).
pub fn clear(data: &Path) {
    if let Err(error) = running::clear(&place(data)) {
        tracing::warn!("deep check: its folder stays, {error}");
    }
}

#[cfg(test)]
mod tests;
