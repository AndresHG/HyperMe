//! Spec 391, slice 1a: the owner's gate for the native bubble (AC-23), in a measuring build only
//! (`--features gate391`; never a release). It runs when `HYPERME_GATE_391=<log file>` is set,
//! the file not existing yet, and writes one JSON line per observation:
//!
//! - every bubble event, with who has the focus at once and 300 ms later;
//! - every step of a drag: the pointer, the bubble's new origin, the event's timestamp and when
//!   the panel moved (seconds since boot);
//! - the ring turned on at 170 s after launch and off at 290 s, so `scripts/gate-391.sh` measures
//!   idle with and without it; the hyper plan (`--only hyper`) never rings.
//!
//! A click is logged and does nothing else (it would open the quick sheet and change the focus
//! the gate checks), except in the sheet's live check (`HYPERME_GATE_391_SHEET`). The copy's hotkey presses go nowhere (runtime.rs), so the owner's own
//! HyperMe keeps dictating.

use std::fs::File;
use std::io::{BufWriter, Write};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use hyperme_platform::native_bubble::macos::NativeBubble;
use hyperme_platform::native_bubble::{Bubble, Event};
use tauri::AppHandle;

const ENV: &str = "HYPERME_GATE_391";
/// Set by `scripts/gate-391.sh --only gestures`: the bubble starts in the middle of the screen.
const CENTRE: &str = "HYPERME_GATE_391_CENTRE";
/// Set by `scripts/gate-391.sh --only sheet`: clicks open the quick sheet instead of only being
/// logged (spec 391, slice 3's live check).
const SHEET: &str = "HYPERME_GATE_391_SHEET";
/// Set by `scripts/gate-391.sh --only hyper` (Hyper's phases, Hyper.swift's `HyperSpike`): the
/// ring never goes on in that run.
const HYPER: &str = "HYPERME_HYPER_SPIKE";
/// When the ring goes on and off, from launch (scripts/gate-391.sh reads the same numbers); never
/// in the hyper plan (`HYPER`).
const RING_ON: Duration = Duration::from_secs(170);
const RING_OFF: Duration = Duration::from_secs(290);

static LOG: Mutex<Option<BufWriter<File>>> = Mutex::new(None);

/// The gate runs in this copy.
pub fn on() -> bool {
    std::env::var_os(ENV).is_some()
}

/// The sheet's live check: a click on the bubble does what it does in the app.
pub fn sheet_check() -> bool {
    std::env::var_os(SHEET).is_some()
}

fn write(line: &str) {
    let mut log = LOG
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(log) = log.as_mut() {
        let _ = writeln!(log, "{line}");
        let _ = log.flush();
    }
}

fn uptime() -> f64 {
    // Seconds since boot without sleep, as AppKit's event timestamps.
    let mut ts = Timespec { sec: 0, nsec: 0 };
    // SAFETY: a valid out pointer; CLOCK_UPTIME_RAW exists on macOS.
    #[allow(unsafe_code)]
    unsafe {
        clock_gettime(CLOCK_UPTIME_RAW, &mut ts)
    };
    ts.sec as f64 + ts.nsec as f64 / 1e9
}

#[repr(C)]
struct Timespec {
    sec: i64,
    nsec: i64,
}
const CLOCK_UPTIME_RAW: u32 = 8;
#[allow(unsafe_code)]
unsafe extern "C" {
    fn clock_gettime(clock: u32, ts: *mut Timespec) -> i32;
}

extern "C" fn drag_step(px: f64, py: f64, ox: f64, oy: f64, event: f64, moved: f64) {
    write(&format!(
        r#"{{"drag":[{px:.1},{py:.1},{ox:.1},{oy:.1},{event:.6},{moved:.6}]}}"#
    ));
}

/// Opens the log and installs the probes; nothing without `HYPERME_GATE_391`.
pub fn install(app: &AppHandle, bubble: &NativeBubble) {
    let Some(path) = std::env::var_os(ENV) else {
        return;
    };
    let Ok(file) = File::create_new(&path) else {
        tracing::warn!("gate391: the log file exists already or cannot be made");
        return;
    };
    *LOG.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(BufWriter::new(file));
    write(&format!(
        r#"{{"start":{:.3},"pid":{}}}"#,
        uptime(),
        std::process::id()
    ));
    bubble.set_drag_probe(Some(drag_step));
    // The gesture run puts the bubble in the middle of the main screen, away from the owner's own
    // HyperMe at the bottom centre, so every gesture reaches the test copy.
    if std::env::var_os(CENTRE).is_some() {
        crate::native_bubble::mac::gate_centre(app, bubble);
    }
    // The hyper plan (`scripts/gate-391.sh --only hyper`, which sets `HYPERME_HYPER_SPIKE`) never
    // turns the mark on, so the owner sees Hyper alive without it from 160 s to 260 s; the default
    // native run keeps its marked window: a task waits (the kind, then the ring, as Rust sends
    // them; D-16), and nothing after it.
    if std::env::var_os(HYPER).is_some_and(|v| !v.is_empty()) {
        return;
    }
    let started = Instant::now();
    let app = app.clone();
    std::thread::spawn(move || {
        for (at, on) in [(RING_ON, true), (RING_OFF, false)] {
            std::thread::sleep(at.saturating_sub(started.elapsed()));
            let _ = app.run_on_main_thread(move || {
                crate::native_bubble::mac::with_native(|b| {
                    let kind = if on {
                        hyperme_platform::native_bubble::WaitingKind::Task
                    } else {
                        hyperme_platform::native_bubble::WaitingKind::None
                    };
                    b.set_waiting(kind);
                    b.set_ring(on, false);
                });
                write(&format!(r#"{{"t":{:.3},"ring":{on}}}"#, uptime()));
            });
        }
    });
}

/// Logs `event` and the focus now and 300 ms later.
pub fn event(app: &AppHandle, event: Event) {
    if !on() {
        return;
    }
    let name = match event {
        Event::Entered => "entered",
        Event::Left => "left",
        Event::Click => "click",
        Event::RightClick { .. } => "right_click",
        Event::DragStarted => "drag_started",
        Event::DragEnded { .. } => "drag_ended",
        Event::ScreensChanged => "screens_changed",
        Event::ClickedOutside => "clicked_outside",
        Event::Cancel => "cancel",
        Event::Finish => "finish",
    };
    focus(app, name, 0);
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(300));
        focus(&app, name, 300);
    });
}

fn focus(app: &AppHandle, name: &'static str, after_ms: u32) {
    let _ = app.run_on_main_thread(move || {
        crate::native_bubble::mac::with_native(|b| {
            let f = b.focus();
            write(&format!(
                r#"{{"t":{:.3},"event":"{name}","after_ms":{after_ms},"bubble_key":{},"app_active":{},"any_key":{}}}"#,
                uptime(),
                f.bubble_key,
                f.app_active,
                f.any_key
            ));
        });
    });
}
