//! Spec 391, slice 1: the spike that decides whether the bubble can stay in the pill's panel and
//! page (design.md, "Native Swift or the current panel and page"). Developer builds only (debug
//! assertions on; release builds do not contain it): it runs when `HYPERME_SPIKE_391=<log file>`
//! is set, shows the bead with no dictation, jobs or windows, and writes one JSON line per
//! observation to that file, which must not exist yet. Nothing here runs otherwise.
//!
//! Phases are switched by writing a word to `<log file>.cmd` (polled every 250 ms):
//! - `sheet`: the panel grows to 420 × 520 above the bead, with a page of reflowing items and a
//!   20 pt grip in its top-right corner; a press on the grip runs the native resize loop.
//! - `bead`: back to the bead.
//! - `report`: the page reports its pointer counts and reflow times.
//! - `focus`: one line with who is frontmost.
//!
//! In the bead phase a press is a click below 4 pt of movement and a window drag past it, started
//! with the kept mouse-down; a right-click or Control-click shows the menu-bar menu. Every press,
//! hover, menu and resize is followed 300 ms later by a line saying whether HyperMe became active,
//! the panel became key, or the frontmost app changed.

use std::cell::RefCell;
use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use hyperme_platform::bubble::{
    self, Focus, FocusWatch, Hooks, Mouse, Panel, Pointer, Press, Tracking, Verdict,
};
use tauri::{AppHandle, Listener, LogicalPosition, Manager};
use tauri_nspanel::ManagerExt;

use crate::PILL;

const ENV: &str = "HYPERME_SPIKE_391";
/// `production`: instead of the spike's own hooks, the bubble's real ones (bubble.rs) with the
/// preview on, watched for focus, menus and the label (review of PR 405, finding 2).
const MODE: &str = "HYPERME_SPIKE_391_MODE";
/// The grip's square in the sheet's top-right corner, in points.
const GRIP: f64 = 20.0;
/// Below this much movement a press is a click (R-8).
const SLOP: f64 = 4.0;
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
    let mut line = serde_json::json!({ "t": bubble::uptime(), "wall": wall_ms(), "ev": ev });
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
    /// The kept mouse-down of a press on the bead, and whether it became a drag.
    down: Option<Press>,
    dragging: bool,
    /// A grip press whose mouse-up the loop did not consume (a quick press and release).
    grip_open: bool,
    in_grip: bool,
    _hooks: Option<Hooks>,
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
        let production = std::env::var(MODE).is_ok_and(|m| m == "production");
        let _ = handle.run_on_main_thread(move || {
            if production {
                install_production(&h);
            } else {
                install(&h);
            }
        });
        if production {
            let h = handle.clone();
            std::thread::spawn(move || watch_production(&h));
        }
        poll_commands(&handle, path);
    });
}

fn install(app: &AppHandle) {
    let Ok(handle) = app.get_webview_panel(PILL) else {
        log("error", serde_json::json!({ "why": "no pill panel" }));
        return;
    };
    let ns = Panel::new(handle.as_panel());
    let hooks = Hooks::install(
        &ns,
        Tracking {
            moved: true,
            cursor: true,
        },
        on_pointer,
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
        serde_json::json!({ "hooks": hooks.is_some(), "frame": bead_frame, "front": bubble::frontmost() }),
    );
    SPIKE.with(|s| {
        *s.borrow_mut() = Some(Spike {
            app: app.clone(),
            window: ns,
            phase: Phase::Bead,
            bead_frame,
            down: None,
            dragging: false,
            grip_open: false,
            in_grip: false,
            _hooks: hooks,
            _focus: Some(focus),
        });
    });
}

thread_local! {
    static WATCH: RefCell<Option<FocusWatch>> = const { RefCell::new(None) };
}

/// The production check: the bubble's own hooks, exactly as with the 0.2 preview on (the panel
/// made non-resizable, the hover label, the right-click menu), and a focus watch beside them.
fn install_production(app: &AppHandle) {
    crate::bubble::mac::install(app, true);
    let Ok(handle) = app.get_webview_panel(PILL) else {
        log("error", serde_json::json!({ "why": "no pill panel" }));
        return;
    };
    let panel = Panel::new(handle.as_panel());
    let watch = FocusWatch::start(&panel, |focus| {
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
    WATCH.with(|w| *w.borrow_mut() = Some(watch));
    log(
        "installed",
        serde_json::json!({ "mode": "production", "frame": panel.frame(), "front": bubble::frontmost() }),
    );
}

/// Every 100 ms, one line whenever who is frontmost, HyperMe's activity, the panel's key state
/// or the pill's view changes (the hover label shows as the view `hint`).
fn watch_production(app: &AppHandle) {
    let mut last = String::new();
    loop {
        std::thread::sleep(Duration::from_millis(100));
        let (tx, rx) = std::sync::mpsc::channel();
        let h = app.clone();
        let _ = app.run_on_main_thread(move || {
            let key = h
                .get_webview_panel(PILL)
                .is_ok_and(|p| Panel::new(p.as_panel()).is_key());
            let _ = tx.send(serde_json::json!({
                "front": bubble::frontmost(), "hyperme_active": bubble::app_is_active(),
                "panel_key": key, "view": crate::runtime::view_kind(&h),
            }));
        });
        if let Ok(state) = rx.recv_timeout(Duration::from_secs(2)) {
            let text = state.to_string();
            if text != last {
                log("state", state);
                last = text;
            }
        }
    }
}

/// Who is frontmost, whether HyperMe is active and the panel key, now and 300 ms later.
fn focus_check(app: &AppHandle, after: &'static str) {
    let snapshot = move |when: &str, window: Panel| {
        let key = window.is_key();
        log(
            "focus",
            serde_json::json!({
                "after": after, "when": when, "front": bubble::frontmost(),
                "hyperme_active": bubble::app_is_active(), "panel_key": key,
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

fn on_pointer(pointer: Pointer) {
    let Some((app, phase, window)) = with(|s| (s.app.clone(), s.phase, s.window.clone())) else {
        return;
    };
    match pointer {
        Pointer::Entered | Pointer::Exited => {
            let ev = if pointer == Pointer::Entered {
                "hover_enter"
            } else {
                "hover_exit"
            };
            log(ev, serde_json::json!({ "phase": phase_name(phase) }));
            focus_check(&app, ev);
        }
        Pointer::Moved { x, y } | Pointer::CursorUpdate { x, y } => {
            if phase != Phase::Sheet {
                return;
            }
            let (_, _, w, _) = window.frame();
            let in_grip = x >= w - GRIP && y <= GRIP;
            let was = with(|s| std::mem::replace(&mut s.in_grip, in_grip)).unwrap_or(false);
            if in_grip {
                bubble::set_resize_cursor();
            }
            if in_grip != was {
                if !in_grip {
                    bubble::set_arrow_cursor();
                }
                let kind = if matches!(pointer, Pointer::CursorUpdate { .. }) {
                    "cursor_update"
                } else {
                    "moved"
                };
                log(
                    "grip_hover",
                    serde_json::json!({ "in": in_grip, "via": kind }),
                );
                let app = app.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_millis(150));
                    let _ = app.run_on_main_thread(move || {
                        log(
                            "cursor_shown",
                            serde_json::json!({
                                "in_grip": in_grip,
                                "system_cursor_is_resize": bubble::system_cursor_is_resize(),
                                "front": bubble::frontmost(),
                            }),
                        );
                    });
                });
            }
        }
    }
}

fn phase_name(phase: Phase) -> &'static str {
    match phase {
        Phase::Bead => "bead",
        Phase::Sheet => "sheet",
    }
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
        Phase::Bead => bead_press(&app, window, press),
        Phase::Sheet => sheet_press(&app, window, press),
    }
}

fn show_menu(app: &AppHandle) {
    let app = app.clone();
    // After the monitor returns, so the menu's own tracking loop is not nested in it.
    let _ = app.clone().run_on_main_thread(move || {
        let Some(window) = app.get_webview_window(PILL) else {
            return;
        };
        let menu = crate::runtime::tray_menu(&app);
        log(
            "menu_open",
            serde_json::json!({ "front": bubble::frontmost() }),
        );
        // Blocks until the menu closes (muda's popUpMenuPositioningItem).
        let shown = window.popup_menu_at(&menu, LogicalPosition::new(0.0, 0.0));
        log(
            "menu_closed",
            serde_json::json!({ "ok": shown.is_ok(), "front": bubble::frontmost() }),
        );
        focus_check(&app, "menu");
    });
}

fn bead_press(app: &AppHandle, window: Panel, press: &Press) -> Verdict {
    match press.mouse {
        Mouse::LeftDown => {
            log("down", serde_json::json!({ "x": press.x, "y": press.y }));
            with(|s| {
                s.down = Some(press.clone());
                s.dragging = false;
            });
            Verdict::Take
        }
        Mouse::LeftDragged => {
            let start = with(|s| (s.down.clone(), s.dragging)).unwrap_or((None, false));
            if let (Some(down), false) = start {
                let moved = ((press.x - down.x).powi(2) + (press.y - down.y).powi(2)).sqrt();
                if moved > SLOP {
                    let before = window.frame();
                    down.start_window_drag(&window);
                    with(|s| s.dragging = true);
                    log(
                        "drag_start",
                        serde_json::json!({
                            "moved": moved, "since_down_ms": (press.timestamp - down.timestamp) * 1000.0,
                            "frame_before": before,
                        }),
                    );
                    focus_check(app, "drag_start");
                }
            }
            Verdict::Take
        }
        Mouse::LeftUp => {
            let (down, dragging) =
                with(|s| (s.down.take(), std::mem::take(&mut s.dragging))).unwrap_or((None, false));
            let frame = window.frame();
            match down {
                Some(down) if dragging => log(
                    "drag_up",
                    serde_json::json!({ "held_ms": (press.timestamp - down.timestamp) * 1000.0, "frame": frame }),
                ),
                Some(down) => log(
                    "click",
                    serde_json::json!({ "held_ms": (press.timestamp - down.timestamp) * 1000.0 }),
                ),
                None => log("up_without_down", serde_json::json!({})),
            }
            focus_check(app, if dragging { "drag" } else { "click" });
            // The window server may keep the up of a drag; the frame says where it ended.
            let app = app.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(300));
                let _ = app.run_on_main_thread(move || {
                    if let Some(window) = with(|s| s.window.clone()) {
                        log(
                            "frame_after",
                            serde_json::json!({ "frame": window.frame() }),
                        );
                    }
                });
            });
            Verdict::Take
        }
        Mouse::RightDown => Verdict::Pass,
    }
}

fn sheet_press(app: &AppHandle, window: Panel, press: &Press) -> Verdict {
    let (fx, fy, fw, fh) = window.frame();
    match press.mouse {
        Mouse::LeftDown if press.x >= fw - GRIP && press.y <= GRIP => {
            let started = bubble::uptime();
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
                let done = bubble::uptime();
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
