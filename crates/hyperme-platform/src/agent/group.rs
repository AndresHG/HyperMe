//! The process group of a run, and the note of it that outlives a crash (R-43).

use std::io;
use std::path::Path;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::GRACE;
use crate::whole_file::write_atomically;

/// Sends a signal to every process of a group. One that is gone is no error.
#[allow(unsafe_code)]
pub(super) fn signal(group: libc::pid_t, signal: libc::c_int) {
    // 0 and 1 mean other groups: HyperMe's own, and every process there is.
    if group > 1 {
        // SAFETY: takes two numbers and touches no memory of ours.
        unsafe { libc::killpg(group, signal) };
    }
}

/// Whether a process of the group is left.
#[allow(unsafe_code)]
pub(super) fn lives(group: libc::pid_t) -> bool {
    // SAFETY: as above; signal 0 only asks.
    let answer = unsafe { libc::killpg(group, 0) };
    answer == 0 || io::Error::last_os_error().raw_os_error() != Some(libc::ESRCH)
}

/// The process that leads a run's group. Its start time tells it from a later process that got
/// the same number; its program does not, since one may start another in its own place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Leftover {
    group: libc::pid_t,
    started: u64,
}

impl Leftover {
    /// The leader of `group` as the system knows it now. None when it is gone.
    pub(super) fn of(group: libc::pid_t) -> Option<Leftover> {
        let started = started(group)?;
        Some(Leftover { group, started })
    }

    pub(super) fn write(&self, file: &Path) -> io::Result<()> {
        let line = json!({
            "group": self.group,
            "started": self.started,
        });
        write_atomically(file, &line.to_string())
    }

    fn read(file: &Path) -> Option<Leftover> {
        let line: Value = serde_json::from_slice(&std::fs::read(file).ok()?).ok()?;
        Some(Leftover {
            group: line["group"].as_i64()?.try_into().ok()?,
            started: line["started"].as_u64()?,
        })
    }
}

/// At launch: ends the run a crash left behind, if its leader is still the process that was
/// written down, and removes the note. Whether there was one to end.
pub fn end_leftover(file: &Path) -> bool {
    let found = Leftover::read(file)
        .filter(|leader| Leftover::of(leader.group).as_ref() == Some(leader))
        .map(|leader| leader.group);
    if let Some(group) = found {
        for sent in [libc::SIGTERM, libc::SIGKILL] {
            signal(group, sent);
            let until = Instant::now() + GRACE;
            while lives(group) && Instant::now() < until {
                std::thread::sleep(Duration::from_millis(20));
            }
            if !lives(group) {
                break;
            }
        }
    }
    let _ = std::fs::remove_file(file);
    found.is_some()
}

/// When a process started, in the system's own unit.
#[cfg(target_os = "macos")]
fn started(pid: libc::pid_t) -> Option<u64> {
    let info = info(pid)?;
    Some(info.pbi_start_tvsec * 1_000_000 + info.pbi_start_tvusec)
}

/// What macOS says of a process.
#[cfg(target_os = "macos")]
#[allow(unsafe_code)]
pub(super) fn info(pid: libc::pid_t) -> Option<libc::proc_bsdinfo> {
    let size = size_of::<libc::proc_bsdinfo>() as libc::c_int;
    // SAFETY: a struct of numbers and byte arrays, for which zeros are a value.
    let mut info: libc::proc_bsdinfo = unsafe { std::mem::zeroed() };
    // SAFETY: the struct is as long as the size given with it.
    let read =
        unsafe { libc::proc_pidinfo(pid, libc::PROC_PIDTBSDINFO, 0, (&raw mut info).cast(), size) };
    (read == size).then_some(info)
}

#[cfg(not(target_os = "macos"))]
fn started(pid: libc::pid_t) -> Option<u64> {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    // The name, in brackets, may hold spaces; the start time is the 20th field after it.
    stat.rsplit_once(") ")?.1.split(' ').nth(19)?.parse().ok()
}
