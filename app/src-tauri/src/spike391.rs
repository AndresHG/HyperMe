//! Spec 391, slice 1: the spike that decided whether the bubble could stay in the pill's panel
//! and page (design.md, "Native Swift or the current panel and page"; numbers in
//! docs/results/2026-12-02-bubble-spike.md). Developer builds only (debug assertions on; release
//! builds do not contain it): it runs when `HYPERME_SPIKE_391=<log file>` is set, shows the bead
//! with no dictation, jobs or windows, and writes one JSON line per observation to that file,
//! which must not exist yet. Nothing here runs otherwise.
//!
//! What stays after spec 391 moved the bubble to a native panel is what the sheet still uses on
//! the pill's panel: the grip's press monitor and resize loop, the menu without activation, and
//! the focus probes. The bead's hover, click and window-drag probes of the first run are in
//! commit 5b5c697 (PR 405's history).
//!
//! Phases are switched by writing a word to `<log file>.cmd` (polled every 250 ms):
//! - `sheet`: the panel grows to 420 × 520 above the bead, with a page of reflowing items and a
//!   20 pt grip in its top-right corner; a press on the grip runs the native resize loop.
//! - `bead`: back to the bead.
//! - `report`: the page reports its pointer counts and reflow times.
//! - `focus`: one line with who is frontmost.
//!
//! A right-click or Control-click on the panel shows the menu-bar menu. Every menu and resize is
//! followed 300 ms later by a line saying whether HyperMe became active, the panel became key, or
//! the frontmost app changed.

use std::cell::RefCell;
use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use hyperme_platform::bubble::probe::{self, Focus, FocusWatch};
use hyperme_platform::bubble::{self, Monitor, Mouse, Panel, Press, Verdict};
use tauri::{AppHandle, Listener, Manager};
use tauri_nspanel::ManagerExt;

use crate::PILL;

const ENV: &str = "HYPERME_SPIKE_391";
/// The grip's square in the sheet's top-right corner, in points.
const GRIP: f64 = 20.0;
const SHEET: (f64, f64) = (420.0, 520.0);

/// Whether the spike runs instead of the dictation.
pub fn on() -> bool {
    std::env::var_os(ENV).is_some()
}

fn log_path() -> Option<PathBuf> {
    std::env::var_os(ENV).map(PathBuf::from)
}

static LOG: Mutex<Option<std::fs::File>> = Mutex::new(None);

fn wall_ms() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis())
}

/// One JSON line: `{"t": uptime seconds, "wall": ms, "ev": name, ...fields}`.
fn log(ev: &str, fields: serde_json::Value) {
    let mut line = serde_json::json!({ "t": probe::uptime(), "wall": wall_ms(), "ev": ev });
    if let (Some(line), Some(fields)) = (line.as_object_mut(), fields.as_object()) {
        for (k, v) in fields {
            line.insert(k.clone(), v.clone());
        }
    }
    let mut file = LOG
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(file) = file.as_mut() {
        let _ = writeln!(file, "{line}");
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Phase {
    Bead,
    Sheet,
}

struct Spike {
    app: AppHandle,
    window: Panel,
    phase: Phase,
    /// The bead's frame, to come back to.
    bead_frame: (f64, f64, f64, f64),
    /// A grip press whose mouse-up the loop did not consume (a quick press and release).
    grip_open: bool,
    _monitor: Option<Monitor>,
    _focus: Option<FocusWatch>,
}

thread_local! {
    static SPIKE: RefCell<Option<Spike>> = const { RefCell::new(None) };
}

fn with<R>(f: impl FnOnce(&mut Spike) -> R) -> Option<R> {
    SPIKE.with(|s| s.borrow_mut().as_mut().map(f))
}

/// Starts the spike once the pill's page has loaded.
pub fn start(app: &AppHandle) {
    let Some(path) = log_path() else { return };
    // A new file only: never truncates an existing one or follows a link to one.
    match std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
    {
        Ok(file) => {
            *LOG.lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(file)
        }
        Err(_) => return,
    }
    // The page's reports.
    app.listen("spike391", |event| {
        let payload: serde_json::Value =
            serde_json::from_str(event.payload()).unwrap_or(serde_json::Value::Null);
        // The page sends its report as a JSON string.
        let report = payload
            .as_str()
            .and_then(|s| serde_json::from_str(s).ok())
            .unwrap_or(payload);
        log("page_report", serde_json::json!({ "report": report }));
    });
    let handle = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(3));
        let h = handle.clone();
        let _ = handle.run_on_main_thread(move || install(&h));
        poll_commands(&handle, path);
    });
}

fn install(app: &AppHandle) {
    let Ok(handle) = app.get_webview_panel(PILL) else {
        log("error", serde_json::json!({ "why": "no pill panel" }));
        return;
    };
    let ns = Panel::new(handle.as_panel());
    // The mouse-up only for a quick grip press the loop did not consume; drags never.
    let monitor = Monitor::install(
        &ns,
        &[Mouse::LeftDown, Mouse::LeftUp, Mouse::RightDown],
        on_press,
    );
    let focus = FocusWatch::start(&ns, |focus| {
        let (what, app) = match focus {
            Focus::AppActivated(id) => ("app_activated", id),
            Focus::HyperMeActive => ("hyperme_active", String::new()),
            Focus::PanelKey => ("panel_key", String::new()),
            Focus::MenuOpened => ("menu_opened", String::new()),
            Focus::MenuClosed => ("menu_closed", String::new()),
        };
        log(
            "focus_change",
            serde_json::json!({ "what": what, "app": app }),
        );
    });
    let bead_frame = ns.frame();
    log(
        "installed",
        serde_json::json!({ "monitor": monitor.is_some(), "frame": bead_frame, "front": probe::frontmost() }),
    );
    SPIKE.with(|s| {
        *s.borrow_mut() = Some(Spike {
            app: app.clone(),
            window: ns,
            phase: Phase::Bead,
            bead_frame,
            grip_open: false,
            _monitor: monitor,
            _focus: Some(focus),
        });
    });
}

/// Who is frontmost, whether HyperMe is active and the panel key, now and 300 ms later.
fn focus_check(app: &AppHandle, after: &'static str) {
    let snapshot = move |when: &str, window: Panel| {
        let key = window.is_key();
        log(
            "focus",
            serde_json::json!({
                "after": after, "when": when, "front": probe::frontmost(),
                "hyperme_active": probe::app_is_active(), "panel_key": key,
            }),
        );
    };
    if let Some(window) = with(|s| s.window.clone()) {
        snapshot("now", window);
    }
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(300));
        let _ = app.run_on_main_thread(move || {
            if let Some(window) = with(|s| s.window.clone()) {
                snapshot("300ms", window);
            }
        });
    });
}

fn on_press(press: &Press) -> Verdict {
    let Some((app, phase, window)) = with(|s| (s.app.clone(), s.phase, s.window.clone())) else {
        return Verdict::Pass;
    };
    let menu = press.mouse == Mouse::RightDown || (press.mouse == Mouse::LeftDown && press.control);
    if menu {
        log(
            "menu_press",
            serde_json::json!({ "control": press.control }),
        );
        show_menu(&app);
        return Verdict::Take;
    }
    match phase {
        Phase::Bead => Verdict::Pass,
        Phase::Sheet => sheet_press(&app, window, press),
    }
}

fn show_menu(app: &AppHandle) {
    log(
        "menu_queued",
        serde_json::json!({ "front": probe::frontmost() }),
    );
    // The production path: queued from another thread, so the menu's loop never runs inside the
    // monitor that saw the press.
    crate::bubble::mac::queue_menu(app, None, |app| {
        log(
            "menu_closed",
            serde_json::json!({ "front": probe::frontmost() }),
        );
        focus_check(app, "menu");
    });
}

fn sheet_press(app: &AppHandle, window: Panel, press: &Press) -> Verdict {
    let (fx, fy, fw, fh) = window.frame();
    match press.mouse {
        Mouse::LeftDown if press.x >= fw - GRIP && press.y <= GRIP => {
            let started = probe::uptime();
            log(
                "grip_down",
                serde_json::json!({ "x": press.x, "y": press.y, "event_age_ms": (started - press.timestamp) * 1000.0 }),
            );
            // The grip's corner stays under the pointer: the pointer's offset from the panel's
            // top-right corner at the press.
            let (px, py) = bubble::mouse_location();
            let (dx, dy) = (fx + fw - px, fy + fh - py);
            let mut steps: Vec<serde_json::Value> = Vec::new();
            let mut worst_ms: f64 = 0.0;
            let count = bubble::track_until_up(|step| {
                let w = (step.x + dx - fx).max(200.0);
                let h = (step.y + dy - fy).max(200.0);
                window.set_frame((fx, fy, w, h));
                let done = probe::uptime();
                let took = (done - step.timestamp) * 1000.0;
                worst_ms = worst_ms.max(took);
                // How far the grip's corner is from the pointer right after the frame is set.
                let (nx, ny) = bubble::mouse_location();
                let err = ((fx + w - (nx + dx)).powi(2) + (fy + h - (ny + dy)).powi(2)).sqrt();
                steps.push(serde_json::json!({
                    "wall": wall_ms(), "w": w, "h": h, "event_to_frame_ms": took, "corner_error_pt": err,
                }));
            });
            if count == 0 {
                // A quick press and release: the button was already up; its mouse-up is still
                // queued and comes through the monitor.
                with(|s| s.grip_open = true);
            }
            log(
                "resize_done",
                serde_json::json!({ "steps": count, "worst_event_to_frame_ms": worst_ms, "detail": steps }),
            );
            focus_check(app, "resize");
            report(app);
            Verdict::Take
        }
        Mouse::LeftUp if with(|s| std::mem::take(&mut s.grip_open)).unwrap_or(false) => {
            log("grip_quick_up", serde_json::json!({}));
            Verdict::Take
        }
        _ => Verdict::Pass,
    }
}

/// The page's own counts and reflow times, sent back as the `spike391` event.
fn report(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(PILL) {
        let _ = window.eval(REPORT_JS);
    }
}

const REPORT_JS: &str = r#"(() => { const s = window.__spk; if (!s) return;
  window.__TAURI_INTERNALS__.invoke('plugin:event|emit', { event: 'spike391', payload: JSON.stringify({
    pointerdown: s.down, pointerup: s.up, click: s.click, contextmenu: s.ctx,
    frames: s.frames.slice(-600), resizes: s.ro.slice(-600) }) });
  s.frames.length = 0; s.ro.length = 0; })()"#;

const SHEET_JS: &str = r#"(() => { if (window.__spk) return;
  const css = document.createElement('style');
  css.textContent = `#spk{position:fixed;inset:0;background:#1e1e22;color:#eee;font:13px -apple-system;
    display:flex;flex-wrap:wrap;align-content:flex-start;gap:6px;padding:12px;overflow:hidden;z-index:99;border-radius:12px}
    #spk div{flex:1 1 120px;background:#333;border-radius:6px;padding:6px}
    #spkgrip{position:fixed;right:0;top:0;width:20px;height:20px;background:#888;z-index:100;border-radius:0 12px 0 4px}`;
  document.head.appendChild(css);
  const root = document.createElement('div'); root.id = 'spk';
  for (let i = 0; i < 160; i++) { const d = document.createElement('div');
    d.textContent = 'Item ' + i + ' · a line that wraps as the sheet changes width'; root.appendChild(d); }
  document.body.appendChild(root);
  const grip = document.createElement('div'); grip.id = 'spkgrip'; document.body.appendChild(grip);
  const s = window.__spk = { down: 0, up: 0, click: 0, ctx: 0, frames: [], ro: [] };
  addEventListener('pointerdown', () => s.down++, true);
  addEventListener('pointerup', () => s.up++, true);
  addEventListener('click', () => s.click++, true);
  addEventListener('contextmenu', () => s.ctx++, true);
  new ResizeObserver((es) => { for (const e of es) s.ro.push([Date.now(), Math.round(e.contentRect.width),
    Math.round(e.contentRect.height), root.scrollHeight]); }).observe(root);
  const tick = () => { s.frames.push([Date.now(), innerWidth, innerHeight]);
    if (s.frames.length > 5000) s.frames.shift(); requestAnimationFrame(tick); };
  requestAnimationFrame(tick); })()"#;

fn poll_commands(app: &AppHandle, path: PathBuf) {
    let mut cmd = path.into_os_string();
    cmd.push(".cmd");
    let cmd = PathBuf::from(cmd);
    loop {
        std::thread::sleep(Duration::from_millis(250));
        let Ok(word) = std::fs::read_to_string(&cmd) else {
            continue;
        };
        let _ = std::fs::remove_file(&cmd);
        let word = word.trim().to_owned();
        let h = app.clone();
        let _ = app.run_on_main_thread(move || command(&h, &word));
    }
}

fn command(app: &AppHandle, word: &str) {
    log("command", serde_json::json!({ "word": word }));
    let Some((window, bead)) = with(|s| (s.window.clone(), s.bead_frame)) else {
        return;
    };
    let Some(webview) = app.get_webview_window(PILL) else {
        return;
    };
    match word {
        "sheet" => {
            let (bx, by, bw, bh) = bead;
            let (w, h) = SHEET;
            let frame = (bx + bw / 2.0 - w / 2.0, by + bh + 8.0, w, h);
            window.set_frame(frame);
            let _ = webview.eval(SHEET_JS);
            with(|s| s.phase = Phase::Sheet);
            log(
                "phase",
                serde_json::json!({ "phase": "sheet", "frame": frame }),
            );
        }
        "bead" => {
            window.set_frame(bead);
            let _ = webview.eval("location.reload()");
            with(|s| s.phase = Phase::Bead);
            log(
                "phase",
                serde_json::json!({ "phase": "bead", "frame": bead }),
            );
        }
        "report" => report(app),
        "focus" => focus_check(app, "command"),
        _ => {}
    }
}
