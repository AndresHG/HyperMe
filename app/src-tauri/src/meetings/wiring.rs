//! Joins the store, the steps and the recorder of the meetings to the app (specs/1293-meetings), only
//! with Meetings on. What is decided here is little: the order at launch is that of
//! [`meeting_files::launch`], and the recorder's thread is [`meeting_loop`].

use std::path::PathBuf;
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Duration;

use hyperme_core::call_sense::CallSense;
use hyperme_core::config::{Config, ResolvedTask};
use hyperme_core::meeting::{Hearing, Left};
use hyperme_core::meeting_keep::delete_old_sound;
use hyperme_core::meeting_recorder::{Input, MeetingCapture, Recorder, Told};
use hyperme_core::meeting_steps::{Pieces, Steps, StepsHost};
use hyperme_core::meeting_store::{MeetingId, MeetingStore, TurnSide};
use hyperme_core::traits::{Error, ErrorKind};
use hyperme_platform::meeting_capture::Dictating;
use hyperme_platform::meeting_files::{self, SoundFiles, sound_path};
use hyperme_platform::meeting_live::LiveText;
use hyperme_platform::meeting_loop::{self, Awake, Inbox, Waiting};
use hyperme_platform::meeting_reader;
#[cfg(not(feature = "rig"))]
use hyperme_platform::meeting_reader::macos::AppleReader;
use hyperme_platform::meeting_store::SqliteMeetingStore;
use hyperme_platform::power::KeepAwake;
use hyperme_platform::presence::{user_name, watch_leaving};
use hyperme_platform::task_store::SqliteTaskStore;
use hyperme_providers::llm::AnyModel;
use tauri::{AppHandle, Manager, Runtime};
use time::UtcDateTime;

use super::Asked;
use super::mac::{Meetings, changed, dictating, run_after, store};
use crate::call_sense::now;

/// What records, once it is built. With none, every yes is refused and no sign can show.
type Capture = Box<dyn MeetingCapture + Send>;

/// The real streams, which say what they hear to `news`; none before macOS 26, nor in a test, which
/// never opens the microphone. This opens nothing: a yes does.
#[cfg(not(feature = "rig"))]
fn capture(dictating: Dictating, news: &Inbox) -> Option<Capture> {
    if cfg!(test) {
        return None;
    }
    let news = news.clone();
    hyperme_platform::meeting_capture::macos::capture(dictating, move |heard| {
        let _ = news.give(Input::Capture(heard));
    })
}

/// A rig build opens the real ones only on a GitHub-hosted Mac, when its scenario asks (#1630).
#[cfg(feature = "rig")]
use crate::rig::meeting::capture;

/// What turns the sound into words.
#[cfg(not(feature = "rig"))]
fn reader() -> AppleReader {
    AppleReader::default()
}
/// The same for live text.
#[cfg(not(feature = "rig"))]
fn live_reader() -> AppleReader {
    AppleReader::live()
}
#[cfg(not(feature = "rig"))]
type LiveReader = AppleReader;
#[cfg(feature = "rig")]
use crate::rig::meeting::{Reader as LiveReader, live_reader, reader};

/// What is said, on the screen while it is recorded (6.2b).
pub(super) type Live = LiveText<LiveReader>;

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
        hyperme_providers::any::own_task_model(&*self.config()?, task, &keys)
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

    fn waits(&self, id: &MeetingId) -> bool {
        let meetings = self.app.try_state::<Meetings>();
        meetings.is_some_and(|meetings| meetings.asked.waits(id))
    }
}

/// Opens the meetings when Meetings is `on`. Everything else here and in the commands needs what
/// this leaves in the app, so with Meetings off nothing opens, starts or is deleted. Called once
/// at setup, after the to-dos, whose database holds the meetings.
pub fn init<R: Runtime>(app: &AppHandle<R>, on: bool) {
    if !on {
        return;
    }
    let Some(tasks) = crate::tasks::shared_store(app) else {
        tracing::warn!("meetings: the to-dos did not open");
        return;
    };
    open(app, tasks, crate::runtime::data_dir(app).join("meetings"));
}

/// [`init`] with Meetings on, for these to-dos and this folder of sound. Answers with the thread
/// that does what is left at launch.
fn open<R: Runtime>(
    app: &AppHandle<R>,
    tasks: Arc<SqliteTaskStore>,
    sound: PathBuf,
) -> Option<JoinHandle<()>> {
    open_beside(app, tasks, sound, dictating())
}

/// [`open`] beside these dictations; with `None` nothing records.
pub(crate) fn open_beside<R: Runtime>(
    app: &AppHandle<R>,
    tasks: Arc<SqliteTaskStore>,
    sound: PathBuf,
    dictating: Option<Dictating>,
) -> Option<JoinHandle<()>> {
    let store = match SqliteMeetingStore::open(tasks, sound.clone()) {
        Ok(store) => Arc::new(store),
        Err(e) => {
            tracing::warn!("meetings: the store did not open: {e}");
            return None;
        }
    };
    // Before any step can run. If nobody knows what was asked nothing opens: its text could be sent.
    let asked = match store.asked_delete() {
        Ok(ids) => Asked::again(ids),
        Err(e) => {
            tracing::warn!("meetings: the open questions were not read: {e}");
            return None;
        }
    };
    let host = AppHost {
        app: app.clone(),
        sound: sound.clone(),
    };
    let steps = Arc::new(Steps::new(store.clone(), Arc::new(reader()), host));
    let (inbox, waiting) = meeting_loop::inbox();
    // With nothing that records, the inbox has no other end from here on.
    let recording = dictating.and_then(|dictating| {
        let capture = capture(dictating.clone(), &inbox)?;
        Some((inbox.clone(), waiting, capture, dictating))
    });
    if recording.is_some() {
        let inbox = inbox.clone();
        let observers = watch_leaving(move |left| {
            let _ = inbox.give(Input::MacLeft { left, at: now() });
        });
        // They stop when dropped: kept for the life of the app, as those of the to-dos.
        std::mem::forget(observers);
    }
    app.manage(Meetings::new(store.clone(), asked, inbox, steps.clone()));
    if recording.is_some() {
        live_text(app, sound.clone(), store.clone());
    }

    let app = app.clone();
    let launch = std::thread::Builder::new()
        .name("hyperme-meetings".into())
        .spawn(move || {
            tauri::async_runtime::block_on(meeting_files::launch(
                &sound,
                &*store,
                &steps,
                |files| match recording {
                    Some((inbox, waiting, capture, dictating)) => {
                        let ends = (inbox, waiting);
                        record(&app, ends, capture, dictating, files, store.clone());
                    }
                    None => tracing::info!("meetings: nothing can record yet"),
                },
                || delete_due(&app, &store),
            ));
            changed(&app);
        });
    launch
        .inspect_err(|e| tracing::warn!("meetings: nothing left by the last run was done: {e}"))
        .ok()
}

/// Starts live text, which reads nothing until somebody looks.
fn live_text<R: Runtime>(app: &AppHandle<R>, sound: PathBuf, store: Arc<SqliteMeetingStore>) {
    let language = move |id: &MeetingId| store.meeting(id).ok()?.map(|m| m.start.language);
    let live = Arc::new(Live::new(live_reader(), sound, language));
    app.manage(live.clone());
    let mut changes = live.changes();
    tauri::async_runtime::spawn(async move { live.run().await });
    tauri::async_runtime::spawn(async move {
        while changes.changed().await.is_ok() {
            super::sign::words();
            // Four times a second at most (L-2).
            tokio::time::sleep(Duration::from_millis(250)).await;
        }
    });
}

/// Starts the recorder. It gets its files here, so the meetings of the last run are closed by now.
fn record<R: Runtime>(
    app: &AppHandle<R>,
    (inbox, waiting): (Inbox, Waiting),
    capture: Capture,
    dictating: Dictating,
    files: SoundFiles,
    store: Arc<SqliteMeetingStore>,
) {
    // Live text listens only while it shows, so no rule about silence runs (spec, 6.2b and 12.1).
    // The app's one sensor, which `setup` made before this.
    let sense = app.state::<Arc<dyn CallSense>>().inner().clone();
    // From here on a hang-up reaches the recorder (R-12): nothing else tells it.
    tauri::async_runtime::spawn(meeting_loop::follow(sense.subscribe(), inbox));
    let recorder = Recorder::new(Hearing::Nothing, capture, files, store, sense);
    let app = app.clone();
    let live = app.state::<Arc<Live>>().inner().clone();
    let mut awake = Awake::new(KeepAwake::take);
    let started = waiting.start(recorder, dictating, now, move |shown, told| {
        live.recorded(shown);
        awake.seen(shown);
        super::sign::refresh();
        super::ask::refresh();
        super::sign::told(&told);
        heard(&app, &told, shown.is_none());
        // Every time, never by how a meeting ended: whatever that was, there is none any more.
        let meeting = shown.and_then(|shown| shown.meeting.as_ref());
        crate::tasks::meeting_recorded(&app, meeting.map(|meeting| meeting.since));
    });
    if let Err(e) = started {
        tracing::warn!("meetings: the recorder did not start: {e}");
    }
}

/// What the recorder said, or that it is `gone`: the meetings that closed are deleted, if that is
/// what the user pressed, or their steps run.
fn heard<R: Runtime>(app: &AppHandle<R>, told: &[Told], gone: bool) {
    if let Some(meetings) = app.try_state::<Meetings>() {
        let delete = |id: &MeetingId| {
            meetings.delete(id).inspect_err(|e| {
                tracing::warn!("a meeting that closed was not deleted: {:?}", e.kind);
            })
        };
        for id in meetings.asked.told(told, gone, delete) {
            run_after(app, id);
        }
    }
    changed(app);
}

/// HyperMe quits: a meeting that is recorded closes at once (R-12). One to be deleted that a
/// recorder that hangs did not close goes at the next launch, and one whose question is open is asked
/// about there, also if that could not be written down when it was pressed.
pub fn quit<R: Runtime>(app: &AppHandle<R>) {
    let Some(meetings) = app.try_state::<Meetings>() else {
        return;
    };
    let left = Left::Quit;
    // An error says that nothing records, or that the next launch closes it.
    let _ = meetings
        .inbox
        .give_and_wait(Input::MacLeft { left, at: now() });
    meetings.write_down();
}

/// The rig says that the Mac is left (`POST /rig/presence/`): `watch_leaving`'s observers hear only macOS.
#[cfg(feature = "rig")]
pub(crate) fn rig_left<R: Runtime>(app: &AppHandle<R>, left: Left) {
    if let Some(meetings) = app.try_state::<Meetings>() {
        let _ = meetings.inbox.give(Input::MacLeft { left, at: now() });
    }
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
    use std::path::Path;
    use std::sync::{Mutex, mpsc};

    use hyperme_core::config::DEFAULT_CONFIG;
    use hyperme_core::config_file::ConfigFile;
    use hyperme_core::meeting::Why;
    use hyperme_core::meeting_access::{Button, MayRead, who_may_read};
    use hyperme_core::meeting_recorder::Ended;
    use hyperme_core::meeting_steps::Pressed;
    use hyperme_core::meeting_store::{
        Had, MeetingCleanup, NewMeeting, ReadSide, Sound, StartedBy, Step, StepState,
    };
    use tauri::Listener;

    use super::super::mac::{Press, go_on, holds_update, home_closed, keep, page_of, press, stop};
    use super::super::{Place, Runner, Running};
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

    /// R-22, R-23: with Meetings off, as in every test, the dictation gets nothing of a meeting.
    #[test]
    fn with_meetings_off_a_dictation_knows_of_no_meeting() {
        assert!(dictating().is_none());
    }

    /// A new folder for one test.
    fn folder(name: &str) -> PathBuf {
        let name = format!("hyperme-app-meetings-{}-{name}", std::process::id());
        let dir = std::env::temp_dir().join(name);
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("meetings")).unwrap();
        dir
    }

    /// One with no end and no step left, with a second of sound under `sound`.
    fn begun(store: &SqliteMeetingStore, sound: &Path, started_ms: i64) -> MeetingId {
        let start = NewMeeting {
            started_ms,
            utc_offset_min: 60,
            started_by: StartedBy::Card,
            language: "en-US".into(),
            cleanup: MeetingCleanup::Off,
            named: None,
        };
        let id = store.create(&start, &[]).unwrap();
        let file = sound_path(sound, &id, TurnSide::Me);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        // A header and one second of silence.
        std::fs::write(file, vec![0u8; 44 + 2 * 16_000]).unwrap();
        id
    }

    /// The meetings, open in `dir`, with one whose Delete was pressed while it is recorded, and
    /// `written` down or not.
    fn to_delete(dir: &Path, written: bool) -> (tauri::App<tauri::test::MockRuntime>, MeetingId) {
        let sound = dir.join("meetings");
        let app = tauri::test::mock_app();
        crate::bindings::events().mount_events(app.handle());
        app.manage(ConfigFile::new(dir.join("config.toml")));
        let tasks = Arc::new(SqliteTaskStore::open(&dir.join("hyperme.sqlite3")).unwrap());
        let launch = open(app.handle(), tasks, sound.clone());
        launch.expect("the store opened").join().unwrap();

        let meetings = app.state::<Meetings>();
        let id = begun(&meetings.store, &sound, 1_000);
        let write = || match written {
            true => meetings.write_delete(&id),
            false => Err(Error {
                kind: ErrorKind::Device,
                message: "no".into(),
            }),
        };
        let pressed =
            meetings
                .asked
                .delete(&id, write, || true, || panic!("not while it is recorded"));
        assert_eq!(pressed.is_ok(), written);
        (app, id)
    }

    /// AC-17, AC-38 (R-21): Delete was pressed, and HyperMe crashes before the recorder closed the
    /// meeting, or quits when it could not be written down before. The next launch deletes it with
    /// its sound.
    #[test]
    fn a_delete_outlives_a_crash_and_a_quit() {
        for crash in [true, false] {
            let dir = folder(if crash { "crash" } else { "quit" });
            let sound = dir.join("meetings");
            let (app, id) = to_delete(&dir, crash);
            if !crash {
                quit(app.handle());
            }
            drop(app);

            let tasks = Arc::new(SqliteTaskStore::open(&dir.join("hyperme.sqlite3")).unwrap());
            let store = SqliteMeetingStore::open(tasks, sound.clone()).unwrap();
            assert!(store.all().unwrap().is_empty());
            assert!(!sound_path(&sound, &id, TurnSide::Me).exists());
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    /// AC-17, AC-38 (R-21): Delete was pressed while the recorder hung. When it closes the meeting
    /// at last, the meeting and its sound go, and a Keep after that says so.
    #[test]
    fn a_late_close_deletes_the_meeting() {
        let dir = folder("late");
        let sound = dir.join("meetings");
        let (app, id) = to_delete(&dir, true);
        let meetings = app.state::<Meetings>();
        meetings.store.end(&id, 2_000, &[]).unwrap();
        let closed = Told::Closed(Ended {
            meeting: Some(id.clone()),
            why: Why::Stopped,
        });
        heard(app.handle(), &[closed], false);
        assert_eq!(meetings.store.meeting(&id).unwrap(), None);
        let kept = keep(app.handle(), id.clone());
        assert_eq!(kept.unwrap_err(), "This meeting is no longer here.");
        assert!(!sound_path(&sound, &id, TurnSide::Me).exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Notes the meetings whose steps were started.
    struct Ran(mpsc::Sender<MeetingId>);

    impl Runner for Ran {
        fn after<'a>(&'a self, id: &'a MeetingId) -> Running<'a, ()> {
            self.0.send(id.clone()).unwrap();
            Box::pin(async { Ok(()) })
        }
        fn read_again<'a>(&'a self, _: &'a MeetingId) -> Running<'a, Pressed> {
            unreachable!("nobody pressed it")
        }
        /// The press comes to nothing.
        fn make_notes<'a>(&'a self, _: &'a MeetingId, _: &'a Button) -> Running<'a, Pressed> {
            Box::pin(async { Ok(Pressed::NothingToRead) })
        }
    }

    /// The meetings of `dir` as a launch opens them, with steps that are only noted.
    fn noted(
        dir: &Path,
    ) -> (
        tauri::App<tauri::test::MockRuntime>,
        mpsc::Receiver<MeetingId>,
    ) {
        let app = tauri::test::mock_app();
        crate::bindings::events().mount_events(app.handle());
        app.manage(ConfigFile::new(dir.join("config.toml")));
        let tasks = Arc::new(SqliteTaskStore::open(&dir.join("hyperme.sqlite3")).unwrap());
        let store = SqliteMeetingStore::open(tasks, dir.join("meetings")).unwrap();
        let asked = Asked::again(store.asked_delete().unwrap());
        let (inbox, _) = meeting_loop::inbox();
        let (ran, runs) = mpsc::channel();
        let runner = Arc::new(Ran(ran));
        app.manage(Meetings::new(Arc::new(store), asked, inbox, runner));
        (app, runs)
    }

    /// L-9 (6.2b): the meeting is over and a reading of live text goes on. Its steps, which read the
    /// sound, begin when that reading is gone. Only the rig has a recognizer that is not Apple's.
    #[cfg(feature = "rig")]
    #[test]
    fn the_steps_wait_until_live_text_is_gone() {
        use hyperme_core::meeting::{Side, State};
        use hyperme_core::meeting_recorder::{Hears, MeetingFiles, Recorded, Shown};
        use hyperme_platform::fake_reader::FakeReader;
        use tokio::time::{sleep, timeout};

        let dir = folder("live-gone");
        let sound = dir.join("meetings");
        let (app, runs) = noted(&dir);
        let store = app.state::<Meetings>().store.clone();
        let id = begun(&store, &sound, 1_000);
        store.end(&id, 2_000, &[]).unwrap();
        // The files of a recording, which are read for as long as somebody looks.
        let mut files = SoundFiles::after_the_last_run(sound.clone(), &*store).unwrap();
        files.begin(&id, &[Side::Me]).unwrap();
        let reader = LiveReader::Scripted(FakeReader::default().live());
        let live = Arc::new(Live::new(reader, sound, |_| Some("en-US".into())));
        app.manage(live.clone());
        live.recorded(Some(&Shown {
            state: State::Recording,
            recording: true,
            meeting: Some(Recorded {
                id: id.clone(),
                since: Duration::ZERO,
                sides: vec![(Side::Me, Hears::Sound)],
            }),
            card: None,
            call: None,
        }));
        let running = live.clone();
        tauri::async_runtime::spawn(async move { running.run().await });
        let step = Duration::from_millis(50);
        let reads = async {
            while timeout(step, live.gone()).await.is_ok() {
                // Said each time the sign is drawn, since a meeting that is new to it forgets it.
                live.sign(true);
                sleep(step).await;
            }
        };
        let minute = Duration::from_secs(60);
        tauri::async_runtime::block_on(async { timeout(minute, reads).await })
            .expect("live text reads");

        run_after(app.handle(), id.clone());
        let early = runs.recv_timeout(Duration::from_secs(1));
        assert_eq!(
            early,
            Err(mpsc::RecvTimeoutError::Timeout),
            "it still reads"
        );
        // The recorder has let go of the meeting, which ends the reading.
        live.recorded(None);
        assert_eq!(runs.recv_timeout(minute), Ok(id));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// One of now whose notes make themselves, closed by Stop and delete with its question open.
    fn asked_about(meetings: &Meetings, sound: &Path) -> MeetingId {
        // Of today, so that its sound is not due.
        let now = UtcDateTime::now() - UtcDateTime::UNIX_EPOCH;
        let now_ms = now.whole_milliseconds() as i64;
        let id = begun(&meetings.store, sound, now_ms);
        for step in [Step::Read, Step::Notes] {
            assert!(meetings.store.set_by_itself(&id, step, true).unwrap());
        }
        let close = || meetings.store.end(&id, now_ms + 1_000, &[]);
        let (page, write) = (Some(Place::Page), meetings.question(&id));
        // Written for sure, on a slow machine too.
        let minute = Duration::from_secs(60);
        let asked = &meetings.asked;
        let stopped = asked.stop_within(minute, &id, page, write, || {}, close);
        stopped.unwrap();
        id
    }

    /// AC-17, AC-38 (R-21): a Delete that failed, then Keep, then a quit. The steps ran, and the
    /// next launch still has the meeting with its sound.
    #[test]
    fn a_keep_after_a_failed_delete_outlives_the_quit() {
        let dir = folder("keep");
        let sound = dir.join("meetings");
        let app = tauri::test::mock_app();
        crate::bindings::events().mount_events(app.handle());
        app.manage(ConfigFile::new(dir.join("config.toml")));
        let tasks = Arc::new(SqliteTaskStore::open(&dir.join("hyperme.sqlite3")).unwrap());
        let store = Arc::new(SqliteMeetingStore::open(tasks, sound.clone()).unwrap());
        let (inbox, _) = meeting_loop::inbox();
        let (ran, runs) = mpsc::channel();
        app.manage(Meetings::new(
            store.clone(),
            Asked::default(),
            inbox,
            Arc::new(Ran(ran)),
        ));
        // Of today, so that its sound is not due.
        let now = UtcDateTime::now() - UtcDateTime::UNIX_EPOCH;
        let now_ms = now.whole_milliseconds() as i64;
        let id = begun(&store, &sound, now_ms);
        store.end(&id, now_ms + 1_000, &[]).unwrap();

        let meetings = app.state::<Meetings>();
        let error = Error {
            kind: ErrorKind::Device,
            message: "no".into(),
        };
        let write = || meetings.write_delete(&id);
        let pressed = meetings.asked.delete(&id, write, || false, || Err(error));
        assert!(pressed.is_err() && meetings.asked.waits(&id));
        keep(app.handle(), id.clone()).unwrap();
        assert_eq!(runs.recv_timeout(Duration::from_secs(5)), Ok(id.clone()));
        assert!(!meetings.asked.waits(&id));
        quit(app.handle());
        drop(app);

        let tasks = Arc::new(SqliteTaskStore::open(&dir.join("hyperme.sqlite3")).unwrap());
        let store = SqliteMeetingStore::open(tasks, sound.clone()).unwrap();
        let kept = store.meeting(&id).unwrap().expect("it was kept");
        assert_eq!(kept.sound, Sound::Kept);
        assert!(sound_path(&sound, &id, TurnSide::Me).exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// AC-17 (R-21, R-42): Stop and delete closed the meeting, and HyperMe crashes or quits with the
    /// question open. The next launch reads nothing of it and asks again. Keep there runs its steps,
    /// and the launch after that has no question.
    #[test]
    fn a_question_left_open_outlives_a_crash_and_a_quit() {
        for crash in [true, false] {
            let dir = folder(if crash { "asked-crash" } else { "asked-quit" });
            let sound = dir.join("meetings");
            let (app, _) = noted(&dir);
            let id = asked_about(&app.state::<Meetings>(), &sound);
            if !crash {
                quit(app.handle());
            }
            drop(app);

            // The real launch, with the real steps.
            let app = tauri::test::mock_app();
            crate::bindings::events().mount_events(app.handle());
            app.manage(ConfigFile::new(dir.join("config.toml")));
            let tasks = Arc::new(SqliteTaskStore::open(&dir.join("hyperme.sqlite3")).unwrap());
            let launch = open(app.handle(), tasks, sound.clone());
            launch.expect("the store opened").join().unwrap();
            let meetings = app.state::<Meetings>();
            assert!(meetings.asked.waits(&id) && meetings.asked.asks_again(&id, false));
            let lines = meetings.store.steps(&id).unwrap();
            assert_eq!(lines.len(), 2);
            for line in lines {
                assert_eq!(line.state, StepState::Waiting, "{:?}", line.step);
            }
            drop(app);

            let (app, runs) = noted(&dir);
            keep(app.handle(), id.clone()).unwrap();
            assert_eq!(runs.recv_timeout(Duration::from_secs(5)), Ok(id.clone()));
            let meetings = app.state::<Meetings>();
            assert!(meetings.store.asked_delete().unwrap().is_empty());
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    /// AC-8 (R-17), AC-17: Stop and delete while another deletion holds what is written down. The
    /// question holds an update while it is on the page, and "something changed", which is what an
    /// update that waits goes on by, is told once it is written. After a crash it is still open, and
    /// holds only while its page is there: closing Home or leaving the page is no answer, and is told
    /// once it is so.
    #[test]
    fn an_update_goes_on_once_the_question_is_off_the_screen() {
        let dir = folder("asked-late");
        let (app, _runs) = noted(&dir);
        let meetings = app.state::<Meetings>();
        let id = begun(&meetings.store, &dir.join("meetings"), 1_000);
        meetings.store.end(&id, 2_000, &[]).unwrap();
        let (tells, told) = mpsc::channel();
        app.listen_any("home://refresh", move |_| {
            let _ = tells.send(());
        });

        let deleting = meetings.asked.writing();
        // Nothing records here, and Stop says so.
        assert!(stop(app.handle(), id.clone(), Some(Place::Page)).is_err());
        assert!(holds_update(app.handle()));
        // What the Stop itself told.
        while told.try_recv().is_ok() {}
        drop(deleting);
        assert_eq!(told.recv_timeout(Duration::from_secs(60)), Ok(()));
        assert!(meetings.asked.not_written().is_empty());
        assert!(holds_update(app.handle()), "it is on the page");
        drop(app);

        let (app, _runs) = noted(&dir);
        let meetings = app.state::<Meetings>();
        assert!(meetings.asked.waits(&id));
        assert!(!holds_update(app.handle()));
        let (tells, told) = mpsc::channel();
        let handle = app.handle().clone();
        app.listen_any("home://refresh", move |_| {
            let _ = tells.send(holds_update(&handle));
        });
        // Home first: leaving the page also tells of it later, when its steps end.
        for home in [true, false] {
            assert!(page_of(app.handle(), id.clone()).unwrap().asks_again);
            assert!(holds_update(app.handle()), "its page is open");
            if home {
                home_closed(app.handle());
            } else {
                go_on(app.handle(), id.clone(), Place::Page);
            }
            assert_eq!(told.recv_timeout(Duration::from_secs(60)), Ok(false));
            assert!(meetings.asked.waits(&id));
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// AC-17 (R-21, R-28): Make notes pressed with the question open answers it, and says yes only to
    /// what its button named: when the press comes to nothing, no later launch makes the notes.
    #[test]
    fn a_press_on_make_notes_answers_only_for_itself() {
        let dir = folder("asked-notes");
        let (app, _runs) = noted(&dir);
        let meetings = app.state::<Meetings>();
        let id = asked_about(&meetings, &dir.join("meetings"));
        let text = format!("{DEFAULT_CONFIG}\n[meetings]\ncleanup = \"off\"\n");
        let config = Config::parse(&text, Path::new("config.toml")).unwrap();
        let start = meetings.store.meeting(&id).unwrap().unwrap().start;
        let MayRead::IfPressed(button) = who_may_read(&start, &config, false) else {
            panic!("there is a button");
        };
        let pressed = press(app.handle(), id.clone(), Press::Notes(button));
        let pressed = tauri::async_runtime::block_on(pressed);
        assert_eq!(pressed, Ok("nothing_to_read"));
        assert!(!meetings.asked.waits(&id));
        assert!(meetings.store.asked_delete().unwrap().is_empty());
        let lines = meetings.store.steps(&id).unwrap();
        assert!(!lines.iter().any(|l| l.step == Step::Notes && l.by_itself));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// AC-16, AC-17: with Meetings on, a launch opens the store, deletes the sound of an old
    /// meeting that was read, and closes one that has no end without touching its sound. With
    /// nothing that records, Stop says so. No step is left, so no recognizer is asked.
    #[test]
    fn a_launch_opens_the_meetings() {
        let dir = folder("switch");
        let sound = dir.join("meetings");
        let tasks = Arc::new(SqliteTaskStore::open(&dir.join("hyperme.sqlite3")).unwrap());
        let before = SqliteMeetingStore::open(tasks.clone(), sound.clone()).unwrap();
        let now = UtcDateTime::now() - UtcDateTime::UNIX_EPOCH;
        let now_ms = now.whole_milliseconds() as i64;
        let [old, cut] = [1_000, now_ms].map(|at| begun(&before, &sound, at));
        before.end(&old, 2_000, &[]).unwrap();
        let run = before.begin(&old, Step::Read, "fake", "fake", false, 3_000);
        let me = ReadSide {
            side: TurnSide::Me,
            had: Had::Words,
        };
        let run = run.unwrap().expect("a closed meeting with its sound");
        let _ = before.save_reading(&run, "en-US", &[me], &[]).unwrap();
        drop(before);

        let app = tauri::test::mock_app();
        crate::bindings::events().mount_events(app.handle());
        app.manage(ConfigFile::new(dir.join("config.toml")));
        let launch = open(app.handle(), tasks, sound.clone());
        launch.expect("the store opened").join().unwrap();

        let store = store(app.handle()).expect("the store is managed");
        let meeting = |id: &MeetingId| store.meeting(id).unwrap().unwrap();
        assert_eq!(meeting(&old).sound, Sound::Gone);
        assert!(!sound_path(&sound, &old, TurnSide::Me).exists());
        assert_eq!(meeting(&cut).ended_ms, Some(now_ms + 1_000));
        assert_eq!(meeting(&cut).sound, Sound::Kept);
        assert!(sound_path(&sound, &cut, TurnSide::Me).exists());
        let meetings = app.state::<Meetings>();
        let stopped = meetings.inbox.give_and_wait(Input::Stop(cut));
        assert_eq!(stopped.unwrap_err().message, "Recording is not ready yet.");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
