//! Spec 1291, slice 1a: a clock an end to end test moves, so none waits for real minutes, and a
//! task store that fails; slice 2c, who is at the Mac. Only in a rig build; a release reads `MacClock` (`tasks::AppClock`).

use std::sync::atomic::{AtomicU64, Ordering};

use hyperme_core::meeting::Left;
use hyperme_core::schedule::Zone;
use hyperme_core::scheduler::{Clock, PresenceEvent};
use hyperme_platform::presence::MacClock;
use serde_json::json;
use time::{Duration, UtcDateTime, UtcOffset};

/// Held by each test that moves a clock `runtime::unix_ms` reads: the rig's tests are threads of one
/// process.
#[cfg(test)]
pub(super) static MOVING: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// How far ahead of the Mac's clock [`RigClock`] runs, in milliseconds.
static AHEAD: AtomicU64 = AtomicU64::new(0);

/// How far ahead of the Mac's clock a test has moved the app's.
pub(super) fn ahead() -> std::time::Duration {
    std::time::Duration::from_millis(AHEAD.load(Ordering::SeqCst))
}

/// When the pretend user left the Mac and when they last touched a key ([`input`]).
static HANDS: std::sync::Mutex<Hands> = std::sync::Mutex::new(Hands {
    left: None,
    key: None,
});

#[derive(Clone, Copy)]
struct Hands {
    left: Option<std::time::Instant>,
    key: Option<std::time::Instant>,
}

/// The input an alert reads in a rig build: somebody is there until `nobody`, and again from
/// `pointer` or `key` on.
pub(crate) fn input() -> hyperme_core::alerts::Input {
    let hands = *HANDS.lock().unwrap_or_else(|p| p.into_inner());
    let since = |at: std::time::Instant| at.elapsed();
    // Gone for as long as nobody is there takes, before the alert rises too.
    let gone = |at| hyperme_core::alerts::NOBODY + since(at);
    let any = hands.left.map(gone).unwrap_or_default();
    let key = hands.key.map_or(std::time::Duration::MAX, since);
    hyperme_core::alerts::Input {
        any: any.min(key),
        key,
    }
}

/// What `POST /rig/presence/<word>` does: an event of the presence stream, or a pretend hand.
fn presence(word: &str) -> Option<Result<PresenceEvent, Hands>> {
    let now = Some(std::time::Instant::now());
    Some(match word {
        "asleep" => Ok(PresenceEvent::Asleep),
        "woke" => Ok(PresenceEvent::Woke),
        "locked" => Ok(PresenceEvent::Locked),
        "unlocked" => Ok(PresenceEvent::Unlocked),
        "displays-off" => Ok(PresenceEvent::DisplaysOff),
        "displays-on" => Ok(PresenceEvent::DisplaysOn),
        "nobody" => Err(Hands {
            left: now,
            key: None,
        }),
        "pointer" => Err(Hands {
            left: None,
            key: None,
        }),
        "key" => Err(Hands {
            left: None,
            key: now,
        }),
        _ => return None,
    })
}

/// The furthest a test moves the clock: 31 days.
const MOST: u64 = 31 * 86_400_000;

/// The Mac's clock, moved ahead by `POST /rig/clock/<ms>`: what the scheduler, the planning and
/// the runtime read in a rig build.
#[derive(Debug, Clone, Copy, Default)]
pub struct RigClock;

impl Zone for RigClock {
    fn offset_at(&self, at: UtcDateTime) -> UtcOffset {
        MacClock.offset_at(at)
    }
}

impl Clock for RigClock {
    fn now(&self) -> UtcDateTime {
        MacClock.now() + Duration::milliseconds(AHEAD.load(Ordering::SeqCst) as i64)
    }

    /// As `MacClock`'s: a wait under way does not notice a move, as after a real sleep, and the
    /// scheduler starts it again on `Woke`.
    async fn sleep_until(&self, at: UtcDateTime) {
        let wait = at - self.now();
        if wait.is_positive() {
            tokio::time::sleep(wait.unsigned_abs()).await;
        }
    }
}

/// The furthest back a test puts the last touch of a card: ten minutes.
const LONGEST_UNTOUCHED: u64 = 600;

/// The serial `POST /rig/card-return/keep` read, for the ↵ of `send`.
static KEPT: std::sync::Mutex<Option<u64>> = std::sync::Mutex::new(None);

/// The routes of spec 1291's tests; `None` for any other request.
///
/// - `POST /rig/clock/<ms>`: sets [`RigClock`] that many milliseconds ahead of the Mac's clock (0
///   sets it back), then posts the wake, which reaches the scheduler and Hyper through the one
///   presence stream. 202, `{"clock_ahead": <ms>}`; 400 when `<ms>` is not a whole number up to 31
///   days, 503 before the app listens. It moves the daily tasks and the runtime; everything else
///   (voice commands, mail, Chat, Calendar, the event card, connector settings, the pages) reads the
///   real clock. Move it only forward while a start's tests need its alerts: set back, an alert
///   already shown stays closed, and a job run ahead of time waits for its later hour. `/rig/clock-ahead/` moves only
///   `runtime::unix_ms`, sends nothing, and adds to this one there.
/// - `POST /rig/task-store-fault/<on|off>`: every read and write of the app's task store fails, or
///   works again with what it held. 202, `{"task_store_fails": …}`; 400 for any other state, 503
///   while the app has no store.
/// - `POST /rig/presence/<event>` (slice 2c): `asleep`, `woke`, `locked`, `unlocked`,
///   `displays-off` and `displays-on` go on the presence stream as if macOS had sent them, and the
///   first and `locked` end a meeting that is recorded, as macOS's own do (spec 1293, R-12);
///   `nobody`, `pointer` and `key` are what [`input`] reads: nobody at the Mac, or the first touch
///   of somebody. 202, `{"presence": <event>}`; 400 for any other word, 503 before the stream runs.
/// - `POST /rig/untouched/<s>` (AC-11): the card on screen was last touched that many seconds
///   longer ago. 202, `{"untouched": <s>}`; 400 when it is no whole number up to 600, 503 before
///   the app listens.
/// - `POST /rig/card-return/<keep|send>` (AC-8): `keep` remembers the card on screen, `send` is ↵
///   pressed for that card, as its keys hand it over, whatever is on screen by then. 202,
///   `{"card_return": <word>}`; 400 for any other word, 409 with no card, or none kept, 503
///   before the app listens.
pub(super) fn request(
    line: &str,
    app: Option<&tauri::AppHandle>,
) -> Option<(&'static str, String)> {
    let word = |route: &str| line.strip_prefix(route)?.split(' ').next();
    let bad = |why: &str| ("400 Bad Request", json!({"error": why}).to_string());
    let not_yet = || {
        (
            "503 Service Unavailable",
            json!({"why": "no app yet"}).to_string(),
        )
    };
    if let Some(ms) = word("POST /rig/clock/") {
        let Some(ms) = ms.parse::<u64>().ok().filter(|&ms| ms <= MOST) else {
            return Some(bad(
                "the time ahead is not a whole number of milliseconds up to 31 days",
            ));
        };
        let Some(app) = app else {
            return Some(not_yet());
        };
        AHEAD.store(ms, Ordering::SeqCst);
        return Some(
            match app.run_on_main_thread(hyperme_platform::presence::rig_post_wake) {
                Ok(()) => ("202 Accepted", json!({"clock_ahead": ms}).to_string()),
                Err(_) => not_yet(),
            },
        );
    }
    if let Some(event) = word("POST /rig/presence/") {
        match presence(event) {
            None => return Some(bad("no such presence event")),
            Some(Ok(event)) => {
                let left = match event {
                    PresenceEvent::Asleep => Some(Left::Asleep),
                    PresenceEvent::Locked => Some(Left::Locked),
                    _ => None,
                };
                if !hyperme_platform::presence::rig_event(event) {
                    return Some(not_yet());
                }
                if let (Some(app), Some(left)) = (app, left) {
                    crate::meetings::rig_left(app, left);
                }
            }
            Some(Err(hands)) => *HANDS.lock().unwrap_or_else(|p| p.into_inner()) = hands,
        }
        return Some(("202 Accepted", json!({"presence": event}).to_string()));
    }
    if let Some(by) = word("POST /rig/untouched/") {
        let by = by.parse::<u64>().ok().filter(|&s| s <= LONGEST_UNTOUCHED);
        let Some(by) = by else {
            return Some(bad("not a whole number of seconds up to 600"));
        };
        let Some(app) = app else {
            return Some(not_yet());
        };
        crate::runtime::rig_untouched(app, std::time::Duration::from_secs(by));
        return Some(("202 Accepted", json!({"untouched": by}).to_string()));
    }
    if let Some(what) = word("POST /rig/card-return/") {
        if !matches!(what, "keep" | "send") {
            return Some(bad("neither keep nor send"));
        }
        let Some(app) = app else {
            return Some(not_yet());
        };
        let mut kept = KEPT.lock().unwrap_or_else(|p| p.into_inner());
        if what == "keep" {
            *kept = crate::runtime::rig_card_serial(app);
        }
        let Some(serial) = *kept else {
            return Some(("409 Conflict", json!({"why": "no card"}).to_string()));
        };
        if what == "send" {
            crate::runtime::rig_card_return(app, serial);
        }
        return Some(("202 Accepted", json!({"card_return": what}).to_string()));
    }
    if let Some(state) = word("POST /rig/task-store-fault/") {
        let on = match state {
            "on" => true,
            "off" => false,
            _ => return Some(bad("the state is not on or off")),
        };
        let Some(store) = app.and_then(crate::tasks::shared_store) else {
            return Some(not_yet());
        };
        store.rig_fail_calls(on);
        return Some(("202 Accepted", json!({"task_store_fails": on}).to_string()));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use hyperme_core::scheduler::JobStore;
    use hyperme_core::tasks::{Finish, NewTask, Source, TaskStore};
    use hyperme_platform::task_store::SqliteTaskStore;

    fn post(path: &str) -> Option<(&'static str, String)> {
        request(&format!("POST {path} HTTP/1.1"), None)
    }

    /// Spec 1291 slice 1a: a move reaches everything that reads the app's clock, the wait of the
    /// scheduler and the runtime's milliseconds among them, and 0 sets it back.
    #[test]
    fn a_move_reaches_the_scheduler_and_the_runtime() {
        let _moving = MOVING.lock().unwrap_or_else(|p| p.into_inner());
        let tokio = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        let soon = MacClock.now() + Duration::seconds(50);
        let runtime_before = crate::runtime::unix_ms();
        AHEAD.store(60_000, Ordering::SeqCst);
        assert!(crate::tasks::AppClock.now() > soon);
        assert!(crate::runtime::unix_ms() >= runtime_before + 60_000);
        tokio.block_on(async {
            tokio::time::timeout(
                std::time::Duration::from_secs(5),
                crate::tasks::AppClock.sleep_until(soon),
            )
            .await
            .expect("the moment has passed on the moved clock");
        });
        AHEAD.store(0, Ordering::SeqCst);
        assert!(crate::tasks::AppClock.now() < soon);
    }

    /// Spec 1291 slice 1a: the routes take only what they name, wait for the app, and a refused
    /// request moves nothing.
    #[test]
    fn the_routes_refuse_what_they_do_not_know() {
        for bad in [
            "-5",
            "1.5",
            "",
            "soon",
            "2678400001",
            "18446744073709551616",
        ] {
            let answer = post(&format!("/rig/clock/{bad}")).unwrap();
            assert_eq!(answer.0, "400 Bad Request", "{bad:?}");
        }
        assert_eq!(
            post("/rig/clock/2678400000").unwrap().0,
            "503 Service Unavailable"
        );
        assert_eq!(
            post("/rig/task-store-fault/maybe").unwrap().0,
            "400 Bad Request"
        );
        assert_eq!(
            post("/rig/task-store-fault/on").unwrap().0,
            "503 Service Unavailable"
        );
        // Slice 2c: `presence.rs`'s stream does not run here.
        assert_eq!(post("/rig/presence/gone").unwrap().0, "400 Bad Request");
        assert_eq!(
            post("/rig/presence/locked").unwrap().0,
            "503 Service Unavailable"
        );
        for bad in [
            "/rig/untouched/601",
            "/rig/untouched/-1",
            "/rig/card-return/esc",
        ] {
            assert_eq!(post(bad).unwrap().0, "400 Bad Request", "{bad}");
        }
        for early in ["/rig/untouched/130", "/rig/card-return/keep"] {
            assert_eq!(post(early).unwrap().0, "503 Service Unavailable", "{early}");
        }
        assert!(post("/rig/clock-ahead/5").is_none());
        assert!(request("GET /rig/clock/5 HTTP/1.1", None).is_none());
    }

    /// Spec 1291 slice 1a: while the fault is on, reads, writes and planning's snapshot fail; once
    /// off, the store answers with what it held and nothing of what was refused.
    #[test]
    fn a_failing_store_fails_every_call_and_keeps_what_it_held() {
        let dir = std::env::temp_dir().join(format!("hyperme-store-fault-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let store = SqliteTaskStore::open(&dir.join("hyperme.sqlite3")).unwrap();
        let today = MacClock.now().date();
        let task = |title: &str| NewTask {
            title: title.into(),
            notes: None,
            day: None,
            due: None,
            source: Source::HyperMe,
            blocked_by: vec![],
            created_at: 0,
            arrived_day: today,
            check_date: false,
        };
        tauri::async_runtime::block_on(async {
            let kept = store.add(task("Call the bank")).await.unwrap();
            store.rig_fail_calls(true);
            assert!(store.open().await.is_err());
            assert!(store.snapshot(today, 0, 0).await.is_err());
            assert!(store.jobs().await.is_err());
            assert!(store.finish(kept, Finish::Done, 1).await.is_err());
            assert!(store.add(task("Water the plants")).await.is_err());
            store.rig_fail_calls(false);
            let open = store.open().await.unwrap();
            let held: Vec<_> = open.iter().map(|t| (t.id, t.title.as_str())).collect();
            assert_eq!(held, [(kept, "Call the bank")]);
        });
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
