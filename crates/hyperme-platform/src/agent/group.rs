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
    /// The rest of the group when the run was asked to end, each with its start: one of them may
    /// outlive the leader, and while it does no other group gets this number.
    others: Vec<(libc::pid_t, u64)>,
}

impl Leftover {
    /// The leader of `group` as the system knows it now. None when it is gone.
    pub(super) fn of(group: libc::pid_t) -> Option<Leftover> {
        let (_, started) = place(group)?;
        Some(Leftover {
            group,
            started,
            others: Vec::new(),
        })
    }

    /// The same, with who is in the group now.
    pub(super) fn with_others(&self) -> Leftover {
        let others = members(self.group).into_iter();
        let others = others.filter(|pid| *pid != self.group).filter_map(|pid| {
            let (group, started) = place(pid)?;
            (group == self.group).then_some((pid, started))
        });
        Leftover {
            others: others.collect(),
            ..self.clone()
        }
    }

    /// Whether one of its processes still lives in it, so the group is the one written down.
    fn lives(&self) -> bool {
        let leader = place(self.group).is_some_and(|(_, started)| started == self.started);
        let still =
            |&(pid, started): &(libc::pid_t, u64)| place(pid) == Some((self.group, started));
        leader || self.others.iter().any(still)
    }

    pub(super) fn write(&self, file: &Path) -> io::Result<()> {
        let line = json!({
            "group": self.group,
            "started": self.started,
            "others": self.others,
        });
        write_atomically(file, &line.to_string())
    }

    fn read(file: &Path) -> Option<Leftover> {
        let line: Value = serde_json::from_slice(&std::fs::read(file).ok()?).ok()?;
        Some(Leftover {
            group: line["group"].as_i64()?.try_into().ok()?,
            started: line["started"].as_u64()?,
            others: serde_json::from_value(line["others"].clone()).unwrap_or_default(),
        })
    }
}

/// At launch: ends the run a crash left behind, if a process of it is still the one that was
/// written down, and removes the note. Whether there was one to end.
pub fn end_leftover(file: &Path) -> bool {
    let found = Leftover::read(file)
        .filter(|run| run.group > 1 && run.lives())
        .map(|run| run.group);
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

/// Who is in a group. Not all of a very large one.
#[cfg(target_os = "macos")]
#[allow(unsafe_code)]
fn members(group: libc::pid_t) -> Vec<libc::pid_t> {
    /// `PROC_PGRP_ONLY` of `sys/proc_info.h`.
    const BY_GROUP: u32 = 2;
    let mut pids: Vec<libc::pid_t> = vec![0; 1024];
    let size = size_of_val(pids.as_slice()) as libc::c_int;
    let of = group.unsigned_abs();
    // SAFETY: the list is as long as the size given with it.
    let read = unsafe { libc::proc_listpids(BY_GROUP, of, pids.as_mut_ptr().cast(), size) };
    let found = usize::try_from(read).unwrap_or(0) / size_of::<libc::pid_t>();
    pids.truncate(found);
    pids.retain(|pid| *pid > 0);
    pids
}

#[cfg(not(target_os = "macos"))]
fn members(group: libc::pid_t) -> Vec<libc::pid_t> {
    let entries = std::fs::read_dir("/proc").into_iter().flatten().flatten();
    entries
        .filter_map(|entry| entry.file_name().to_str()?.parse().ok())
        .filter(|&pid| place(pid).is_some_and(|(of, _)| of == group))
        .collect()
}

/// The group a process is in and when it started, in the system's own unit.
#[cfg(target_os = "macos")]
fn place(pid: libc::pid_t) -> Option<(libc::pid_t, u64)> {
    let info = info(pid)?;
    let group = libc::pid_t::try_from(info.pbi_pgid).ok()?;
    Some((
        group,
        info.pbi_start_tvsec * 1_000_000 + info.pbi_start_tvusec,
    ))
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
fn place(pid: libc::pid_t) -> Option<(libc::pid_t, u64)> {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    // The name, in brackets, may hold spaces; the group is the 3rd field after it, and the start
    // time the 20th.
    let mut fields = stat.rsplit_once(") ")?.1.split(' ').skip(2);
    let group = fields.next()?.parse().ok()?;
    Some((group, fields.nth(16)?.parse().ok()?))
}
