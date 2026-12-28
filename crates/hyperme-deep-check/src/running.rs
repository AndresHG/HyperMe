//! A check beside the rest of HyperMe: its folder, its thread and its end (specs/507-check-it, R-20 to
//! R-22a).

use std::io;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::thread::JoinHandle;

use hyperme_core::deep::fingerprint;
use hyperme_platform::agent::end_leftover;
use tokio::sync::oneshot;

use crate::contract::{ASKING, Found, Limits, RUNNING, Unfinished, check};

/// The check's one folder in the user's temporary one. Its name follows from HyperMe's data folder,
/// so a test copy has another and the next launch finds it.
pub fn place(temporary: &Path, data: &Path) -> PathBuf {
    let name = fingerprint(&[data.as_os_str().as_bytes()]);
    temporary.join(format!("hyperme-check-{name:016x}"))
}

/// The one clean-up, for the end of a check, Cancel, the limit, quitting and the next launch: ends
/// the programs that are written down in the folder, waits for them, and removes it.
pub fn clear(place: &Path) -> io::Result<()> {
    for note in [ASKING, RUNNING] {
        end_leftover(&place.join(note));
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

/// A check that runs on a thread of its own, away from dictation's.
#[derive(Debug)]
pub struct Running {
    stop: Option<oneshot::Sender<()>>,
    thread: JoinHandle<()>,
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
        let thread = std::thread::Builder::new().name("deep-check".to_owned());
        let thread = thread.spawn(move || done(run(&program, &place, limits, stopped)))?;
        Ok(Running {
            stop: Some(stop),
            thread,
        })
    }

    /// Cancel. `done` still hears it, a moment later.
    pub fn cancel(&mut self) {
        self.stop.take();
    }

    /// Whether its thread, and all that it had, is gone.
    pub fn is_over(&self) -> bool {
        self.thread.is_finished()
    }

    /// The same, and waits until nothing is left: for the end of HyperMe.
    pub fn end(mut self) {
        self.cancel();
        let _ = self.thread.join();
    }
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
    let ended = runtime.block_on(async {
        tokio::select! {
            // Cancel goes before a result that came in the same moment.
            biased;
            _ = stopped => None,
            found = check(program, folder.0, None, limits) => Some(found),
        }
    });
    // The servers' tasks go with it, so that a script which joined ends before the folder does.
    drop(runtime);
    drop(folder);
    ended
}
