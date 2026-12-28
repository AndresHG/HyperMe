//! A check beside the rest of HyperMe: its folder, its thread and its end (specs/507-check-it, R-20 to
//! R-22a).

use std::io;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::DirBuilderExt;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::Duration;

use hyperme_core::deep::fingerprint;
use hyperme_platform::agent::end_leftover;
use tokio::runtime::Runtime;
use tokio::sync::oneshot;

use crate::contract::{ASKING, Found, Limits, RUNNING, Unfinished, check};

/// How long the end waits for a look at a file that does not come back.
const LOOKS: Duration = Duration::from_secs(1);
/// How long the end of HyperMe waits for the check's.
const LAST: Duration = Duration::from_secs(3);

/// The check's one folder in the user's temporary one. Its name follows from HyperMe's data folder,
/// so a test copy has another and the next launch finds it.
pub fn place(temporary: &Path, data: &Path) -> PathBuf {
    let name = fingerprint(&[data.as_os_str().as_bytes()]);
    temporary.join(format!("hyperme-check-{name:016x}"))
}

/// The one clean-up, for the end of a check, Cancel, the limit, quitting and the next launch: ends
/// the programs that are written down in the folder, waits for them, and removes it.
pub fn clear(place: &Path) -> io::Result<()> {
    let kind = |path: &Path| std::fs::symlink_metadata(path).map(|about| about.file_type());
    match kind(place) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error),
        // Not ours: a link would lead to notes and files of somebody else's.
        Ok(kind) if !kind.is_dir() => return std::fs::remove_file(place),
        Ok(_) => {}
    }
    for note in [ASKING, RUNNING].map(|note| place.join(note)) {
        // Anything but a file is no note, and a pipe would never be read to its end.
        if kind(&note).is_ok_and(|kind| kind.is_file()) {
            end_leftover(&note);
        }
    }
    match std::fs::remove_dir_all(place) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// The folder while a check runs.
struct Folder<'a>(&'a Path);

impl Folder<'_> {
    /// An empty one, for this user alone. One that can't be emptied is no place for a check.
    fn make(place: &Path) -> io::Result<Folder<'_>> {
        clear(place)?;
        std::fs::DirBuilder::new().mode(0o700).create(place)?;
        Ok(Folder(place))
    }
}

impl Drop for Folder<'_> {
    fn drop(&mut self) {
        // What is left goes before the next check, or at the next launch.
        let _ = clear(self.0);
    }
}

/// The check's runtime. Dropped by itself it would wait for every look at a file, however long.
struct Engine(Option<Runtime>);

impl Drop for Engine {
    fn drop(&mut self) {
        if let Some(runtime) = self.0.take() {
            runtime.shutdown_timeout(LOOKS);
        }
    }
}

/// A check that runs on a thread of its own, away from dictation's.
#[derive(Debug)]
pub struct Running {
    stop: Option<oneshot::Sender<()>>,
    /// Closes when the thread has nothing left to do.
    over: mpsc::Receiver<()>,
    place: PathBuf,
}

impl Running {
    /// Begins one in `place`. `done` hears how it ended once nothing of it is left: None when it was
    /// cancelled.
    pub fn begin(
        program: PathBuf,
        place: PathBuf,
        limits: Limits,
        done: impl FnOnce(Option<Result<Found, Unfinished>>) + Send + 'static,
    ) -> io::Result<Running> {
        let (stop, stopped) = oneshot::channel();
        let (works, over) = mpsc::channel();
        let its = place.clone();
        let thread = std::thread::Builder::new().name("deep-check".to_owned());
        thread.spawn(move || {
            let _works = works;
            done(heard(|| run(&program, &its, limits, stopped)));
        })?;
        Ok(Running {
            stop: Some(stop),
            over,
            place,
        })
    }

    /// Cancel. `done` still hears it, a moment later.
    pub fn cancel(&mut self) {
        self.stop.take();
    }

    /// Whether its thread, and all that it had, is gone.
    pub fn is_over(&self) -> bool {
        self.over.try_recv() == Err(mpsc::TryRecvError::Disconnected)
    }

    /// The same, and waits until nothing is left: for the end of HyperMe. Not for ever: a thread that
    /// hangs goes with HyperMe, and what it started is ended from here.
    pub fn end(mut self) {
        self.cancel();
        if self.over.recv_timeout(LAST) == Err(mpsc::RecvTimeoutError::Timeout) {
            let _ = clear(&self.place);
        }
    }
}

/// What `check` found. One that broke off is heard too, or the page would wait for it for ever.
fn heard(
    check: impl FnOnce() -> Option<Result<Found, Unfinished>>,
) -> Option<Result<Found, Unfinished>> {
    let broke_off = || Unfinished::Other("the check broke off".to_owned());
    catch_unwind(AssertUnwindSafe(check)).unwrap_or_else(|_| Some(Err(broke_off())))
}

fn run(
    program: &Path,
    place: &Path,
    limits: Limits,
    stopped: oneshot::Receiver<()>,
) -> Option<Result<Found, Unfinished>> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build();
    let (runtime, folder) = match (runtime, Folder::make(place)) {
        (Ok(runtime), Ok(folder)) => (runtime, folder),
        (Err(error), _) | (_, Err(error)) => return Some(Err(error.into())),
    };
    // Dropped before the folder: the servers' tasks go with it, so that a script which joined ends
    // before its folder does.
    let engine = Engine(Some(runtime));
    let runtime = engine.0.as_ref()?;
    runtime.block_on(async {
        tokio::select! {
            // Cancel goes before a result that came in the same moment.
            biased;
            _ = stopped => None,
            found = check(program, folder.0, None, limits) => Some(found),
        }
    })
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::*;

    /// R-20: at a link's place the link goes, and what it leads to is neither read nor removed.
    #[test]
    fn a_link_at_its_place_leads_nowhere() {
        let folder = std::env::temp_dir().join(format!("hyperme-507-{}-link", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(folder.join("theirs")).unwrap();
        std::fs::write(folder.join("theirs").join(RUNNING), "{}").unwrap();
        let place = folder.join("place");
        std::os::unix::fs::symlink(folder.join("theirs"), &place).unwrap();
        clear(&place).unwrap();
        assert!(std::fs::symlink_metadata(&place).is_err());
        assert!(folder.join("theirs").join(RUNNING).exists());
        std::fs::remove_dir_all(folder).unwrap();
    }

    /// AC-6, AC-21: a look at a file that hangs holds up neither the limit nor the end.
    #[test]
    fn a_look_that_hangs_is_not_waited_for() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        let engine = Engine(Some(runtime));
        let hangs = || std::thread::sleep(Duration::from_secs(20));
        engine.0.as_ref().unwrap().spawn_blocking(hangs);
        let began = Instant::now();
        drop(engine);
        assert!(began.elapsed() < Duration::from_secs(10));
    }

    /// R-20: a check that breaks off is heard.
    #[test]
    fn one_that_breaks_off_is_heard() {
        let found = heard(|| panic!("an invented fault"));
        assert!(matches!(found, Some(Err(Unfinished::Other(_)))));
    }
}
