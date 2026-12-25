//! Joins the store, the steps and the recorder of the meetings to the app (specs/1293-meetings), only
//! with the switch on. What is decided here is little: the order at launch is that of
//! [`meeting_files::launch`], and the recorder's thread is [`meeting_loop`].

use std::path::PathBuf;
use std::sync::Arc;

use hyperme_core::config::{Config, ResolvedTask};
use hyperme_core::meeting::{Hearing, Left};
use hyperme_core::meeting_keep::delete_old_sound;
use hyperme_core::meeting_recorder::{Input, MeetingCapture, Recorder};
use hyperme_core::meeting_steps::{Pieces, Steps, StepsHost};
use hyperme_core::meeting_store::{MeetingId, TurnSide};
use hyperme_core::traits::{Error, ErrorKind};
use hyperme_platform::call_sense::macos::{MacCallSense, now};
use hyperme_platform::meeting_files::{self, SoundFiles, sound_path};
use hyperme_platform::meeting_loop::{self, Inbox, Waiting};
use hyperme_platform::meeting_reader::{self, macos::AppleReader};
use hyperme_platform::meeting_store::SqliteMeetingStore;
use hyperme_platform::presence::{user_name, watch_leaving};
use hyperme_providers::llm::AnyModel;
use tauri::{AppHandle, Manager, Runtime};
use time::UtcDateTime;

use super::mac::{Meetings, changed, run_after, store};

/// What records, once it is built. With none, every yes is refused and no sign can show.
type Capture = Box<dyn MeetingCapture + Send>;

/// The real streams go here. They say what they hear to `_news`, as [`Input::Capture`].
fn capture(_news: &Inbox) -> Option<Capture> {
    None
}

/// What the steps need from the app.
struct AppHost<R: Runtime> {
    app: AppHandle<R>,
    /// The folder given to the store.
    sound: PathBuf,
}

impl<R: Runtime> StepsHost for AppHost<R> {
    type Model = AnyModel;

    fn config(&self) -> Result<Arc<Config>, Error> {
        crate::runtime::config(&self.app).map_err(|e| Error {
            kind: ErrorKind::Other,
            message: e.to_string(),
        })
    }

    fn model(&self, task: &ResolvedTask) -> Result<AnyModel, Error> {
        let keys = crate::settings::provider_keychain();
        hyperme_providers::any::own_task_model(&self.config()?, task, &keys)
    }

    fn me(&self) -> String {
        user_name()
    }

    fn sound(&self, id: &MeetingId, side: TurnSide) -> Result<Option<Pieces>, Error> {
        meeting_reader::sound(&sound_path(&self.sound, id, side))
    }

    fn changed(&self, _: &MeetingId) {
        changed(&self.app);
    }
}

/// Opens the meetings when the switch is `on`. Everything else here and in the commands needs what
/// this leaves in the app, so with the switch off nothing opens, starts or is deleted. Called once
/// at setup, after the to-dos, whose database holds the meetings.
pub fn init<R: Runtime>(app: &AppHandle<R>, on: bool) {
    if !on {
        return;
    }
    let Some(tasks) = crate::tasks::shared_store(app) else {
        tracing::warn!("meetings: the to-dos did not open");
        return;
    };
    let sound = crate::runtime::data_dir(app).join("meetings");
    let store = match SqliteMeetingStore::open(tasks, sound.clone()) {
        Ok(store) => Arc::new(store),
        Err(e) => {
            tracing::warn!("meetings: the store did not open: {e}");
            return;
        }
    };
    let host = AppHost {
        app: app.clone(),
        sound: sound.clone(),
    };
    let steps = Arc::new(Steps::new(store.clone(), Arc::new(AppleReader), host));
    let (inbox, waiting) = meeting_loop::inbox();
    // With nothing that records, the inbox has no other end from here on.
    let recording = capture(&inbox).map(|capture| (waiting, capture));
    if recording.is_some() {
        let inbox = inbox.clone();
        let observers = watch_leaving(move |left| {
            let _ = inbox.give(Input::MacLeft { left, at: now() });
        });
        // They stop when dropped: kept for the life of the app, as those of the to-dos.
        std::mem::forget(observers);
    }
    app.manage(Meetings::new(store.clone(), inbox, steps.clone()));

    let app = app.clone();
    let launch = std::thread::Builder::new()
        .name("hyperme-meetings".into())
        .spawn(move || {
            tauri::async_runtime::block_on(meeting_files::launch(
                &sound,
                &*store,
                &steps,
                |files| match recording {
                    Some((waiting, capture)) => {
                        record(&app, waiting, capture, files, store.clone());
                    }
                    None => tracing::info!("meetings: nothing can record yet"),
                },
                || delete_due(&app, &store),
            ));
            changed(&app);
        });
    if let Err(e) = launch {
        tracing::warn!("meetings: nothing left by the last run was done: {e}");
    }
}

/// Starts the recorder. It gets its files here, so the meetings of the last run are closed by now.
fn record<R: Runtime>(
    app: &AppHandle<R>,
    waiting: Waiting,
    capture: Capture,
    files: SoundFiles,
    store: Arc<SqliteMeetingStore>,
) {
    // No recognizer listens during the call yet, so no rule about silence runs (spec, 12.1).
    let sense = Arc::new(MacCallSense::of_this_mac());
    let recorder = Recorder::new(Hearing::Nothing, capture, files, store, sense);
    let app = app.clone();
    let started = waiting.start(recorder, now, move |_shown, told| {
        if let Some(meetings) = app.try_state::<Meetings>() {
            for id in meetings.asked.to_run(&told) {
                run_after(&app, id);
            }
        }
        changed(&app);
    });
    if let Err(e) = started {
        tracing::warn!("meetings: the recorder did not start: {e}");
    }
}

/// HyperMe quits: a meeting that is recorded closes at once (R-12).
pub fn quit<R: Runtime>(app: &AppHandle<R>) {
    let Some(meetings) = app.try_state::<Meetings>() else {
        return;
    };
    let left = Left::Quit;
    // An error says that nothing records, or that the next launch closes it.
    let _ = meetings
        .inbox
        .give_and_wait(Input::MacLeft { left, at: now() });
}

/// Deletes the sound that is due (R-40), on a thread that neither draws nor records. For after the
/// steps of a meeting, once a day, and when the setting changes; at launch it is the last step.
pub fn tidy<R: Runtime>(app: &AppHandle<R>) {
    let Some(store) = store(app) else { return };
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || delete_due(&app, &store));
}

fn delete_due<R: Runtime>(app: &AppHandle<R>, store: &SqliteMeetingStore) {
    // Without the settings nobody knows how long the user wants it kept.
    let config = match crate::runtime::config(app) {
        Ok(config) => config,
        Err(e) => {
            tracing::warn!("meetings: no old sound was deleted: {e}");
            return;
        }
    };
    let now = UtcDateTime::now() - UtcDateTime::UNIX_EPOCH;
    let now_ms = now.whole_milliseconds() as i64;
    match delete_old_sound(store, config.meetings.keep_sound, now_ms) {
        Ok(gone) if gone.is_empty() => {}
        Ok(_) => changed(app),
        Err(e) => tracing::warn!("meetings: no old sound was deleted: {:?}", e.kind),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use tauri::Listener;

    use super::*;

    /// AC-19 (R-54): a step that begins or ends reaches an open page.
    #[test]
    fn a_step_tells_the_open_page() {
        let app = tauri::test::mock_app();
        crate::bindings::events().mount_events(app.handle());
        let heard = Arc::new(Mutex::new(Vec::<String>::new()));
        let sink = heard.clone();
        app.listen_any("home://refresh", move |event| {
            sink.lock().unwrap().push(event.payload().to_owned());
        });
        let host = AppHost {
            app: app.handle().clone(),
            sound: PathBuf::new(),
        };
        host.changed(&MeetingId("m1".into()));
        assert_eq!(*heard.lock().unwrap(), ["\"meetings\""]);
    }
}
