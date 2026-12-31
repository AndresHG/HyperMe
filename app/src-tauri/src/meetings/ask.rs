//! "Transcribe?" on the pill's panel, and "Start meeting" in the menu (specs/1293-meetings, R-2,
//! R-3, R-5, R-20). It shows for as long as the recorder has that card up, 20 seconds.
//!
//! **The costly failure is a yes that nobody gave.** So only [`transcribe`] and
//! [`transcribe_by_key`] give one, for the card
//! whose serial the click or the key carries, once: whoever answers takes the card out of
//! [`Asking`], which holds the rules. The yes is made of that same card, never of the settings read
//! again.
//!
//! A card that leaves the panel in any other way is a no. That is seen by looking at the panel while
//! the card is up, so that nothing is added to the ways in which cards go, which the dictation uses.
//!
//! With Meetings off there is no item, no recorder, and so no card.

use std::sync::{LazyLock, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::Duration;

use hyperme_core::config::Config;
use hyperme_core::meeting::{CardId, CardKind};
use hyperme_core::meeting_ask::AskIn;
use hyperme_core::meeting_card::{TranscribeCard, proposed_language, start_item};
use hyperme_core::meeting_recorder::Input;
use hyperme_core::meeting_sign::{Asking, Up, may_hold_keys};
use hyperme_core::meeting_store::{MeetingStore, StartedBy};
use hyperme_core::schedule::Zone;
use hyperme_platform::meeting_sign::on_main;
use hyperme_platform::presence::{MacClock, mac_language};
use tauri::menu::{Menu, MenuItem};
use tauri::{AppHandle, Manager};
use time::UtcDateTime;

use super::mac::{Meetings, dictating};
use super::sign;
use crate::call_sense::now;
use crate::permission_notice::mac::microphone_off;
use crate::pill::MeetingView;
use crate::runtime;

/// How often the panel is looked at while the card is up.
const EACH: Duration = Duration::from_millis(250);

#[derive(Default)]
struct State {
    /// The card on the panel.
    asking: Asking,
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

/// "Start meeting" after "Open HyperMe", in the menu-bar menu and so in Hyper's right-click menu
/// too. Only with Meetings on.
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
    let shown = meetings.inbox.shown();
    let call = shown.as_ref().and_then(|shown| shown.call.clone());
    let asked = shown.and_then(|shown| shown.card);
    let asked = asked.filter(|card| card.kind == CardKind::Transcribe);
    if state.asking.up().map(|up| up.id) == asked.map(|card| card.id) {
        return;
    }
    if let Some(old) = state.asking.take() {
        runtime::close_meeting_card(app, old.serial);
    }
    let Some(asked) = asked.filter(|card| state.last != Some(card.id)) else {
        return;
    };
    let id = asked.id;
    state.last = Some(id);
    let by_itself = asked.by_itself;
    // Known before the yes: nothing starts, and it says what is off (6.5), if somebody asked.
    if let Some(card) = microphone_off() {
        if !by_itself {
            sign::alert(card);
        }
        let _ = meetings.inbox.give(Input::No(id));
        return;
    }
    let config = match runtime::config(app) {
        Ok(config) => config,
        Err(e) => {
            if !by_itself {
                sign::say("Nothing can be recorded", &e.to_string());
            }
            let _ = meetings.inbox.give(Input::No(id));
            return;
        }
    };
    let ask_in = call.filter(|_| by_itself).as_ref().and_then(AskIn::of);
    // "Don't ask in …" (R-46).
    if ask_in.is_some_and(|ask| !ask.is_on(&config.meetings)) {
        let _ = meetings.inbox.give(Input::No(id));
        return;
    }
    state.serial += 1;
    let mut up = Up {
        serial: state.serial,
        id,
        card: card(&meetings, &config, by_itself, ask_in),
        ask_in,
        keys: asked.takes_keys()
            && may_hold_keys(
                runtime::bubble_now(app).busy,
                dictating().and_then(|dictating| dictating.ended_ago(now())),
            ),
        since: now(),
    };
    // Refused while a dictation is going on. One that comes by itself waits for its place too (R-47).
    let (shows, refused) = match by_itself {
        true => (runtime::show_call_card(app, view(&up)), Input::NotNow(id)),
        false => (
            runtime::show_meeting_card(app, view(&up), false),
            Input::No(id),
        ),
    };
    if !shows {
        let _ = meetings.inbox.give(refused);
        return;
    }
    let serial = up.serial;
    up.since = now();
    state.asking.show(up);
    drop(state);
    tauri::async_runtime::spawn(watch(app.clone(), serial));
}

/// The card for the settings of now. One that comes by itself names the app of the call.
fn card(
    meetings: &Meetings,
    config: &Config,
    by_itself: bool,
    ask_in: Option<&AskIn>,
) -> TranscribeCard {
    // With no last meeting to read, the Mac's language is proposed.
    let last = meetings.store.all().ok().and_then(|all| {
        let last = meetings.store.meeting(all.first()?).ok()??;
        Some(last.start.language)
    });
    let language = proposed_language(last.as_deref(), mac_language().as_deref());
    let by = match by_itself {
        true => StartedBy::Card,
        false => StartedBy::Hand,
    };
    TranscribeCard::new(by, ask_in.map(|ask| ask.name), language, config)
}

fn view(up: &Up) -> MeetingView {
    MeetingView {
        serial: up.serial,
        title: up.card.title(),
        language: up.card.language(),
        other_language: up.card.other_language(),
        who_reads: up.card.who_reads(),
        never: up.ask_in.map(AskIn::stop),
        keys: up.keys,
    }
}

/// A card that left the panel with no answer (closed, or another took its place) is a no.
async fn watch(app: AppHandle, serial: u64) {
    loop {
        tokio::time::sleep(EACH).await;
        if state().asking.up().is_none_or(|up| up.serial != serial) {
            return;
        }
        if runtime::meeting_card_shows(&app, serial) {
            continue;
        }
        let gone = state().asking.gone(serial);
        if let (Some(id), Some(meetings)) = (gone, app.try_state::<Meetings>()) {
            let _ = meetings.inbox.give(Input::No(id));
        }
        return;
    }
}

/// The yes of its button.
pub async fn transcribe(app: AppHandle, serial: u64) {
    let yes = state().asking.yes(serial, now());
    begin(app, serial, yes).await;
}

/// The yes of ↵, on a card that held its keys.
pub async fn transcribe_by_key(app: AppHandle, serial: u64) {
    let yes = state().asking.yes_by_key(serial);
    begin(app, serial, yes).await;
}

async fn begin(app: AppHandle, serial: u64, yes: Option<Up>) {
    let Some(up) = yes else { return };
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
    state().asking.change_language(serial, now(), |up| {
        runtime::show_meeting_card(app, view(up), true)
    });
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

/// "Don't ask in …" (R-46): a no, and no card comes by itself for that app until Settings says so.
#[tauri::command(async)]
#[specta::specta]
pub fn meetings_never_ask(app: AppHandle, serial: u64) -> Result<(), String> {
    let Some((id, ask)) = state().asking.never(serial, now()) else {
        return Ok(());
    };
    runtime::close_meeting_card(&app, serial);
    if let Some(meetings) = app.try_state::<Meetings>() {
        let _ = meetings.inbox.give(Input::No(id));
    }
    crate::settings::settings_set(
        app,
        "meetings".into(),
        ask.setting.into(),
        serde_json::Value::Bool(false),
    )
    .inspect_err(|e| sign::say("That could not be saved", e))
}

/// For the rig: the number of the card on the panel, and whether it takes keys.
#[cfg(feature = "rig")]
pub fn card_up() -> Option<(u64, bool)> {
    state().asking.up().map(|up| (up.serial, up.keys))
}

/// Copy message: what tells the others, in the language of the card (R-20). `false` when that card
/// has gone.
#[tauri::command]
#[specta::specta]
pub async fn meetings_copy_message(serial: u64) -> Result<bool, String> {
    let message = state().asking.message(serial, now());
    let Some(message) = message else {
        return Ok(false);
    };
    crate::home::copy_text(&message).await?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    /// AC-2 (R-1): the item is made, and the sign gets the app, only with Meetings on.
    #[test]
    fn no_item_and_no_sign_with_meetings_off() {
        let main: String = include_str!("../main.rs").split_whitespace().collect();
        assert_eq!(main.matches("meetings::ask::").count(), 1);
        assert!(main.contains("ifmeetings::on()&&letErr(e)=meetings::ask::add_item("));
        assert!(main.contains("meetings::sign::install(app.handle(),meetings::on());"));
    }
}
