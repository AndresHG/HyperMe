//! The red sign and the red menu-bar icon of a meeting on the screen (specs/1293-meetings, R-7,
//! R-8). What it says is `hyperme_core::meeting_sign`; when too few answers stop a recording is the
//! recorder's rule. This only draws, looks, and hands on what is pressed.
//!
//! **The costly failure is something recorded with nothing red on the screen.** So it is drawn from
//! what the recorder shows, again each second; and what it answers is what macOS says is to be seen,
//! never that it was told to show.
//!
//! With Meetings off [`install`] keeps nothing, and the rest is never called: there is no
//! recorder. So there is no window, no timer and no other icon.

use std::cell::OnceCell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::Duration;

use hyperme_core::geometry::{Place, Size, sign_place};
use hyperme_core::meeting::{Fault, Why};
use hyperme_core::meeting_recorder::{Input, SignSeen, Told};
use hyperme_core::meeting_sign::{Act, Held, Sign, notice, sign};
use hyperme_core::meeting_store::MeetingId;
use hyperme_platform::meeting_sign::{self as window, LINE, icon_shows, on_main, screens_asleep};
use tauri::image::Image;
use tauri::{AppHandle, Manager};
use tokio::sync::oneshot;

use super::Place as AskedIn;
use super::mac::{Meetings, delete, go_on, keep, macos_asks, stop};
use super::wiring::Live;
use crate::call_sense::now;
use crate::permission_notice::mac::microphone_off;
use crate::pill::{AlertView, Card};
use crate::{icon, native_bubble};

/// How often it is drawn and looked at.
const EACH: Duration = Duration::from_secs(1);

/// How many times it is looked at before a yes, and how long between two.
const TRIES: usize = 20;
const SOON: Duration = Duration::from_millis(50);

#[derive(Default)]
struct State {
    held: Held,
    /// What is on the screen now.
    drawn: Option<Sign>,
    /// Of the buttons drawn: a click on older ones does nothing.
    serial: u32,
    icon_is_red: bool,
    ticking: bool,
    /// The last look did not see the sign; said once in the log.
    unseen: bool,
}

static APP: OnceLock<AppHandle> = OnceLock::new();
static STATE: LazyLock<Mutex<State>> = LazyLock::new(Mutex::default);

thread_local! {
    /// The window, on the main thread only, made when it is first needed.
    static WINDOW: OnceCell<Option<window::Sign>> = const { OnceCell::new() };
}

fn state() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// With Meetings `on`, gives the sign its app. It makes nothing.
pub fn install(app: &AppHandle, on: bool) {
    if on {
        let _ = APP.set(app.clone());
    }
}

/// The app, with Meetings on.
pub(super) fn app() -> Option<&'static AppHandle> {
    APP.get()
}

/// Gives the recorder a `yes`, once the sign can be seen: the streams are opened while it is
/// handled, so the sign comes first (R-7). When the sign does not show within [`TRIES`], the yes is
/// given all the same, with that answer before it, and the recorder refuses it and says why.
pub(super) async fn start(app: &AppHandle, yes: impl FnOnce() -> Input) {
    state().held.starting = true;
    let mut seen = look(app).await;
    for _ in 1..TRIES {
        // macOS says it a moment after the window is shown. Nothing to look for: the card had gone.
        if seen.is_none_or(|seen| seen.sign) {
            break;
        }
        tokio::time::sleep(SOON).await;
        seen = look(app).await;
    }
    let Some(meetings) = app.try_state::<Meetings>().filter(|_| seen.is_some()) else {
        return;
    };
    tell(app, seen);
    let (inbox, yes) = (meetings.inbox.clone(), yes());
    let done = tauri::async_runtime::spawn_blocking(move || inbox.give_and_wait(yes)).await;
    // With no answer in time the streams may still be opening, as while macOS asks about the sound:
    // the sign stays red until the recorder says something.
    if matches!(done, Ok(Ok(()))) {
        state().held.starting = false;
    }
    refresh();
}

/// Something changed: draws it again. From any thread; waits for nothing.
pub fn refresh() {
    if let Some(app) = APP.get() {
        on_main(move || {
            show(app);
        });
    }
}

/// The words of live text changed. It sets them on the open sign and nothing else: it moves nothing,
/// and asks nobody where the sign is (6.2b, L-2). From any thread; one waits at most.
pub(super) fn words() {
    static WAITS: AtomicBool = AtomicBool::new(false);
    let Some(app) = APP.get() else { return };
    if !state().held.is_open() || WAITS.swap(true, Ordering::Relaxed) {
        return;
    }
    on_main(move || {
        WAITS.store(false, Ordering::Relaxed);
        let Some(live) = app.try_state::<Arc<Live>>() else {
            return;
        };
        let words = live.words();
        let words = {
            let mut state = state();
            if !state.held.is_open() {
                return;
            }
            state.held.words = words.clone();
            // Only where there are words now: a question or an explanation stays.
            let drawn = state.drawn.as_mut().filter(|sign| !sign.words().is_empty());
            drawn.map(|sign| {
                sign.live = words;
                sign.words()
            })
        };
        WINDOW.with(|made| {
            if let (Some(Some(window)), Some(words)) = (made.get(), words) {
                window.words(&words);
            }
        });
    });
}

/// Says that a recording stopped by a fault, or did not start, in an ordinary alert: what could not
/// be shown was the sign.
pub fn told(told: &[Told]) {
    for told in told {
        let Told::Closed(ended) = told else { continue };
        let refused = ended.why == Why::Fault(Fault::StreamsRefused);
        // The user has just said No, or had said it before.
        if let Some(card) = refused.then(microphone_off).flatten() {
            alert(card);
        } else if let Some((title, line)) = notice(ended) {
            say(title, line);
        }
    }
}

pub(super) fn say(title: &str, line: &str) {
    alert(AlertView {
        title: title.to_owned(),
        detail: line.to_owned(),
        action: "Open".to_owned(),
        link: Some("hyperme://home/meetings".to_owned()),
        copy: None,
        later: None,
    });
}

/// Shows it beside Hyper, over a Draft or a deep task too, apart from the caller: a card waits for the
/// main thread.
pub(super) fn alert(card: AlertView) {
    let Some(app) = APP.get() else { return };
    tauri::async_runtime::spawn_blocking(move || {
        crate::runtime::say_stopped(app, Card::Alert(card));
    });
}

/// Draws the sign and the icon as they must be now, and looks at both; `None` when there is nothing
/// red to look for. Main thread.
fn show(app: &AppHandle) -> Option<SignSeen> {
    let meetings = app.try_state::<Meetings>()?;
    let shown = meetings.inbox.shown();
    let live = app.try_state::<Arc<Live>>();
    let (sign, serial, icon_is_red) = {
        let mut state = state();
        let recorded = |id: &MeetingId| {
            let meeting = shown.as_ref().and_then(|shown| shown.meeting.as_ref());
            meeting.is_some_and(|meeting| meeting.id == *id)
        };
        let asks = |id: &MeetingId| meetings.asked.asks(id, recorded(id));
        state.held.seen(shown.as_ref(), now(), asks);
        state.held.asking = macos_asks();
        if let Some(live) = live {
            let open = state.held.is_open();
            live.sign(open);
            // Kept no longer than they show (L-4).
            state.held.words = if open {
                live.words()
            } else {
                Default::default()
            };
        }
        let sign = sign(shown.as_ref(), &state.held, now());
        let acts = |sign: &Option<Sign>| sign.as_ref().map(|sign| sign.acts.clone());
        if acts(&sign) != acts(&state.drawn) {
            state.serial = state.serial.wrapping_add(1);
        }
        state.drawn = sign.clone();
        (sign, state.serial, state.icon_is_red)
    };
    let red = sign.as_ref().is_some_and(|sign| sign.red);
    if red != icon_is_red && set_icon(app, red) {
        state().icon_is_red = red;
    }
    let Some(sign) = sign else {
        WINDOW.with(|made| {
            if let Some(Some(window)) = made.get() {
                window.hide();
            }
        });
        return None;
    };
    let seen = WINDOW.with(|made| {
        let window = made.get_or_init(|| window::Sign::create(Box::new(clicked)));
        window
            .as_ref()
            .is_some_and(|window| draw(app, window, &sign, serial))
    });
    tick(app);
    let seen = SignSeen {
        at: now(),
        sign: seen,
        icon: state().icon_is_red && icon_is_seen(app),
        dark: screens_asleep(),
    };
    let unseen = std::mem::replace(&mut state().unseen, !seen.sign);
    // The next second puts it up again.
    if !seen.sign && !unseen {
        tracing::warn!(
            "meetings: the red sign is not on the screen; red icon: {}",
            seen.icon
        );
    }
    red.then_some(seen)
}

/// Draws and places it. Whether macOS says that it can be seen.
fn draw(app: &AppHandle, window: &window::Sign, sign: &Sign, serial: u32) -> bool {
    #[cfg(feature = "rig")]
    if crate::rig::meeting::sign_fails() {
        window.hide();
        return window.shows();
    }
    let acts: Vec<_> = sign.acts.iter().map(Act::label).collect();
    let model = serde_json::json!({
        "red": sign.red, "above": sign.above, "line": sign.line, "text": sign.text, "acts": acts,
        "serial": serial, "boxed": sign.boxed, "live": sign.words(),
    });
    let size = window.draw(model.to_string().as_bytes());
    let Some((x, y, size)) = size.and_then(|size| place(app, size)) else {
        return false;
    };
    window.place(x, y, size.width, size.height);
    window.shows()
}

/// Beside Hyper, also when it is hidden, and clear of what the pill's panel shows; in AppKit's
/// screen points.
fn place(app: &AppHandle, (width, height): (f64, f64)) -> Option<(f64, f64, Size)> {
    let (place, area) = match native_bubble::mac::kept_spot() {
        Some(spot) => (spot.place, spot.area),
        None => {
            let (place, area) = crate::runtime::screen(app)?;
            (place.unwrap_or_else(|| Place::bottom_centre(area)), area)
        }
    };
    let size = Size { width, height };
    let covered = crate::runtime::covered(app);
    let frame = sign_place(place.cell(), area, size, covered.as_slice());
    let origin = hyperme_core::geometry::Point {
        x: frame.x,
        y: frame.y,
    };
    let main_height = native_bubble::mac::main_height(app)?;
    let (x, y) = native_bubble::to_appkit(origin, height, main_height);
    Some((x.round(), y.round(), size))
}

/// Whether the icon was changed. Main thread, where Tauri does it at once.
fn set_icon(app: &AppHandle, red: bool) -> bool {
    let pixels = if red {
        icon::recording()
    } else {
        icon::speed_pill()
    };
    let image = Image::new_owned(pixels, icon::SIZE, icon::SIZE);
    app.tray_by_id("hyperme")
        .is_some_and(|tray| tray.set_icon_with_as_template(Some(image), !red).is_ok())
}

fn icon_is_seen(app: &AppHandle) -> bool {
    let seen = app.tray_by_id("hyperme").map(|tray| {
        tray.with_inner_tray_icon(|tray| {
            tray.ns_status_item().is_some_and(|icon| icon_shows(&icon))
        })
    });
    matches!(seen, Some(Ok(true)))
}

/// Draws it each second for as long as it shows, and tells the recorder what was seen. Only from
/// here and from a yes. A main thread that does not answer gets no second question.
fn tick(app: &AppHandle) {
    if std::mem::replace(&mut state().ticking, true) {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        loop {
            tokio::time::sleep(EACH).await;
            tell(&app, look(&app).await);
            let mut state = state();
            if state.drawn.is_none() {
                state.ticking = false;
                return;
            }
        }
    });
}

/// Draws it and looks, on the main thread.
async fn look(app: &AppHandle) -> Option<SignSeen> {
    let (tx, rx) = oneshot::channel();
    let app = app.clone();
    on_main(move || {
        let _ = tx.send(show(&app));
    });
    rx.await.ok().flatten()
}

fn tell(app: &AppHandle, seen: Option<SignSeen>) {
    if let (Some(seen), Some(meetings)) = (seen, app.try_state::<Meetings>()) {
        let _ = meetings.inbox.give(Input::Sign(seen));
    }
}

/// A click, on the main thread: handed on at once, since Stop waits for the streams to close.
fn clicked(button: u8, serial: u32) {
    let Some(app) = APP.get() else { return };
    let at = now();
    tauri::async_runtime::spawn_blocking(move || {
        if button == LINE {
            let left = {
                let mut state = state();
                // Meant for what was drawn: the second click of a double-click leaves no other
                // question.
                let current = state.serial == serial;
                current.then(|| state.held.clicked(at)).flatten()
            };
            // Left with no answer, as when the page is left: never a Delete.
            if let Some(id) = left {
                go_on(app, id, AskedIn::Sign);
            }
        } else {
            let act = {
                let state = state();
                let drawn = state.drawn.as_ref().filter(|_| state.serial == serial);
                let act = drawn.and_then(|sign| sign.acts.get(usize::from(button)));
                act.filter(|act| state.held.counts(act, at)).cloned()
            };
            if let Some(act) = act {
                press(app, act);
            }
        }
        refresh();
    });
}

fn press(app: &AppHandle, act: Act) {
    let give = |input| {
        if let Some(meetings) = app.try_state::<Meetings>() {
            let _ = meetings.inbox.give(input);
        }
    };
    let done = match act {
        Act::KeepGoing(card) => {
            give(Input::KeepGoing(card));
            Ok(())
        }
        Act::StopNow(card) => {
            give(Input::StopNow(card));
            Ok(())
        }
        Act::Stop(id) => stop(app, id, None),
        Act::StopAndDelete(id) => {
            // The question is open before the sign says so, or the sign would take it for answered.
            if let Some(meetings) = app.try_state::<Meetings>() {
                meetings.asked.ask(&id, AskedIn::Sign);
            }
            state().held.ask(id.clone());
            stop(app, id, Some(AskedIn::Sign))
        }
        Act::OpenPage(id) => {
            let handle = app.clone();
            let opened = app.run_on_main_thread(move || crate::home::open_meeting(&handle, &id.0));
            opened.map_err(|e| e.to_string())
        }
        Act::AllowSound => crate::settings::settings_open(app.clone(), "system-audio".to_owned()),
        Act::Keep(id) => keep(app, id),
        Act::Delete(id) => delete(app, id).map(|_| ()),
        Act::Quit => {
            let handle = app.clone();
            let quit =
                app.run_on_main_thread(move || crate::home::end(&handle, crate::home::End::Quit));
            quit.map_err(|e| e.to_string())
        }
    };
    // The sign still shows what is so: a meeting that did not stop, a question not answered.
    if let Err(e) = done {
        tracing::warn!("meetings: a press on the sign did not work: {e}");
    }
}
