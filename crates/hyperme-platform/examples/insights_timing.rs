//! Spec 235, R-17 (live): how long `insights` takes on your own history, on a copy of it.
//! Numbers only: row counts and milliseconds, never text or app names.
//!
//! ```sh
//! cargo run --release -p hyperme-platform --example insights_timing -- [history folder]
//! ```
//!
//! The default folder is `~/Library/Application Support/HyperMe/history`. Only its index
//! (`history.sqlite3`) is copied, into a fresh temporary folder; the copy is opened, read and
//! deleted. The original is never opened, so the running HyperMe is not disturbed.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use hyperme_core::config::Retention;
use hyperme_platform::history::{ChatSettings, HistorySettings, SqliteHistory};

/// R-17's budget.
const BUDGET_MS: u128 = 20;
const RUNS: usize = 20;

fn main() {
    let from = std::env::args()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
                .join("Library/Application Support/HyperMe/history")
        });
    let index = from.join("history.sqlite3");
    let copy = std::env::temp_dir().join(format!("hyperme-insights-timing-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&copy);
    std::fs::create_dir_all(&copy).expect("a temporary folder");
    if let Err(e) = std::fs::copy(&index, copy.join("history.sqlite3")) {
        eprintln!("{}: {e}", index.display());
        std::process::exit(1);
    }
    // The copy has no audio: nothing may be cleaned up by size or age while it is read.
    let settings = HistorySettings {
        enabled: true,
        retention: Retention::Unlimited,
        size_limit_bytes: u64::MAX,
    };
    let mut store = SqliteHistory::open(
        &copy,
        settings,
        ChatSettings {
            keep: true,
            retention: Retention::Unlimited,
        },
    )
    .expect("the copy opens");
    #[cfg(target_os = "macos")]
    store.set_usage_zone(Box::new(hyperme_platform::presence::MacClock));
    let filled = store.fill_usage().unwrap_or(false);
    let days = store.usage_days().map(|d| d.len()).unwrap_or(0);
    let items = store.items().map(|i| i.len()).unwrap_or(0);

    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64);
    let mut times: Vec<Duration> = (0..RUNS)
        .map(|_| {
            let started = Instant::now();
            store.insights(0, now, (0, 0)).expect("insights");
            started.elapsed()
        })
        .collect();
    times.sort();
    drop(store);
    let _ = std::fs::remove_dir_all(&copy);

    let median = times[RUNS / 2];
    let worst = times[RUNS - 1];
    println!("| Measure | Value |");
    println!("| --- | --- |");
    println!("| Dictations in the history | {items} |");
    println!(
        "| Days of totals | {days}{} |",
        if filled {
            " (counted in from history for this run)"
        } else {
            ""
        }
    );
    println!(
        "| `insights`, median of {RUNS} | {:.2} ms |",
        median.as_secs_f64() * 1000.0
    );
    println!(
        "| `insights`, slowest of {RUNS} | {:.2} ms |",
        worst.as_secs_f64() * 1000.0
    );
    println!(
        "| R-17, under {BUDGET_MS} ms | {} |",
        if worst.as_millis() < BUDGET_MS {
            "met"
        } else {
            "not met"
        }
    );
}
