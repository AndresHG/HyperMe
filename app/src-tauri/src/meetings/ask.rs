//! "Transcribe?" on the pill's panel, and "Start meeting" in the menu (specs/1293-meetings, R-2,
//! R-3, R-5, R-20). It shows for as long as the recorder has that card up, 20 seconds.
//!
//! **The costly failure is a yes that nobody gave.** So only [`transcribe`] gives one, for the card
//! whose serial the click or the key carries, once: whoever answers takes the card out of [`State`].
//! The yes is made of that same card, never of the settings read again.
//!
//! A card that leaves the panel in any other way is a no. That is seen by looking at the panel while
//! the card is up, so that nothing is added to the ways in which cards go, which the dictation uses.
//!
//! With the switch off there is no item, no recorder, and so no card.

use std::sync::{LazyLock, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::Duration;

use hyperme_core::meeting::{CardId, CardKind};
use hyperme_core::meeting_card::{TranscribeCard, proposed_language, start_item};
use hyperme_core::meeting_recorder::Input;
use hyperme_core::meeting_sign::may_hold_keys;
use hyperme_core::meeting_store::{MeetingStore, StartedBy};
use hyperme_core::schedule::Zone;
use hyperme_platform::call_sense::macos::now;
use hyperme_platform::meeting_sign::on_main;
use hyperme_platform::paste::{Pasteboard, macos::MacPasteboard};
use hyperme_platform::presence::{MacClock, mac_language};
use tauri::menu::{Menu, MenuItem};
use tauri::{AppHandle, Manager};
use time::UtcDateTime;

use super::mac::{Meetings, dictating};
use super::sign;
use crate::permission_notice::mac::microphone_off;
use crate::pill::MeetingView;
use crate::runtime;

/// How often the panel is looked at while the card is up.
const EACH: Duration = Duration::from_millis(250);

/// The card on the panel.
struct Up {
    /// Of the page and the keys.
    serial: u64,
    /// Of the recorder.
    id: CardId,
    card: TranscribeCard,
    keys: bool,
}

#[derive(Default)]
struct State {
    up: Option<Up>,
    /// The recorder's last card that was shown here: it goes on having it for a moment after the
    /// answer.
    last: Option<CardId>,
    serial: u64,
}

/// Held while the card is shown or closed, so the panel follows the recorder in order. The main
/// thread never takes it.
static STATE: LazyLock<Mutex<State>> = LazyLock::new(Mutex::default);
static ITEM: OnceLock<MenuItem<tauri::Wry>> = OnceLock::new();

fn state() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Takes the card with this serial, for the one answer it gets.
fn take(serial: u64) -> Option<Up> {
    state().up.take_if(|up| up.serial == serial)
}

/// "Start meeting" after "Open HyperMe", in the menu-bar menu and so in Hyper's right-click menu
/// too. Only with the switch on.
pub fn add_item(app: &AppHandle, menu: &Menu<tauri::Wry>) -> tauri::Result<()> {
    let (text, on) = start_item(false, false);
    let item = MenuItem::with_id(app, "start-meeting", text, on, None::<&str>)?;
    let after = menu.items()?.iter().position(|i| i.id() == "open-home");
    menu.insert(&item, after.map_or(0, |i| i + 1))?;
    let _ = ITEM.set(item);
    Ok(())
}

/// The item follows the dictation and the recording. Waits for nothing.
pub fn follow_item(app: &AppHandle) {
    let Some(item) = ITEM.get() else { return };
    let app = app.clone();
    on_main(move || {
        let shown = app
            .try_state::<Meetings>()
            .and_then(|meetings| meetings.inbox.shown());
        let recording = shown.is_some_and(|shown| shown.recording);
        let (text, on) = start_item(runtime::bubble_now(&app).busy, recording);
        let _ = item.set_text(text);
        let _ = item.set_enabled(on);
    });
}

/// "Start meeting" was pressed: the recorder has a card to show, or it is said that nothing can
/// record.
pub fn start(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let Some(meetings) = app.try_state::<Meetings>() else {
            return;
        };
        if runtime::bubble_now(&app).busy {
            return;
        }
        if let Err(e) = meetings.inbox.give(Input::Ask { app: None }) {
            sign::say("Nothing can be recorded", &e.message);
        }
    });
}

/// The recorder said something: the panel shows its "Transcribe?", or no longer does. Returns at
/// once.
pub fn refresh() {
    let Some(app) = sign::app() else { return };
    follow_item(app);
    tauri::async_runtime::spawn_blocking(move || follow(app));
}

fn follow(app: &AppHandle) {
    let Some(meetings) = app.try_state::<Meetings>() else {
        return;
    };
    let mut state = state();
    // Read with the lock held, so what is newest is done last.
    let asked = meetings.inbox.shown().and_then(|shown| shown.card);
    let asked = asked.filter(|card| card.kind == CardKind::Transcribe);
    let asked = asked.map(|card| card.id);
    if state.up.as_ref().map(|up| up.id) == asked {
        return;
    }
    if let Some(old) = state.up.take() {
        runtime::close_meeting_card(app, old.serial);
    }
    let Some(id) = asked.filter(|id| state.last != Some(*id)) else {
        return;
    };
    state.last = Some(id);
    // Known before the yes: nothing starts, and it says what is off (6.5).
    if let Some(card) = microphone_off() {
        sign::alert(card);
        let _ = meetings.inbox.give(Input::No(id));
        return;
    }
    state.serial += 1;
    let up = match card(app, &meetings) {
        Ok(card) => Up {
            serial: state.serial,
            id,
            card,
            keys: may_hold_keys(
                runtime::bubble_now(app).busy,
                dictating().and_then(|dictating| dictating.ended_ago(now())),
            ),
        },
        Err(e) => {
            sign::say("Nothing can be recorded", &e);
            let _ = meetings.inbox.give(Input::No(id));
            return;
        }
    };
    // Refused while a dictation is going on.
    if !runtime::show_meeting_card(app, view(&up), false) {
        let _ = meetings.inbox.give(Input::No(id));
        return;
    }
    let serial = up.serial;
    state.up = Some(up);
    drop(state);
    tauri::async_runtime::spawn(watch(app.clone(), serial));
}

/// The card for the settings of now. A call that is noticed will say here that it is
/// `StartedBy::Card`, and name its app.
fn card(app: &AppHandle, meetings: &Meetings) -> Result<TranscribeCard, String> {
    let config = runtime::config(app).map_err(|e| e.to_string())?;
    // With no last meeting to read, the Mac's language is proposed.
    let last = meetings.store.all().ok().and_then(|all| {
        let last = meetings.store.meeting(all.first()?).ok()??;
        Some(last.start.language)
    });
    let language = proposed_language(last.as_deref(), mac_language().as_deref());
    let by = StartedBy::Hand;
    Ok(TranscribeCard::new(by, None, language, &config))
}

fn view(up: &Up) -> MeetingView {
    MeetingView {
        serial: up.serial,
        title: up.card.title(),
        language: up.card.language(),
        other_language: up.card.other_language(),
        who_reads: up.card.who_reads(),
        keys: up.keys,
    }
}

/// A card that left the panel with no answer (closed, or another took its place) is a no.
async fn watch(app: AppHandle, serial: u64) {
    loop {
        tokio::time::sleep(EACH).await;
        if state().up.as_ref().is_none_or(|up| up.serial != serial) {
            return;
        }
        if runtime::meeting_card_shows(&app, serial) {
            continue;
        }
        if let (Some(up), Some(meetings)) = (take(serial), app.try_state::<Meetings>()) {
            let _ = meetings.inbox.give(Input::No(up.id));
        }
        return;
    }
}

/// The yes: ↵ on a card that held its keys, or its button.
pub async fn transcribe(app: AppHandle, serial: u64) {
    let Some(up) = take(serial) else { return };
    // First of all, so that nothing of ours covers what macOS may ask about the sound.
    runtime::close_meeting_card(&app, serial);
    let yes = move || {
        let at = UtcDateTime::now();
        let started_ms = (at.unix_timestamp_nanos() / 1_000_000) as i64;
        let offset = MacClock.offset_at(at).whole_minutes();
        Input::yes(up.id, &up.card, started_ms, i32::from(offset))
    };
    sign::start(&app, yes).await;
}

/// The other language, on the same card.
pub fn change_language(app: &AppHandle, serial: u64) {
    let mut state = state();
    if let Some(up) = state.up.as_mut().filter(|up| up.serial == serial) {
        up.card.change_language();
        runtime::show_meeting_card(app, view(up), true);
    }
}

/// Transcribe on the card with this serial (spec 1293, R-1).
#[tauri::command]
#[specta::specta]
pub async fn meetings_transcribe(app: AppHandle, serial: u64) {
    transcribe(app, serial).await;
}

/// The button that changes the language of the card (R-18).
#[tauri::command(async)]
#[specta::specta]
pub fn meetings_card_language(app: AppHandle, serial: u64) {
    change_language(&app, serial);
}

/// Copy message: what tells the others, in the language of the card (R-20). `false` when that card
/// has gone.
#[tauri::command(async)]
#[specta::specta]
pub fn meetings_copy_message(serial: u64) -> Result<bool, String> {
    let message = {
        let state = state();
        let up = state.up.as_ref().filter(|up| up.serial == serial);
        up.map(|up| up.card.message())
    };
    let Some(message) = message else {
        return Ok(false);
    };
    MacPasteboard.write_text(&message).map_err(|e| e.message)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// AC-2 (R-1): with the switch off, as in every test, there is no item and no card, so no serial
    /// is a yes; and what follows the dictation or the recorder has nothing to do.
    #[test]
    fn with_the_switch_off_there_is_no_card() {
        assert!(!super::super::on());
        refresh();
        assert!(ITEM.get().is_none());
        assert!((0..3).all(|serial| take(serial).is_none()));
        assert!(sign::app().is_none());
    }

    /// AC-2 (R-1): the item is made, and the sign gets the app, only behind the switch.
    #[test]
    fn the_switch_guards_the_item_and_the_sign() {
        let main: String = include_str!("../main.rs").split_whitespace().collect();
        assert_eq!(main.matches("meetings::ask::").count(), 1);
        assert!(main.contains("ifmeetings::on()&&letErr(e)=meetings::ask::add_item("));
        assert!(main.contains("meetings::sign::install(app.handle(),meetings::on());"));
    }
}
