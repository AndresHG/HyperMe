//! Timestamped marks for `scripts/measure-pill.sh`: the time from a hotkey press to the pill's
//! first frame. Written only when `HYPERME_PERF_LOG` names a file, one `<mark>\t<ns>` line per
//! mark. The clock is `CLOCK_UPTIME_RAW` (nanoseconds since boot, paused during sleep), the
//! clock `scripts/press-hotkey.swift` stamps its presses with, so the two files subtract.
//! Numbers and state names only.

use std::fs::OpenOptions;
use std::io::Write;
use std::path::PathBuf;
use std::sync::OnceLock;

/// `CLOCK_UPTIME_RAW` in `<time.h>`.
const CLOCK_UPTIME_RAW: u32 = 8;

// The one foreign function here; see `uptime_ns`.
#[allow(unsafe_code)]
unsafe extern "C" {
    fn clock_gettime_nsec_np(clock_id: u32) -> u64;
}

/// Nanoseconds since boot on the clock the measuring scripts use.
pub fn uptime_ns() -> u64 {
    // SAFETY: clock_gettime_nsec_np takes a clock id by value and returns a plain integer; it
    // reads no memory of ours (macOS 10.12 and later).
    #[allow(unsafe_code)]
    unsafe {
        clock_gettime_nsec_np(CLOCK_UPTIME_RAW)
    }
}

/// Appends `mark` with the current time to `path`.
pub fn append(path: &std::path::Path, mark: &str) -> std::io::Result<()> {
    append_at(path, mark, uptime_ns())
}

/// Appends `mark` with time `ns` (on `uptime_ns`'s clock) to `path`.
pub fn append_at(path: &std::path::Path, mark: &str, ns: u64) -> std::io::Result<()> {
    let line = format!("{mark}\t{ns}\n");
    OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)?
        .write_all(line.as_bytes())
}

fn log_path() -> Option<&'static PathBuf> {
    static PATH: OnceLock<Option<PathBuf>> = OnceLock::new();
    PATH.get_or_init(|| std::env::var_os("HYPERME_PERF_LOG").map(PathBuf::from))
        .as_ref()
}

/// Appends `mark` to the file named by `HYPERME_PERF_LOG`, if it is set; otherwise nothing.
pub fn mark(mark: &str) {
    if let Some(path) = log_path() {
        let _ = append(path, mark);
    }
}

/// As `mark`, with a time taken earlier (`uptime_ns`), for a moment that could not write the
/// file itself: the audio callback never does file work.
pub fn mark_at(mark: &str, ns: u64) {
    if let Some(path) = log_path() {
        let _ = append_at(path, mark, ns);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Marks are lines of a name and a time that only goes forward.
    #[test]
    fn marks_append_increasing_times() {
        let path = std::env::temp_dir().join(format!("hyperme-marks-{}", std::process::id()));
        let _ = std::fs::remove_file(&path);
        append(&path, "drawn recording").unwrap();
        append(&path, "drawn recording").unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        let times: Vec<u64> = text
            .lines()
            .map(|l| {
                let (name, ns) = l.split_once('\t').unwrap();
                assert_eq!(name, "drawn recording");
                ns.parse().unwrap()
            })
            .collect();
        assert_eq!(times.len(), 2);
        assert!(times[0] > 0 && times[1] >= times[0]);
    }
}
