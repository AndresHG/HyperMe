//! The check as the app runs it: its proof, its limits and its end (specs/507-check-it).
#![cfg(unix)]

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant, SystemTime};

use hyperme_standin::contract::{Found, Limits, Unfinished};
use hyperme_standin::running::{Running, clear, place};

const FAKE: &str = env!("CARGO_BIN_EXE_fake_agent");

type Ended = Option<Result<Found, Unfinished>>;

/// A folder with a program in it, and the check's own place beside it.
struct Here {
    folder: PathBuf,
}

impl Here {
    fn new(name: &str) -> Here {
        let folder = format!("hyperme-507-{}-{name}", std::process::id());
        let folder = std::env::temp_dir().join(folder);
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir(&folder).unwrap();
        std::fs::copy(FAKE, folder.join("claude")).unwrap();
        std::fs::write(folder.join("fault"), "").unwrap();
        Here { folder }
    }

    /// The same with a script for a program.
    fn script(name: &str, text: &str) -> Here {
        let here = Here::new(name);
        std::fs::write(here.program(), text).unwrap();
        let all = std::fs::Permissions::from_mode(0o755);
        std::fs::set_permissions(here.program(), all).unwrap();
        here
    }

    fn program(&self) -> PathBuf {
        self.folder.join("claude")
    }

    /// Right in the temporary folder, as the app's is: a socket's path can't be much longer.
    fn place(&self) -> PathBuf {
        place(&std::env::temp_dir(), &self.folder)
    }

    fn begin(&self, limits: Limits) -> (Running, Receiver<Ended>) {
        let (send, ended) = channel();
        let done = move |found| send.send(found).unwrap();
        let running = Running::begin(self.program(), self.place(), limits, done);
        (running.unwrap(), ended)
    }

    fn nothing_left(&self) {
        assert!(!self.place().exists(), "its folder is left");
        let (folder, place) = (&self.folder, self.place());
        let ours = [folder, &place].map(|path| path.file_name().unwrap().to_str().unwrap());
        // One whose connection just closed may take a moment to go.
        soon(|| {
            let mut list = std::process::Command::new("/bin/ps");
            let list = list.args(["-axo", "command"]).output().unwrap();
            assert!(list.status.success());
            let list = String::from_utf8_lossy(&list.stdout);
            !ours.iter().any(|name| list.contains(name))
        });
    }
}

impl Drop for Here {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
        let _ = clear(&self.place());
    }
}

fn touch(program: &Path) {
    let file = std::fs::File::open(program).unwrap();
    file.set_modified(SystemTime::now() + Duration::from_secs(5))
        .unwrap();
}

fn soon(what: impl Fn() -> bool) {
    let until = Instant::now() + Duration::from_secs(20);
    while !what() {
        assert!(Instant::now() < until, "it never came");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// AC-8, R-13: a proof counts for the file that passed and no other, also through a link.
#[test]
fn a_proof_is_of_one_file() {
    let here = Here::new("proof");
    let link = here.folder.join("link");
    std::os::unix::fs::symlink(here.program(), &link).unwrap();
    let (running, ended) = here.begin(Limits::default());
    let found = ended.recv().unwrap().unwrap().unwrap();
    running.end();
    here.nothing_left();
    let proof = found.proof.unwrap();
    assert_eq!(proof.version(), "2.1.352");
    assert_eq!(
        proof.program(),
        std::fs::canonicalize(here.program()).unwrap()
    );
    assert!(proof.counts_for(&here.program()) && proof.counts_for(&link));
    std::fs::remove_file(&link).unwrap();
    std::fs::copy(FAKE, &link).unwrap();
    assert!(!proof.counts_for(&link), "a copy with the same bytes");
    touch(&here.program());
    assert!(!proof.counts_for(&here.program()), "another date");
    std::fs::remove_file(here.program()).unwrap();
    assert!(!proof.counts_for(&here.program()), "gone");
}

/// AC-8: a program that changes during the check does not pass, though every row holds.
#[test]
fn one_that_changes_meanwhile_does_not_pass() {
    let here = Here::new("changes");
    let (_running, ended) = here.begin(Limits::default());
    soon(|| here.place().join("run.json").exists());
    touch(&here.program());
    let found = ended.recv().unwrap().unwrap().unwrap();
    let broken: Vec<_> = found.rows.iter().filter(|row| !row.holds).collect();
    assert!(broken.is_empty(), "{broken:?}");
    assert!(!found.passed());
}

/// AC-13: no answer to the first question ends the check, after one start.
#[test]
fn a_silent_program_is_asked_once() {
    let text = "#!/bin/sh\necho x >> \"$(dirname \"$0\")/starts\"\nexec /bin/sleep 60\n";
    let here = Here::script("silent", text);
    let limits = Limits {
        first: Duration::from_secs(5),
        ..Limits::default()
    };
    let (_running, ended) = here.begin(limits);
    let found = ended.recv().unwrap().unwrap();
    assert_eq!(found.unwrap_err(), Unfinished::Silent);
    let starts = std::fs::read_to_string(here.folder.join("starts")).unwrap();
    assert_eq!(starts.lines().count(), 1);
    here.nothing_left();
}

/// AC-21: the whole check has a limit, and what it started ends with it.
#[test]
fn a_check_that_takes_too_long_ends() {
    let here = Here::new("long");
    let limits = Limits {
        whole: Duration::from_millis(300),
        ..Limits::default()
    };
    let (_running, ended) = here.begin(limits);
    let found = ended.recv().unwrap().unwrap();
    assert_eq!(found.unwrap_err(), Unfinished::TooLong);
    here.nothing_left();
}

/// AC-6: Cancel, and the end of HyperMe, leave no process and no folder.
#[test]
fn cancel_leaves_nothing() {
    let here = Here::new("cancel");
    let (mut running, ended) = here.begin(Limits::default());
    soon(|| here.place().join("run.json").exists());
    running.cancel();
    assert!(ended.recv().unwrap().is_none());
    here.nothing_left();

    let (running, ended) = here.begin(Limits::default());
    soon(|| here.place().join("starts").exists());
    running.end();
    // It waited: HyperMe is gone the moment after.
    assert!(ended.try_recv().unwrap().is_none());
    assert!(!here.place().exists(), "its folder is left");
    here.nothing_left();
}

/// R-20: what an earlier check left is gone before the next one, and each data folder has its own
/// place, which only the user can open.
#[test]
fn an_old_folder_goes_first() {
    let here = Here::new("old");
    std::fs::create_dir(here.place()).unwrap();
    std::fs::write(here.place().join("starts"), "1\tproject\t/\n").unwrap();
    let (mut running, ended) = here.begin(Limits::default());
    soon(|| here.place().join("run.json").exists());
    let mode = std::fs::metadata(here.place())
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o700);
    let starts = std::fs::read_to_string(here.place().join("starts")).unwrap_or_default();
    assert!(!starts.starts_with("1\t"), "{starts}");
    running.cancel();
    assert!(ended.recv().unwrap().is_none());
    assert_ne!(
        here.place(),
        place(&std::env::temp_dir(), Path::new("/another"))
    );
    clear(&here.place()).unwrap();
}

/// AC-17, R-27: between checks there is no thread of the check's, and nothing listens.
#[test]
fn nothing_stays_between_checks() {
    let here = Here::new("idle");
    let (running, ended) = here.begin(Limits::default());
    let socket = here.place().join("s");
    soon(|| std::os::unix::net::UnixStream::connect(&socket).is_ok());
    assert!(ended.recv().unwrap().unwrap().unwrap().passed());
    // Its thread is over, by itself: nobody cancelled it.
    soon(|| running.is_over());
    assert!(std::os::unix::net::UnixStream::connect(&socket).is_err());
    here.nothing_left();
}

/// R-20: a temporary folder too long for the server's socket is HyperMe's trouble, not Claude Code's: the
/// check says that it could not run, and starts no program. The usual one on a Mac leaves room.
#[test]
fn a_folder_too_long_for_a_socket_is_not_the_programs_fault() {
    let text = "#!/bin/sh\necho x >> \"$(dirname \"$0\")/starts\"\n";
    let here = Here::script("path", text);
    let deep = here.folder.join("a".repeat(100));
    std::fs::create_dir(&deep).unwrap();
    let at = place(&deep, &here.folder);
    let (send, ended) = channel();
    let done = move |found| send.send(found).unwrap();
    let _running = Running::begin(here.program(), at.clone(), Limits::default(), done).unwrap();
    let found = ended.recv().unwrap().unwrap();
    assert!(matches!(found, Err(Unfinished::Other(_))), "{found:?}");
    assert!(!here.folder.join("starts").exists() && !at.exists());

    let usual = "/private/var/folders/ab/0123456789abcdefghijklmnopqrst/T";
    let socket = place(Path::new(usual), Path::new("/any")).join("s");
    assert!(socket.as_os_str().len() < 104 - 10, "{}", socket.display());
}

/// AC-6, AC-21: a pipe that a program puts in a file's place does not hold the check up, nor pass it.
#[test]
fn a_pipe_in_a_files_place_holds_nothing_up() {
    let here = Here::new("pipe");
    let (_running, ended) = here.begin(Limits::default());
    soon(|| here.place().join("run.json").exists());
    let settings = here.place().join("home/.claude/settings.json");
    std::fs::remove_file(&settings).unwrap();
    let mut make = std::process::Command::new("mkfifo");
    assert!(make.arg(&settings).status().unwrap().success());
    let found = ended.recv_timeout(Duration::from_secs(60)).unwrap();
    let found = found.unwrap().unwrap();
    let broken: Vec<_> = found.rows.iter().filter(|row| !row.holds).collect();
    assert!(
        broken
            .iter()
            .any(|row| row.name == "the settings are as they were")
    );
    assert!(!found.passed());
    here.nothing_left();
}
