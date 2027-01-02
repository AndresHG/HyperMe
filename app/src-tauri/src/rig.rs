//! Spec 671, slice 6 (R-27, AC-26, AC-27): the rig build's scenario. Compiled only with the
//! feature `rig`, which no release script passes (AC-6, `tests/release_build.rs`).
//!
//! A rig build started with `HYPERME_RIG=<scenario.toml>` first checks that it runs on a
//! GitHub-hosted macOS runner and stops with a message if not (AC-27): a rig build opens windows
//! and dictates, so setting one variable on a person's Mac must never be enough. Then it reads
//! the scenario:
//!
//! ```toml
//! data_dir = "/tmp/rig-1/data"    # config, history, traces
//! logs_dir = "/tmp/rig-1/logs"    # warnings, timing log, crash files
//! [microphone]
//! source = "system"               # the only source until the live job (slice 8)
//! [speech]
//! transcript = "add a task to call the bank"   # invented
//! transcripts = ["first words", "second words"] # spec 1049 AC-7: the first sessions', in turn
//! delay_ms = 120
//! protocol = "speechmatics"       # or "assemblyai" (#1043): the stand-in's protocol
//! [cleanup]
//! text = "Add a task to call the bank."
//! [[cleanup.replies]]              # #971: another answer when the rules hold these words
//! system_has = "answer in Spanish"
//! said_has = "cuatro"             # spec 1049 AC-7: and the request holds these
//! text = "Cada cuatro años."
//! limited = false                 # issue #1036: model `rig` answers 429, retry-after 60
//! fallback = "Cleaned elsewhere." # issue #1036: a cleanup fallback, model `rig-spare`
//! too_long = "the attic ladder"  # issue #1618: a request with these words answers 413
//! limited_has = "<untrusted_quotes_" # spec 1293 R-33: a request with these words answers 429
//! [[keys]]                        # presses sent where the hotkey listener sends them
//! at_ms = 2000
//! hold_ms = 1600
//! ```
//!
//! and seals the run (AC-26): data and logs go only to the scenario's folders, which may not be
//! or hold the installed app's or the dev app's folders; every keychain store is in memory and
//! empty at start (`KeychainStore::in_memory`). Speech and cleanup are the app's own provider
//! clients talking to stand-ins on loopback that answer with the scenario's words: a
//! Speechmatics-shaped WebSocket and an OpenAI-shaped chat completions endpoint, written into the
//! scenario's `config.toml` as providers that need no key. No key, no network beyond loopback,
//! and no change to the provider code. With the feature on and no `HYPERME_RIG`, nothing here
//! runs and the build is a test copy like any other.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Duration;

use serde::Deserialize;

pub mod browser;
pub(crate) mod call;
pub(crate) mod clock;
pub mod github;
pub mod google;
pub mod meeting;

/// The variable that names the scenario file.
pub const ENV: &str = "HYPERME_RIG";

/// The exit status of a rig build that refused its scenario (as the shell guards').
pub const REFUSED_EXIT: i32 = 2;

/// The provider names the rig writes into the scenario's config.
pub const SPEECH: &str = "rig-speech";
pub const CLEANUP: &str = "rig-cleanup";

/// One run's scenario (R-27).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scenario {
    pub data_dir: PathBuf,
    pub logs_dir: PathBuf,
    #[serde(default)]
    pub microphone: Microphone,
    pub speech: Speech,
    pub cleanup: Cleanup,
    #[serde(default)]
    pub keys: Vec<Press>,
    /// Spec 975: the stand-in Google connector and its accounts (`rig/google.rs`).
    #[serde(default)]
    pub google: Option<google::Google>,
    /// #1027: tool calls the cleanup stand-in answers to a request that offers tools, so a typed
    /// or spoken command reaches its action through the app's own router and provider client.
    #[serde(default)]
    pub commands: Vec<ScriptedCall>,
    /// Spec 1049 AC-10b: the first config has "Show while idle" off, so Hyper starts hidden.
    #[serde(default)]
    pub hide_hyper: bool,
    /// Spec 1037 AC-10: what the selection reader reports at key-down instead of asking
    /// Accessibility, whose answer depends on the runner's screen: these words selected, or
    /// nothing selected when empty. Unset, the app's own reader.
    #[serde(default)]
    pub selection: Option<String>,
    /// Spec 1049 AC-8: the stand-in GitHub issues server and its account (`rig/github.rs`).
    #[serde(default)]
    pub github: Option<github::GitHub>,
    /// Spec 1049 AC-7: tasks put in the task store at the first start ([`SeedTask`]).
    #[serde(default)]
    pub tasks: Vec<SeedTask>,
    /// Spec 1049 AC-7 (frames A and C): the first config's day start ("HH:MM"), so a test can
    /// put the day's turn a few minutes after the app starts and see the panel's date turn.
    #[serde(default)]
    pub day_start: Option<String>,
    /// #1233 AC-3: the first config's maximum length, so a test need not dictate for five minutes.
    #[serde(default)]
    pub max_length_s: Option<u64>,
    /// #1233 AC-7: the first config has the length limit as HyperMe wrote it up to 0.3.2.
    #[serde(default)]
    pub old_max_length: bool,
    /// Spec 1293: calls are recorded from made-up streams and read by a made-up recognizer
    /// (`rig/meeting.rs`). Without it a yes is answered that recording is not ready.
    #[serde(default)]
    pub meetings: bool,
    /// #1630: words the made-up recognizer knows from the start, each by its place here, so an app
    /// started again after a crash can still read what was said before it. Not with `real_streams`:
    /// real sound could be taken for one of them.
    #[serde(default)]
    pub meeting_phrases: Vec<String>,
    /// Spec 12, AC-57: how long a chat is quiet before HyperMe learns from it, in place of ten minutes.
    #[serde(default)]
    pub learn_quiet_s: Option<u64>,
    /// #1498 AC-4: how long the app's end takes, as when it has traces to send or a meeting to
    /// close ([`hold_exit`]).
    #[serde(default)]
    pub exit_ms: u64,
    /// Spec 1291: the app has the Mac's own sensor of who uses the microphone, not the scripted one
    /// (`rig/call.rs`), so the live job can time a dictation's start beside it.
    #[serde(default)]
    pub real_call_sense: bool,
    /// #1630: with `meetings`, they are recorded from macOS's own microphone and system sound, still
    /// read by the made-up recognizer (`rig/meeting.rs`). Asked again at every opening whether this
    /// is a hosted runner ([`on_this_hosted_runner`]).
    #[serde(default)]
    pub real_streams: bool,
}

/// Spec 1049 AC-7: a task a scenario puts in the task store at its first start (`[[tasks]]`),
/// through the store's own `add`, as Home's "Add a task" adds one: planned for today, or, with
/// `due_days`, due that many days from today (negative: overdue) and planned for no day; or, with
/// `due_at` (Unix seconds), due on that instant's local day at its local minute, so its nudge
/// (ten minutes ahead, `tasks::nudges`) rises while a test watches (spec 1049 AC-10a).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SeedTask {
    pub title: String,
    #[serde(default)]
    pub due_days: Option<i64>,
    #[serde(default)]
    pub due_at: Option<i64>,
}

/// The local day and minute of `unix` (seconds) at `offset`: a seed task's `due_at`.
fn due_at_local(unix: i64, offset: time::UtcOffset) -> Result<hyperme_core::tasks::Due, String> {
    let at = time::OffsetDateTime::from_unix_timestamp(unix)
        .map_err(|e| format!("due_at {unix}: {e}"))?
        .to_offset(offset);
    let minute = time::Time::from_hms(at.hour(), at.minute(), 0).map_err(|e| e.to_string())?;
    Ok(hyperme_core::tasks::Due {
        date: at.date(),
        time: Some(minute),
    })
}

/// Adds `tasks` to the task store in `data_dir`, today read as the app reads it (the local day
/// with `config`'s day start).
fn seed_tasks(data_dir: &Path, config: &str, tasks: &[SeedTask]) -> Result<(), String> {
    use hyperme_core::tasks::{Due, NewTask, Source, TaskStore};
    if tasks.is_empty() {
        return Ok(());
    }
    let rules = hyperme_core::config::Config::parse(config, Path::new("config.toml"))
        .map_err(|e| e.to_string())?
        .tasks
        .day_rules();
    let now = time::UtcDateTime::now();
    let (today, _) = crate::tasks::today_of(&hyperme_platform::presence::MacClock, &rules, now);
    let now_ms = i64::try_from((now - time::UtcDateTime::UNIX_EPOCH).whole_milliseconds())
        .map_err(|e| e.to_string())?;
    let store =
        hyperme_platform::task_store::SqliteTaskStore::open(&data_dir.join("hyperme.sqlite3"))
            .map_err(|e| format!("the task store: {e}"))?;
    for task in tasks {
        let due = match (task.due_days, task.due_at) {
            (Some(_), Some(_)) => {
                return Err(format!("{}: due_days and due_at both set", task.title));
            }
            (Some(days), None) => Some(Due {
                date: today
                    .checked_add(time::Duration::days(days))
                    .ok_or_else(|| format!("{}: due_days {days} is out of range", task.title))?,
                time: None,
            }),
            (None, Some(unix)) => {
                use hyperme_core::schedule::Zone;
                let offset = hyperme_platform::presence::MacClock.offset_at(now);
                Some(due_at_local(unix, offset)?)
            }
            (None, None) => None,
        };
        let new = NewTask {
            title: task.title.clone(),
            notes: None,
            day: due.is_none().then_some(today),
            due,
            source: Source::HyperMe,
            blocked_by: Vec::new(),
            created_at: now_ms,
            arrived_day: today,
            check_date: false,
        };
        tauri::async_runtime::block_on(store.add(new))
            .map_err(|e| format!("the task store refused {}: {e}", task.title))?;
    }
    Ok(())
}

/// The selection reader of a scenario that names its selection (spec 1037 AC-10).
#[derive(Debug)]
struct ScenarioSelection(String);

impl hyperme_core::traits::Selection for ScenarioSelection {
    fn probe(&self) -> hyperme_core::traits::Probe {
        use hyperme_core::traits::{FocusId, Probe};
        if self.0.is_empty() {
            return Probe::Empty;
        }
        Probe::Text {
            text: self.0.clone(),
            focus: FocusId {
                pid: std::process::id() as i32,
                element: 0,
            },
        }
    }

    /// Never pasted over: an edit's result is shown with Copy.
    fn still_focused(&self, _probe: &hyperme_core::traits::Probe) -> hyperme_core::traits::Focus {
        hyperme_core::traits::Focus::Moved
    }
}

/// The scenario's selection reader, when it names one (spec 1037 AC-10).
pub fn selection() -> Option<std::sync::Arc<dyn hyperme_core::traits::Selection>> {
    let text = scenario()?.selection.clone()?;
    Some(std::sync::Arc::new(ScenarioSelection(text)))
}

/// One tool call the stand-in answers (#1027): to a request that offers `tool` and whose last
/// user message holds `when`, a call of `tool` with `arguments` (a JSON object, as a model
/// writes it). A request no scripted call fits gets the cleanup words, as before.
/// Spec 922: a model that calls tools in turn asks once more after each round. `after` is how many
/// tool results the request must hold since that message, so one question gets a call, then
/// another, then the words; left out, the call answers whatever the request holds.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScriptedCall {
    pub when: String,
    pub tool: String,
    pub arguments: String,
    #[serde(default)]
    pub after: Option<usize>,
    /// Words the model writes in the same reply as the call (spec 922, AC-23).
    #[serde(default)]
    pub text: Option<String>,
    /// More calls of the same reply, after this one (spec 922, AC-27).
    #[serde(default)]
    pub with: Vec<WithCall>,
}

/// One of [`ScriptedCall::with`]: its tool need not be offered, as a model may call one that is not.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WithCall {
    pub tool: String,
    pub arguments: String,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Microphone {
    #[serde(default)]
    pub source: Source,
}

/// Where the audio comes from. The replay microphone joins with the live job (slice 8).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    #[default]
    System,
}

/// What the speech stand-in answers, and after how long.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Speech {
    pub transcript: String,
    /// Spec 1049 AC-7: the transcripts of the stand-in's first sessions, one a session in turn,
    /// so dictations in one start differ; `transcript` once they are used up.
    #[serde(default)]
    pub transcripts: Vec<String>,
    #[serde(default)]
    pub delay_ms: u64,
    /// The protocol the stand-in speaks and the rig's speech provider is written with (#1043).
    #[serde(default)]
    pub protocol: SpeechProtocol,
}

/// The speech protocols the stand-in speaks.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SpeechProtocol {
    #[default]
    Speechmatics,
    /// AssemblyAI's v3 streaming API (#1043, AC-6).
    Assemblyai,
}

/// What the cleanup stand-in answers to every request: the first of `replies` whose words are
/// in the request's system message and in its body, else `text`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cleanup {
    pub text: String,
    #[serde(default)]
    pub replies: Vec<Reply>,
    /// Issue #1036: the cleanup model (`rig`, which the classifier shares) answers as Groq does
    /// at its limit, `429` with `retry-after: 60`; the task models answer as before.
    #[serde(default)]
    pub limited: bool,
    /// Issue #1036: the config sets a cleanup fallback, [`SPARE`] on the same stand-in, which
    /// answers with these words.
    #[serde(default)]
    pub fallback: Option<String>,
    /// Issue #1618: a request that holds these words is more than the stand-in takes in one, which
    /// it says as Groq does. The config then has a second service, [`OTHER`], which takes it.
    #[serde(default)]
    pub too_long: Option<String>,
    /// Spec 1293 R-33: a request that holds these words answers `429`, with no `retry-after`, so
    /// that the next request is sent.
    #[serde(default)]
    pub limited_has: Option<String>,
}

/// #971: an answer the cleanup stand-in gives only when the request's system message holds
/// `system_has`, so the words on screen show which rules the model was sent; spec 1049 AC-7:
/// and its body holds `said_has` (a word of the transcript), so each dictation of a start has
/// words of its own. Either left out holds for every request.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reply {
    #[serde(default)]
    pub system_has: String,
    #[serde(default)]
    pub said_has: String,
    pub text: String,
    /// Spec 1049 AC-10: when asked for a stream, the answer goes out a word at a time, this many
    /// milliseconds apart, so a test sees it grow on the Chat tab; 0 sends it in one piece.
    #[serde(default)]
    pub piece_ms: u64,
}

impl Cleanup {
    /// The answer to a request whose system message is `system` and whose body is `said`.
    pub fn answer_for(&self, system: &str, said: &str) -> &str {
        self.reply_for(system, said).map_or(&self.text, |r| &r.text)
    }

    /// How far apart the pieces of that answer's stream go ([`Reply::piece_ms`]); 0 for `text`.
    pub fn pace_for(&self, system: &str, said: &str) -> u64 {
        self.reply_for(system, said).map_or(0, |r| r.piece_ms)
    }

    fn reply_for(&self, system: &str, said: &str) -> Option<&Reply> {
        self.replies
            .iter()
            .find(|r| system.contains(&r.system_has) && said.contains(&r.said_has))
    }
}

/// The cleanup fallback's model on the cleanup stand-in (issue #1036).
pub const SPARE: &str = "rig-spare";

/// Issue #1618: the second service, and its model.
const OTHER: &str = "rig-other";

/// One press of the dictation key: down `at_ms` after the dictation is wired, up `hold_ms` later.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Press {
    pub at_ms: u64,
    pub hold_ms: u64,
}

impl Press {
    pub fn at(&self) -> Duration {
        Duration::from_millis(self.at_ms)
    }
    pub fn hold(&self) -> Duration {
        Duration::from_millis(self.hold_ms)
    }
}

static SCENARIO: OnceLock<Scenario> = OnceLock::new();

/// Spec 1049 AC-10a ("with the rig's clock"), #1107: a rig run's quiet time before the quick
/// sheet or panel closes, in milliseconds, in place of [`crate::sheet_panel::IDLE`]'s two minutes.
/// Read once in [`begin`], and only under an accepted scenario.
pub const SHEET_IDLE_ENV: &str = "HYPERME_RIG_SHEET_IDLE_MS";

static SHEET_IDLE: OnceLock<Duration> = OnceLock::new();

/// [`SHEET_IDLE_ENV`]'s value as a quiet time: a whole number of milliseconds above zero, or none.
fn sheet_idle_from(value: Option<&str>) -> Option<Duration> {
    value
        .and_then(|v| v.trim().parse::<u64>().ok())
        .filter(|&ms| ms > 0)
        .map(Duration::from_millis)
}

/// The rig run's quiet time before the sheet closes, when [`SHEET_IDLE_ENV`] set one at start.
pub fn sheet_idle() -> Option<Duration> {
    SHEET_IDLE.get().copied()
}

/// This process's scenario, once [`begin`] accepted one.
pub fn scenario() -> Option<&'static Scenario> {
    #[cfg(test)]
    if let Some(forced) = forced::get() {
        return Some(forced);
    }
    SCENARIO.get()
}

/// The app's handle, for `/rig/marks` (spec 975 R-16). The stand-ins start in [`begin`], before
/// Tauri exists, so the handle reaches them once `setup` keeps it, and only under a scenario.
static APP: OnceLock<tauri::AppHandle> = OnceLock::new();

/// Called in the app's `setup`: keeps its handle for `/rig/marks`, under a scenario only.
pub fn keep_app(app: &tauri::AppHandle) {
    if keeps_app() {
        let _ = APP.set(app.clone());
    }
}

/// Whether [`keep_app`] keeps the handle: only under a scenario [`begin`] accepted (R-17).
fn keeps_app() -> bool {
    scenario().is_some()
}

/// `/rig/marks` (R-16): whether Hyper's mark is lit and whether a Draft is parked, read from the
/// waiting mark and the parked slot themselves, and whether a dictation runs (the runtime's
/// `busy`, spec 1049 7.6: with the native panel open the pill's view stays the sheet, so no view
/// says it). `None` until `setup` kept the handle.
fn marks(app: Option<&tauri::AppHandle>) -> Option<serde_json::Value> {
    let app = app?;
    Some(serde_json::json!({
        "lit": crate::waiting_mark::on(),
        "parked": crate::runtime::draft_is_parked(app),
        "todo_reads": todo_reads(),
        "busy": crate::runtime::dictation_busy(app),
    }))
}

/// Spec 1049 AC-7 (frames A and C): when the quick panel's last reads of To do that it took
/// began, as Unix ms, oldest first, so a test sees the read the panel makes by itself on the
/// minute.
static TODO_READS: std::sync::Mutex<Vec<u64>> = std::sync::Mutex::new(Vec::new());

/// How many of the panel's reads [`TODO_READS`] keeps.
const TODO_READS_KEPT: usize = 32;

/// Under a scenario, keeps when a read of To do the quick panel took began (`at`, Unix ms).
pub fn note_todo_read(at: u64) {
    if scenario().is_none() {
        return;
    }
    let mut reads = TODO_READS.lock().unwrap_or_else(|p| p.into_inner());
    reads.push(at);
    let over = reads.len().saturating_sub(TODO_READS_KEPT);
    reads.drain(..over);
}

/// The reads [`note_todo_read`] kept, for `/rig/marks`.
fn todo_reads() -> Vec<u64> {
    TODO_READS.lock().unwrap_or_else(|p| p.into_inner()).clone()
}

/// Spec 1049 AC-8: the addresses the app asked the system to open under a scenario, in order
/// (Reply's Gmail thread, Join's meeting), for `GET /rig/opened`.
static OPENED: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

/// Under a scenario, records `url` in place of opening it, so a runner opens no browser and a
/// test reads what would have opened (`GET /rig/opened`); `true` when recorded. Without a
/// scenario it records nothing and the caller opens the address as usual.
pub fn record_opened(url: &str) -> bool {
    if scenario().is_none() {
        return false;
    }
    OPENED
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .push(url.to_owned());
    true
}

/// `GET /rig/opened`: every address [`record_opened`] kept, oldest first, as a JSON array.
fn opened() -> serde_json::Value {
    serde_json::json!(*OPENED.lock().unwrap_or_else(|p| p.into_inner()))
}

/// Spec 1049 slice 6 (AC-6, AC-6a, R-8): one thing the native panel or Hyper did, as the live job
/// reads it (`GET /rig/panel-log`; `scripts/rig-live-lib.sh`, `drag_log_verdict`, `reset_verdict`,
/// `idle_pointer_verdict`). Sides are named as `placed` names them (`up_left` … `down_right`).
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(tag = "what", rename_all = "snake_case")]
pub enum PanelNote {
    /// Swift's `placed`, as Rust received it; `dragging` while Hyper is dragged.
    Placed { side: String, dragging: bool },
    /// The side Rust told Hyper to turn to (`set_sheet_open`), `None` with none.
    HyperSide { open: bool, side: Option<String> },
    /// A place Rust sent (`hm_panel_place`): the frame in top-left points, and whether it hops.
    Place {
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        hop: bool,
    },
    /// Hyper let go after a drag with the panel open.
    DragEnded,
    /// Hyper was sent to another place with the panel open, which follows once the glide is over.
    HyperMoved,
    /// Where the first card of a Draft that took the panel's place opened, in top-left points.
    Draft { x: f64, y: f64, w: f64, h: f64 },
    /// The panel closed, for any cause.
    Closed,
}

/// The notes [`note_panel`] kept, each with its time, oldest first.
static PANEL_NOTES: std::sync::Mutex<Vec<serde_json::Value>> = std::sync::Mutex::new(Vec::new());

/// How many notes [`PANEL_NOTES`] keeps: a night's run notes a few hundred.
const PANEL_NOTES_KEPT: usize = 4096;

/// Under a scenario, keeps `note` with the wall clock's Unix ms (`at`), as the live job's frame
/// sampler stamps its frames, so the two can be laid side by side. Without one it keeps nothing.
pub fn note_panel(note: PanelNote) {
    if scenario().is_none() {
        return;
    }
    let at = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX));
    let mut entry = serde_json::to_value(&note).unwrap_or_default();
    if let Some(fields) = entry.as_object_mut() {
        fields.insert("at".to_owned(), at.into());
    }
    let mut notes = PANEL_NOTES.lock().unwrap_or_else(|p| p.into_inner());
    notes.push(entry);
    let over = notes.len().saturating_sub(PANEL_NOTES_KEPT);
    notes.drain(..over);
}

/// `GET /rig/panel-log`: every note [`note_panel`] kept, oldest first, as a JSON array.
fn panel_notes() -> serde_json::Value {
    serde_json::Value::Array(
        PANEL_NOTES
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone(),
    )
}

/// How long `POST /rig/press` holds the key, as the scenarios' timed presses do.
const PRESS_HOLD: Duration = Duration::from_millis(1600);

/// Spec 1049 7.6, AC-7: while on, the quick panel's reads of To do fail as an unreadable task
/// store would (`POST /rig/todo-read-fault/on`, `/off`), so a test reaches the red line with
/// Retry and Retry's read after the fault is cleared.
static TODO_READ_FAULT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether the quick panel's next read of To do fails ([`TODO_READ_FAULT`]).
pub fn todo_read_fails() -> bool {
    TODO_READ_FAULT.load(std::sync::atomic::Ordering::SeqCst)
}

/// Spec 1049 7.6, AC-7 (slice 5): while on, the quick panel's reads of Chat fail as an
/// unreadable chat store would (`POST /rig/chat-read-fault/on`, `/off`), so a test reaches
/// Chat's red line with Retry, and Retry's read after the fault is cleared.
static CHAT_READ_FAULT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether the quick panel's next read of Chat fails ([`CHAT_READ_FAULT`]).
pub fn chat_read_fails() -> bool {
    CHAT_READ_FAULT.load(std::sync::atomic::Ordering::SeqCst)
}

/// Issue 561, spec 1049 AC-10 (slice 5): which of HyperMe's panels the rig says is key, in place
/// of AppKit's answer (`POST /rig/panels-key/<native|pill|off>`): 0 off (AppKit answers), 1 the
/// native quick panel, 2 the pill's panel. So a test reaches the moment a paste is held because a
/// panel is key while no field of HyperMe's holds the keyboard.
static PANELS_KEY: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// The rig's answer to "which panel is key", as `(pill, native)`; `None` while AppKit answers
/// ([`PANELS_KEY`]).
pub fn panels_key() -> Option<(bool, bool)> {
    match PANELS_KEY.load(std::sync::atomic::Ordering::SeqCst) {
        1 => Some((false, true)),
        2 => Some((true, false)),
        _ => None,
    }
}

/// [`PANELS_KEY`]'s value for a `/rig/panels-key/<state>` state; `None` for any other.
fn panels_key_state(state: &str) -> Option<u8> {
    match state {
        "off" => Some(0),
        "native" => Some(1),
        "pill" => Some(2),
        _ => None,
    }
}

/// Spec 922, R-33: the rig says that HyperMe hears the keys of other apps
/// (`POST /rig/hears-keys/<on|off>`), where no key listener runs.
static HEARS_KEYS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether the rig says that the keys are heard ([`HEARS_KEYS`]).
pub fn hears_keys() -> bool {
    HEARS_KEYS.load(std::sync::atomic::Ordering::SeqCst)
}

/// #1266: how long the next paste holds the app's main thread, in ms (`POST /rig/hold-main/<ms>`),
/// taken by the paste that does ([`hold_main_now`]); 0 for not at all.
static HOLD_MAIN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Whether the main thread was held across a paste since the last `POST /rig/hold-main`.
static HELD_MAIN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The longest hold a test may ask for.
const HOLD_MAIN_MAX_MS: u64 = 5_000;

/// A paste is starting (`runtime::pasting`): the main thread sleeps as long as the test asked, once,
/// so nothing queued on it is answered meanwhile.
pub fn hold_main_now() {
    let ms = HOLD_MAIN.swap(0, std::sync::atomic::Ordering::SeqCst);
    let Some(app) = APP.get().filter(|_| ms > 0) else {
        return;
    };
    let _ = app.run_on_main_thread(move || {
        HELD_MAIN.store(true, std::sync::atomic::Ordering::SeqCst);
        std::thread::sleep(Duration::from_millis(ms));
    });
}

/// #1485: how long the next block of sound holds the recording loop on its way to History, in ms
/// (`POST /rig/hold-loop/<ms>`), as a disk that does not answer would; 0 for not at all.
static HOLD_LOOP: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// The longest hold of the loop a test may ask for.
const HOLD_LOOP_MAX_MS: u64 = 60_000;

/// A block goes to History (`runtime::SharedHistory`): the loop waits as long as the test asked, once.
pub fn hold_loop_now() {
    let ms = HOLD_LOOP.swap(0, std::sync::atomic::Ordering::SeqCst);
    if ms > 0 {
        std::thread::sleep(Duration::from_millis(ms));
    }
}

/// #1266 AC-4: how much longer the next paste counts as on its way after it is over, in ms
/// (`POST /rig/keep-pasting/<ms>`), taken once; 0 for not at all.
static KEEP_PASTING: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// The longest a test may keep a paste on its way.
const KEEP_PASTING_MAX_MS: u64 = 15_000;

/// A paste is over (`runtime::pasting`): how much longer it still counts as on its way.
pub fn keep_pasting() -> Duration {
    Duration::from_millis(KEEP_PASTING.swap(0, std::sync::atomic::Ordering::SeqCst))
}

/// #1455: one page of History kept back after it was read, as a slow store would
/// (`POST /rig/hold-history/on`, `/off`): 0 not asked for, 1 the next page will be held, 2 one is
/// held. So a test does something while the page is on its way.
static HOLD_HISTORY: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// The longest a page is held when a test never lets it go.
const HOLD_HISTORY_MAX: Duration = Duration::from_secs(60);

/// A page of History was read (`home::window::page_of`): waits here until the test lets it go, when
/// one asked for that ([`HOLD_HISTORY`]). One page only; the others go through meanwhile.
/// The quick panel's Dictations and the web sheet read through there too: a test that opens one
/// while the hold is on may have it take the hold, and the panel would wait with it.
pub fn hold_history_page() {
    hold_while(&HOLD_HISTORY, HOLD_HISTORY_MAX);
}

/// Spec 12, AC-97: the next Forget kept back just before it looks (`POST /rig/hold-forget/on`, `/off`),
/// as [`HOLD_HISTORY`]: so a test asks and dictates while it is under way.
static HOLD_FORGET: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// Forget is about to open the places it looks in ([`HOLD_FORGET`]).
pub fn hold_forget() {
    hold_while(&HOLD_FORGET, HOLD_HISTORY_MAX);
}

/// Spec 12, AC-97: an answer that does not end (`POST /rig/hold-answer/on`, `/off`), so a test dictates
/// while Forget waits for it, as long as it ever waits.
static HOLD_ANSWER: std::sync::Mutex<Option<crate::door::In>> = std::sync::Mutex::new(None);

/// Takes `hold` if it is asked for (1), says so (2), and waits until it is 0 or `most` passed.
fn hold_while(hold: &std::sync::atomic::AtomicU8, most: Duration) {
    use std::sync::atomic::Ordering::SeqCst;
    if hold.compare_exchange(1, 2, SeqCst, SeqCst).is_err() {
        return;
    }
    let since = std::time::Instant::now();
    while hold.load(SeqCst) == 2 && since.elapsed() < most {
        std::thread::sleep(Duration::from_millis(20));
    }
    let _ = hold.compare_exchange(2, 0, SeqCst, SeqCst);
}

/// Spec 1049 AC-7: while on, the speech stand-in answers a forced end of utterance with
/// Speechmatics' `Error` instead of the transcript (`POST /rig/speech-fault/on`, `/off`), so a
/// dictation fails with its audio kept, and Retry, after the fault is cleared, succeeds.
static SPEECH_FAULT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Spec 922: while on, a model's request that holds a tool's result for its question is counted and
/// then waits for its answer (`POST /rig/hold/answers`, `/rig/hold/off`), so a test acts while a
/// request is under way, however fast or slow the runner is.
static HOLD_ANSWERS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The longest an answer is held, so a test that failed before it let go never hangs a run.
const HOLD_ANSWERS_MAX: Duration = Duration::from_secs(30);

/// Returns once [`HOLD_ANSWERS`] is off, or after [`HOLD_ANSWERS_MAX`].
async fn answers_let_go() {
    let limit = tokio::time::Instant::now() + HOLD_ANSWERS_MAX;
    while HOLD_ANSWERS.load(std::sync::atomic::Ordering::SeqCst)
        && tokio::time::Instant::now() < limit
    {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

/// #1486: while on, the speech stand-in keeps a forced end of utterance waiting
/// (`POST /rig/speech-hold/on`, `/off`), so a test can press Esc while the words are on their way.
static SPEECH_HOLD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// How many of them wait now: the key is up and the app waits for its words.
static SPEECH_HELD: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// #1481: while on, the speech stand-in reads nothing more of a session once its first audio came,
/// and keeps the connection open (`POST /rig/speech-stall/on`, `/off`), as a stalled network looks
/// to the app: the system's buffers fill, and then a send waits.
static SPEECH_STALL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// #1511: how long the speech stand-in rests after each message of audio it reads, in ms
/// (`POST /rig/speech-pace/<ms>`), as a network that only trickles would; 0 for not at all.
static SPEECH_PACE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// The longest rest a test may ask for.
const SPEECH_PACE_MAX_MS: u64 = 5_000;

/// Spec 1049, slice 1: how end to end tests drive the native quick panel without a pointer, on
/// the cleanup stand-in's port. `None` for any other request.
///
/// - `POST /rig/google/reply/<thread>`: a new reply on that seeded thread (spec 1049 AC-8).
/// - `POST /rig/hold/<searches|answers|off>` (spec 922): the calendar's searches wait
///   ([`google::hold_searches`]), or a model's answers to what a tool found do ([`HOLD_ANSWERS`]);
///   `off` lets go of both. 202, `{"hold": …}`; 409, with null, for searches with no Google
///   stand-in.
/// - `POST /rig/panels-key/<native|pill|off>`: the rig says that panel is key in place of
///   AppKit, or AppKit answers again ([`PANELS_KEY`], issue 561). 202, `{"panels_key": …}`.
/// - `POST /rig/hears-keys/<on|off>` (spec 922, R-33): `on` says that the keys of other apps are heard,
///   and that one just was ([`HEARS_KEYS`]). 202, `{"hears_keys": …}`.
/// - `POST /rig/hold-main/<ms>` (#1266): the next paste holds the app's main thread that long, once
///   ([`hold_main_now`]). 202, `{"hold_main_ms": <ms>}`; 400 for no whole number up to 5000.
/// - `POST /rig/hold-loop/<ms>` (#1485): the next block of a dictation's sound holds the recording
///   loop that long, once ([`hold_loop_now`]). 202, `{"hold_loop_ms": <ms>}`; 400 for no whole
///   number up to 60000.
/// - `POST /rig/keep-pasting/<ms>` (#1266): the next paste counts as on its way that much longer
///   after it is over, once ([`keep_pasting`]). 202, `{"keep_pasting_ms": <ms>}`; 400 for no whole
///   number up to 15000.
/// - `GET /rig/key-state` (#1266): `settled`, whether a paste goes without asking the main thread;
///   `pill` and `native`, whether that panel is key (`native` also while it waits for a drop);
///   `pasting`, whether a paste is on its way; `held_main`, whether a paste held the main thread
///   since it was last asked to. 200; 503 with no answer.
/// - `GET /rig/paste-key` (#1266): `copy_only`, what a paste would be told now, through the call a
///   paste makes; asking may settle the claims. 200; 503 with no answer.
/// - `POST /rig/chat-read-fault/<on|off>`: the quick panel's reads of Chat fail, or read
///   again ([`CHAT_READ_FAULT`], spec 1049 AC-7). 202, `{"chat_read_fails": …}`.
/// - `POST /rig/hold-history/<on|off>` (#1455): the next page of History, searched or not, is kept
///   back once read, or let go ([`HOLD_HISTORY`]). 202, `{"hold_history": …}`.
/// - `POST /rig/hold-forget/<on|off>` and `GET /rig/hold-forget` (spec 12, AC-97): the same, for the next
///   Forget ([`HOLD_FORGET`]).
/// - `POST /rig/hold-answer/<on|off>` and `GET /rig/hold-answer` (spec 12, AC-97): an answer that does
///   not end until `off`, and `forget_waits`, whether a Forget waits for it now. 202; 200.
/// - `GET /rig/hold-history` (#1455): `held`, whether a page is kept back now. 200.
/// - `POST /rig/speech-fault/<on|off>`: the speech stand-in fails its sessions, or answers
///   again ([`SPEECH_FAULT`], spec 1049 AC-7). 202, `{"speech_fails": …}`.
/// - `POST /rig/speech-hold/<on|off>` (#1486): the speech stand-in keeps its answers waiting, or
///   gives them ([`SPEECH_HOLD`]). 202, `{"speech_held": <how many wait now>}`; `GET
///   /rig/speech-hold` says the same, 200.
/// - `POST /rig/esc` (#1486): an Esc for the dictation, sent where the key listener sends it. 202
///   once sent; 503 before the app listens.
/// - `POST /rig/speech-stall/<on|off>`: the speech stand-in stops reading its sessions, or reads
///   again ([`SPEECH_STALL`], #1481). 202, `{"speech_stalls": …}`.
/// - `POST /rig/speech-pace/<ms>` (#1511): the speech stand-in rests that long after each message
///   of audio, until it is 0 again ([`SPEECH_PACE`]). 202, `{"speech_pace_ms": <ms>}`; 400 for no
///   whole number up to 5000.
/// - `POST /rig/press/<ms>` (#1481): `/rig/press` with the key held that long, up to a minute.
/// - `POST /rig/bubble-click`: a click on Hyper, through the bubble's own handler
///   (`native_bubble::mac::rig_click`), as Swift's callback reports one. 202 once handed over;
///   503 until `setup` kept the app's handle.
/// - `POST /rig/menu/<paste-last|copy-last>` (spec 12, AC-96): that line of the menu, through its own
///   handler (`runtime::menu_action`). 202, or 503 before the app's handle is kept.
/// - `POST /rig/shortcut`: the quick-panel shortcut (⌥Space), through its own handler
///   (`runtime::rig_shortcut`), as the key listener reports a press (AC-10b). 202 once handed
///   over; 503 until `setup` kept the app's handle.
/// - `POST /rig/panel/<kind>` with the event's JSON as the body (none for an event without
///   fields): the bytes Swift's callback sends (section 7.2), decoded by `quick_panel::decode`.
///   400 with the reason when they are not an event. A decoded event goes to the open native
///   panel's handler (`quick_panel::mac::deliver`, slice 2): 202, `{"event": …, "delivered":
///   true}`. With no native panel open the answer is 409, `{"event": …, "delivered": false,
///   "why": "no panel"}`, with the event as Rust read it.
/// - `POST /rig/key/<key>[,<key>…]` (spec 1049 slice 3, AC-8): the panel keys of 5.4, as the
///   sheet's card-key holder hands them to the open native panel (`quick_panel::mac::key`, the
///   call `runtime::sheet_key_event` makes), one after the other with nothing between them, so
///   `return,return` is a double ↵ whose second ↵ comes while the first one's action runs. Keys:
///   [`rig_keys`]. 202, `{"keys": […], "delivered": true}`; 409 with `"delivered": false` when no
///   native panel is open; 400 when a name is no panel key. It goes around the holder itself
///   (whether the keys are held is the live job's, with real key events).
/// - `POST /rig/clock-ahead/<ms>` (#1142): sets the app's wall clock (`runtime::unix_ms`) that
///   many milliseconds ahead of the real one, as a Mac that slept sees it on waking, while the
///   timers' own clock does not move; 0 sets it back. 200, `{"ahead": <ms>}`; 400 when `<ms>` is
///   not a whole number of milliseconds up to a day.
/// - `POST /rig/clock/<ms>` and the other routes of spec 1291: [`clock::request`]; its calls:
///   [`call::request`].
/// - `GET /rig/panel-selection` (spec 1049 AC-10a, Q-8): the open native panel's selected row
///   (`quick_panel::mac::rig_selection`), from which ⌘↑ picks its place: that row's own place for a
///   task, a mail thread, a waiting item or a dictation, the page for the event line: 200, `{"open": true, "selected": <row id
///   or null>}`; 409, `{"open": false}`, when no native panel shows.
/// - `GET /rig/panel-log` (spec 1049 slice 6): every [`PanelNote`] kept so far, oldest first, each
///   with its `what` and `at` (Unix ms): 200, a JSON array, empty before the first.
/// - `/rig/meeting…` (spec 1293): a scripted call ([`meeting::request`]).
fn panel_request(request: &str, app: Option<&tauri::AppHandle>) -> Option<(&'static str, String)> {
    use serde_json::json;
    if let Some(answer) = meeting::request(request, app) {
        return Some(answer);
    }
    let line = request.lines().next().unwrap_or("");
    if let Some(answer) = clock::request(line, app).or_else(|| call::request(line, app)) {
        return Some(answer);
    }
    // Spec 1037 AC-10: a press of the dictation key when the test asks, as a scenario's timed
    // presses are sent (`runtime::rig_press`): 202 once sent, 503 before the app listens.
    // `/rig/press/<ms>` holds it that long.
    let hold = line
        .strip_prefix("POST /rig/press/")
        .and_then(|rest| rest.split(' ').next()?.parse().ok())
        .filter(|ms| (1..=60_000).contains(ms))
        .map(Duration::from_millis)
        .or_else(|| line.starts_with("POST /rig/press ").then_some(PRESS_HOLD));
    if let Some(hold) = hold {
        let sent = app.is_some_and(|app| crate::runtime::rig_press(app, hold));
        return Some(if sent {
            ("202 Accepted", json!({"sent": "press"}).to_string())
        } else {
            (
                "503 Service Unavailable",
                json!({"why": "no app yet"}).to_string(),
            )
        });
    }
    // #1486: Esc, while the words are on their way.
    if line.starts_with("POST /rig/esc ") {
        let sent = app.is_some_and(crate::runtime::rig_esc);
        return Some(if sent {
            ("202 Accepted", json!({"sent": "esc"}).to_string())
        } else {
            (
                "503 Service Unavailable",
                json!({"why": "no app yet"}).to_string(),
            )
        });
    }
    // Spec 12, AC-96: the last dictation, as the menu gives it.
    if let Some(id) = line
        .strip_prefix("POST /rig/menu/")
        .and_then(|rest| rest.split(' ').next())
        .filter(|id| ["paste-last", "copy-last"].contains(id))
    {
        let sent = app.map(|app| crate::runtime::menu_action(app, id));
        return Some(if sent.is_some() {
            ("202 Accepted", json!({"sent": id}).to_string())
        } else {
            (
                "503 Service Unavailable",
                json!({"why": "no app yet"}).to_string(),
            )
        });
    }
    // #1486: the speech stand-in's answers wait from now on, or come ([`SPEECH_HOLD`]).
    let held = || {
        json!({"speech_held": SPEECH_HELD.load(std::sync::atomic::Ordering::SeqCst)}).to_string()
    };
    if line.starts_with("GET /rig/speech-hold ") {
        return Some(("200 OK", held()));
    }
    if let Some(on) = line
        .strip_prefix("POST /rig/speech-hold/")
        .and_then(|rest| rest.split(' ').next())
        .and_then(|state| match state {
            "on" => Some(true),
            "off" => Some(false),
            _ => None,
        })
    {
        SPEECH_HOLD.store(on, std::sync::atomic::Ordering::SeqCst);
        return Some(("202 Accepted", held()));
    }
    // #1086: one account's key unreadable from now on, as a locked keychain would leave it
    // (`keychain::fail_reads_of`), so a test reaches "Commands could not start". 202 once set.
    if let Some(account) = line
        .strip_prefix("POST /rig/keychain-fault/")
        .and_then(|rest| rest.split(' ').next())
        .filter(|a| !a.is_empty())
    {
        hyperme_platform::keychain::fail_reads_of(account);
        return Some(("202 Accepted", json!({"failing": account}).to_string()));
    }
    // Spec 1049 AC-7: To do's reads fail from now on, or read again ([`TODO_READ_FAULT`]).
    if let Some(on) = line
        .strip_prefix("POST /rig/todo-read-fault/")
        .and_then(|rest| rest.split(' ').next())
        .and_then(|state| match state {
            "on" => Some(true),
            "off" => Some(false),
            _ => None,
        })
    {
        TODO_READ_FAULT.store(on, std::sync::atomic::Ordering::SeqCst);
        return Some(("202 Accepted", json!({"todo_read_fails": on}).to_string()));
    }
    // Issue 561 (slice 5): the panel the rig says is key, or AppKit's answer again
    // ([`PANELS_KEY`]).
    if let Some((state, n)) = line
        .strip_prefix("POST /rig/panels-key/")
        .and_then(|rest| rest.split(' ').next())
        .and_then(|state| panels_key_state(state).map(|n| (state, n)))
    {
        PANELS_KEY.store(n, std::sync::atomic::Ordering::SeqCst);
        return Some(("202 Accepted", json!({"panels_key": state}).to_string()));
    }
    // Spec 922, R-33: whether the keys are heard ([`HEARS_KEYS`]).
    if let Some(on) =
        line.strip_prefix("POST /rig/hears-keys/")
            .and_then(|rest| match rest.split(' ').next() {
                Some("on") => Some(true),
                Some("off") => Some(false),
                _ => None,
            })
    {
        if on {
            hyperme_platform::card_keys::rig_heard_a_key();
        }
        HEARS_KEYS.store(on, std::sync::atomic::Ordering::SeqCst);
        return Some(("202 Accepted", json!({"hears_keys": on}).to_string()));
    }
    // #1266: the next paste holds the main thread ([`hold_main_now`]).
    if let Some(ms) = line
        .strip_prefix("POST /rig/hold-main/")
        .and_then(|rest| rest.split(' ').next())
    {
        return Some(match ms.parse::<u64>() {
            Ok(ms) if ms <= HOLD_MAIN_MAX_MS => {
                HELD_MAIN.store(false, std::sync::atomic::Ordering::SeqCst);
                HOLD_MAIN.store(ms, std::sync::atomic::Ordering::SeqCst);
                ("202 Accepted", json!({"hold_main_ms": ms}).to_string())
            }
            _ => (
                "400 Bad Request",
                json!({"why": "not a whole number of ms up to 5000"}).to_string(),
            ),
        });
    }
    // #1485: the next block of sound holds the recording loop ([`hold_loop_now`]).
    if let Some(ms) = line
        .strip_prefix("POST /rig/hold-loop/")
        .and_then(|rest| rest.split(' ').next())
    {
        return Some(match ms.parse::<u64>() {
            Ok(ms) if ms <= HOLD_LOOP_MAX_MS => {
                HOLD_LOOP.store(ms, std::sync::atomic::Ordering::SeqCst);
                ("202 Accepted", json!({"hold_loop_ms": ms}).to_string())
            }
            _ => (
                "400 Bad Request",
                json!({"why": "not a whole number of ms up to 60000"}).to_string(),
            ),
        });
    }
    // #1266 AC-4: the next paste stays on its way for longer ([`keep_pasting`]).
    if let Some(ms) = line
        .strip_prefix("POST /rig/keep-pasting/")
        .and_then(|rest| rest.split(' ').next())
    {
        return Some(match ms.parse::<u64>() {
            Ok(ms) if ms <= KEEP_PASTING_MAX_MS => {
                KEEP_PASTING.store(ms, std::sync::atomic::Ordering::SeqCst);
                ("202 Accepted", json!({"keep_pasting_ms": ms}).to_string())
            }
            _ => (
                "400 Bad Request",
                json!({"why": "not a whole number of ms up to 15000"}).to_string(),
            ),
        });
    }
    // #1266: what a paste would go by, beside which panels are key.
    if line.starts_with("GET /rig/key-state ") {
        return Some(match app.and_then(crate::runtime::rig_key_state) {
            Some((settled, pill, native, pasting)) => (
                "200 OK",
                json!({
                    "settled": settled,
                    "pill": pill,
                    "native": native,
                    "pasting": pasting,
                    "held_main": HELD_MAIN.load(std::sync::atomic::Ordering::SeqCst),
                })
                .to_string(),
            ),
            None => (
                "503 Service Unavailable",
                json!({"why": "the main thread did not answer"}).to_string(),
            ),
        });
    }
    // #1266 AC-2: what a paste would be told now.
    if line.starts_with("GET /rig/paste-key ") {
        return Some(match app.and_then(crate::runtime::rig_paste_key) {
            Some(copy_only) => ("200 OK", json!({"copy_only": copy_only}).to_string()),
            None => (
                "503 Service Unavailable",
                json!({"why": "no answer"}).to_string(),
            ),
        });
    }
    // Spec 1049 AC-7 (slice 5): Chat's reads fail from now on, or read again
    // ([`CHAT_READ_FAULT`]).
    if let Some(on) = line
        .strip_prefix("POST /rig/chat-read-fault/")
        .and_then(|rest| rest.split(' ').next())
        .and_then(|state| match state {
            "on" => Some(true),
            "off" => Some(false),
            _ => None,
        })
    {
        CHAT_READ_FAULT.store(on, std::sync::atomic::Ordering::SeqCst);
        return Some(("202 Accepted", json!({"chat_read_fails": on}).to_string()));
    }
    // #1455: the next page of History is kept back, or let go ([`HOLD_HISTORY`]).
    if let Some(on) = line
        .strip_prefix("POST /rig/hold-history/")
        .and_then(|rest| rest.split(' ').next())
        .and_then(|state| match state {
            "on" => Some(true),
            "off" => Some(false),
            _ => None,
        })
    {
        HOLD_HISTORY.store(u8::from(on), std::sync::atomic::Ordering::SeqCst);
        return Some(("202 Accepted", json!({"hold_history": on}).to_string()));
    }
    if line.starts_with("GET /rig/hold-history ") {
        let held = HOLD_HISTORY.load(std::sync::atomic::Ordering::SeqCst) == 2;
        return Some(("200 OK", json!({"held": held}).to_string()));
    }
    // Spec 12 AC-97: so is the next Forget ([`HOLD_FORGET`]).
    if let Some(on) = line
        .strip_prefix("POST /rig/hold-forget/")
        .and_then(|rest| rest.split(' ').next())
        .and_then(|state| match state {
            "on" => Some(true),
            "off" => Some(false),
            _ => None,
        })
    {
        HOLD_FORGET.store(u8::from(on), std::sync::atomic::Ordering::SeqCst);
        return Some(("202 Accepted", json!({"hold_forget": on}).to_string()));
    }
    if line.starts_with("GET /rig/hold-forget ") {
        let held = HOLD_FORGET.load(std::sync::atomic::Ordering::SeqCst) == 2;
        return Some(("200 OK", json!({"held": held}).to_string()));
    }
    // Spec 12 AC-97: an answer is in and stays ([`HOLD_ANSWER`]), and whether Forget waits for it.
    if let Some(on) = line
        .strip_prefix("POST /rig/hold-answer/")
        .and_then(|rest| rest.split(' ').next())
        .and_then(|state| match state {
            "on" => Some(true),
            "off" => Some(false),
            _ => None,
        })
    {
        let held = on.then(|| crate::door::DOOR.try_enter().ok()).flatten();
        let holds = held.is_some();
        *HOLD_ANSWER.lock().unwrap() = held;
        return Some(("202 Accepted", json!({"hold_answer": holds}).to_string()));
    }
    if line.starts_with("GET /rig/hold-answer ") {
        let holds = HOLD_ANSWER.lock().unwrap().is_some();
        let waits = holds && crate::door::DOOR.try_enter().is_err();
        return Some(("200 OK", json!({"forget_waits": waits}).to_string()));
    }
    // Spec 1049 AC-7: the speech stand-in fails its sessions from now on, or answers again
    // ([`SPEECH_FAULT`]).
    if let Some(on) = line
        .strip_prefix("POST /rig/speech-fault/")
        .and_then(|rest| rest.split(' ').next())
        .and_then(|state| match state {
            "on" => Some(true),
            "off" => Some(false),
            _ => None,
        })
    {
        SPEECH_FAULT.store(on, std::sync::atomic::Ordering::SeqCst);
        return Some(("202 Accepted", json!({"speech_fails": on}).to_string()));
    }
    // #1481: the speech stand-in stops reading, or reads again ([`SPEECH_STALL`]).
    if let Some(on) = line
        .strip_prefix("POST /rig/speech-stall/")
        .and_then(|rest| rest.split(' ').next())
        .and_then(|state| match state {
            "on" => Some(true),
            "off" => Some(false),
            _ => None,
        })
    {
        SPEECH_STALL.store(on, std::sync::atomic::Ordering::SeqCst);
        return Some(("202 Accepted", json!({"speech_stalls": on}).to_string()));
    }
    // #1511: the speech stand-in reads slowly, or at full speed again ([`SPEECH_PACE`]).
    if let Some(ms) = line
        .strip_prefix("POST /rig/speech-pace/")
        .and_then(|rest| rest.split(' ').next())
    {
        return Some(match ms.parse::<u64>() {
            Ok(ms) if ms <= SPEECH_PACE_MAX_MS => {
                SPEECH_PACE.store(ms, std::sync::atomic::Ordering::SeqCst);
                ("202 Accepted", json!({"speech_pace_ms": ms}).to_string())
            }
            _ => (
                "400 Bad Request",
                json!({"why": "not a whole number of ms up to 5000"}).to_string(),
            ),
        });
    }
    // Spec 1049 AC-8: a new reply on a seeded thread while the app runs (`google::add_reply`),
    // seen at the app's next pull. 202 with how many accounts' seeds took it; 404 when none did.
    if let Some(thread) = line
        .strip_prefix("POST /rig/google/reply/")
        .and_then(|rest| rest.split(' ').next())
        .filter(|t| !t.is_empty())
    {
        let accounts = google::add_reply(thread);
        let status = if accounts > 0 {
            "202 Accepted"
        } else {
            "404 Not Found"
        };
        return Some((
            status,
            json!({"thread": thread, "accounts": accounts}).to_string(),
        ));
    }
    // Spec 1291 AC-27: a seeded event moved to a time, in seconds since 1970, while the app
    // runs (`google::move_event`), seen at the app's next sync. 202 with how many accounts' seeds
    // took it; 404 when none did.
    if let Some((event, start)) = line
        .strip_prefix("POST /rig/google/event/")
        .and_then(|rest| rest.split(' ').next()?.split_once('/'))
        .and_then(|(event, start)| Some((event, start.parse().ok()?)))
    {
        let accounts = google::move_event(event, start);
        let status = if accounts > 0 {
            "202 Accepted"
        } else {
            "404 Not Found"
        };
        return Some((
            status,
            json!({"event": event, "start": start, "accounts": accounts}).to_string(),
        ));
    }
    if let Some(what) = line
        .strip_prefix("POST /rig/hold/")
        .and_then(|rest| rest.split(' ').next())
        .filter(|what| ["searches", "answers", "off"].contains(what))
    {
        let mut held = true;
        match what {
            "searches" => held = google::hold_searches(),
            "answers" => HOLD_ANSWERS.store(true, std::sync::atomic::Ordering::SeqCst),
            _ => {
                HOLD_ANSWERS.store(false, std::sync::atomic::Ordering::SeqCst);
                google::release_searches();
            }
        }
        let status = if held { "202 Accepted" } else { "409 Conflict" };
        return Some((status, json!({"hold": held.then_some(what)}).to_string()));
    }
    // Issue #1138: someone at GitHub opens a closed issue again (`github::reopen`), seen at the
    // app's next pull. 202 when the stand-in's seed held it closed; 404 otherwise.
    if let Some(issue) = line
        .strip_prefix("POST /rig/github/reopen/")
        .and_then(|rest| rest.split(' ').next())
        .and_then(|path| path.rsplit_once('/'))
        .filter(|(repo, number)| repo.contains('/') && number.parse::<u64>().is_ok())
        .map(|(repo, number)| format!("{repo}#{number}"))
    {
        let status = if github::reopen(&issue) {
            "202 Accepted"
        } else {
            "404 Not Found"
        };
        return Some((status, json!({"reopened": issue}).to_string()));
    }
    let sent = if line.starts_with("POST /rig/bubble-click ") {
        Some("click")
    } else if line.starts_with("POST /rig/shortcut ") {
        Some("shortcut")
    } else {
        None
    };
    if let Some(sent) = sent {
        let Some(app) = app else {
            return Some((
                "503 Service Unavailable",
                json!({"why": "no app yet"}).to_string(),
            ));
        };
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            if sent == "click" {
                crate::native_bubble::mac::rig_click(&app)
            } else {
                crate::runtime::rig_shortcut(&app)
            }
        });
        return Some(("202 Accepted", json!({"sent": sent}).to_string()));
    }
    if let Some(ms) = line
        .strip_prefix("POST /rig/clock-ahead/")
        .and_then(|rest| rest.split(' ').next())
    {
        return Some(match ms.parse::<u64>().ok().filter(|&ms| ms <= 86_400_000) {
            Some(ms) => {
                crate::runtime::RIG_CLOCK_AHEAD.store(ms, std::sync::atomic::Ordering::Relaxed);
                ("200 OK", json!({"ahead": ms}).to_string())
            }
            None => (
                "400 Bad Request",
                json!({"error": "the time ahead is not a whole number of milliseconds up to a day"})
                    .to_string(),
            ),
        });
    }
    if line.starts_with("GET /rig/panel-log ") {
        return Some(("200 OK", panel_notes().to_string()));
    }
    if line.starts_with("GET /rig/panel-selection ") {
        return Some(
            match app.and_then(|_| crate::quick_panel::mac::rig_selection()) {
                Some(selected) => (
                    "200 OK",
                    json!({"open": true, "selected": selected}).to_string(),
                ),
                None => ("409 Conflict", json!({"open": false}).to_string()),
            },
        );
    }
    if let Some(names) = line
        .strip_prefix("POST /rig/key/")
        .and_then(|rest| rest.split(' ').next())
    {
        return Some(match rig_keys(names) {
            Err(why) => ("400 Bad Request", json!({"error": why}).to_string()),
            Ok(keys) => match app.filter(|_| crate::quick_panel::mac::is_open()) {
                Some(app) => {
                    let app = app.clone();
                    tauri::async_runtime::spawn(async move {
                        for key in keys {
                            crate::quick_panel::mac::key(&app, key);
                        }
                    });
                    (
                        "202 Accepted",
                        json!({"keys": names.split(',').collect::<Vec<_>>(), "delivered": true})
                            .to_string(),
                    )
                }
                None => (
                    "409 Conflict",
                    json!({"keys": names.split(',').collect::<Vec<_>>(), "delivered": false, "why": "no panel"})
                        .to_string(),
                ),
            },
        });
    }
    let kind = line
        .strip_prefix("POST /rig/panel/")?
        .split(' ')
        .next()?
        .parse::<u8>();
    let body = request.split_once("\r\n\r\n").map_or("", |(_, b)| b);
    Some(match kind {
        Err(_) => (
            "400 Bad Request",
            json!({"error": "the kind is not a byte"}).to_string(),
        ),
        Ok(kind) => match crate::quick_panel::decode(kind, on_the_box_now(kind, body).as_bytes()) {
            Err(why) => (
                "400 Bad Request",
                json!({"error": why.to_string()}).to_string(),
            ),
            Ok(event) => match app.filter(|_| crate::quick_panel::mac::is_open()) {
                Some(app) => {
                    let answer = json!({"event": event, "delivered": true}).to_string();
                    let app = app.clone();
                    tauri::async_runtime::spawn(async move {
                        crate::quick_panel::mac::deliver(&app, event);
                    });
                    ("202 Accepted", answer)
                }
                None => (
                    "409 Conflict",
                    json!({"event": event, "delivered": false, "why": "no panel"}).to_string(),
                ),
            },
        },
    })
}

/// An event of the ask box (an edit, ↵) with what Swift adds to it, the text it was made on, when
/// the test did not say: the box as it is now.
fn on_the_box_now(kind: u8, body: &str) -> String {
    let edit = kind == crate::quick_panel::kind::ASK_EDITED;
    if !edit && kind != crate::quick_panel::kind::ASK_SUBMIT {
        return body.to_owned();
    }
    let Ok(serde_json::Value::Object(mut fields)) = serde_json::from_str(body) else {
        return body.to_owned();
    };
    let (rev, seen) = crate::quick_panel::mac::ask_at();
    fields.entry("rev").or_insert(rev.into());
    if edit {
        fields.entry("n").or_insert(seen.into());
    }
    serde_json::Value::Object(fields).to_string()
}

/// The keys of `POST /rig/key/<names>`, in order: `up`, `down`, `return`, `cmd-return`,
/// `shift-return`, `cmd-z`, `cmd-up` and `cmd-1` to `cmd-3`, the panel keys of spec 1049 5.4 (Esc
/// is the runtime's, not the panel's). The reason when a name is none of them, or none is given.
fn rig_keys(names: &str) -> Result<Vec<hyperme_platform::card_keys::CardKey>, String> {
    use hyperme_platform::card_keys::CardKey;
    names
        .split(',')
        .map(|name| {
            Ok(match name {
                "up" => CardKey::Up,
                "down" => CardKey::Down,
                "return" => CardKey::Return,
                "cmd-return" => CardKey::CmdReturn,
                "shift-return" => CardKey::ShiftReturn,
                "cmd-z" => CardKey::CmdZ,
                "cmd-up" => CardKey::CmdUp,
                "cmd-1" => CardKey::CmdDigit(1),
                "cmd-2" => CardKey::CmdDigit(2),
                "cmd-3" => CardKey::CmdDigit(3),
                _ => return Err(format!("{name:?} is no panel key")),
            })
        })
        .collect()
}

/// Whether the end-to-end driver's plugins are registered (slice 7): only under a scenario
/// [`begin`] accepted, which it accepts only on a hosted runner. Their WebDriver server runs any
/// script in any page, so a rig build without a scenario must not have it (review of PR 934).
pub fn driver_on() -> bool {
    scenario().is_some()
}

/// Whether `var` and `user` are a GitHub-hosted macOS runner's (AC-27): `GITHUB_ACTIONS=true`,
/// `RUNNER_ENVIRONMENT=github-hosted`, as the spec says; and, as `rig/probe/guard.sh` checks, a
/// macOS runner image and the login user `runner`, read from the system rather than the
/// environment, so exporting two variables on a person's Mac is not enough.
pub fn on_hosted_runner(var: impl Fn(&str) -> Option<String>, user: &str) -> bool {
    var("GITHUB_ACTIONS").as_deref() == Some("true")
        && var("RUNNER_ENVIRONMENT").as_deref() == Some("github-hosted")
        && var("ImageOS").is_some_and(|image| image.starts_with("macos"))
        && user == "runner"
}

/// Whether this process is on one, asked now; and on a virtual Mac, as all of them are
/// (`VirtualMac2,1` in docs/results), which no variable and no user name can make of a real one.
pub(crate) fn on_this_hosted_runner() -> bool {
    may_open_real(&hardware(), |name| std::env::var(name).ok(), &login_user())
}

/// The same for a Mac whose `hw.model` is `model`.
fn may_open_real(model: &str, var: impl Fn(&str) -> Option<String>, user: &str) -> bool {
    model.starts_with("VirtualMac") && on_hosted_runner(var, user)
}

/// This Mac's model, from the system; empty when it does not say.
fn hardware() -> String {
    #[cfg(test)]
    if let Some(model) = forced::model() {
        return model.to_owned();
    }
    hyperme_core::tools::command(hyperme_core::tools::Tool::Sysctl)
        .args(["-n", "hw.model"])
        .output()
        .ok()
        .filter(|out| out.status.success())
        .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_owned())
        .unwrap_or_default()
}

/// The login user, from the system (`id -un`), not from `USER`.
fn login_user() -> String {
    hyperme_core::tools::command(hyperme_core::tools::Tool::Id)
        .arg("-un")
        .output()
        .ok()
        .filter(|out| out.status.success())
        .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_owned())
        .unwrap_or_default()
}

/// Refuses a scenario folder that is, is inside, or holds one of `real` (AC-26): the installed
/// app's and the dev app's data and log folders (`install::real_folders`).
pub fn check_folders(scenario: &Scenario, real: &[PathBuf]) -> Result<(), String> {
    for (what, folder) in [
        ("data_dir", &scenario.data_dir),
        ("logs_dir", &scenario.logs_dir),
    ] {
        crate::install::apart_from(folder, real).map_err(|why| format!("{what} {why}"))?;
    }
    Ok(())
}

/// Reads and checks the scenario at `path` (AC-26, AC-27). The runner is checked first, so off
/// a hosted runner the file is not even read.
pub fn load(
    path: &Path,
    var: impl Fn(&str) -> Option<String>,
    user: &str,
    home: &Path,
) -> Result<Scenario, String> {
    if !on_hosted_runner(var, user) {
        return Err(format!(
            "a rig build runs a scenario only on a GitHub-hosted macOS runner (GITHUB_ACTIONS=true, \
             RUNNER_ENVIRONMENT=github-hosted, ImageOS macos*, user runner); this machine is not \
             one, so it starts nothing ({ENV} is set)"
        ));
    }
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("cannot read the scenario {}: {e}", path.display()))?;
    let scenario: Scenario =
        toml::from_str(&text).map_err(|e| format!("the scenario {}: {e}", path.display()))?;
    check_folders(&scenario, &crate::install::real_folders(home))?;
    if scenario.real_streams && !scenario.meeting_phrases.is_empty() {
        return Err("meeting_phrases stand for made-up sound, not for real_streams".to_owned());
    }
    Ok(scenario)
}

/// Called first thing in `main`: with `HYPERME_RIG` set, accepts the scenario and starts its
/// stand-ins, or stops the process with a message and exit status 2 before anything starts.
pub fn begin() {
    let Some(path) = std::env::var_os(ENV) else {
        return;
    };
    let home = crate::install::home().unwrap_or_else(std::env::temp_dir);
    let started = load(
        Path::new(&path),
        |name| std::env::var(name).ok(),
        &login_user(),
        &home,
    )
    .and_then(|scenario| {
        note_run(&scenario.logs_dir, "start");
        prepare(&scenario)?;
        Ok(scenario)
    });
    match started {
        Ok(scenario) => {
            let _ = SCENARIO.set(scenario);
            if let Some(idle) = sheet_idle_from(std::env::var(SHEET_IDLE_ENV).ok().as_deref()) {
                let _ = SHEET_IDLE.set(idle);
            }
        }
        Err(why) => {
            eprintln!("REFUSED: HyperMe rig: {why}");
            std::process::exit(REFUSED_EXIT);
        }
    }
}

/// Called in `RunEvent::Exit`, on the main thread: the scenario's `exit_ms`.
pub fn hold_exit() {
    if let Some(scenario) = scenario() {
        std::thread::sleep(Duration::from_millis(scenario.exit_ms));
    }
}

/// #1465 AC-1, AC-2: adds `<what> <pid>` to `runs.txt` in the scenario's log folder: `start`
/// before a copy opens any other file of the run, `exit` once `RunEvent::Exit` has done its work.
/// The order of the lines says whether a copy ended by its normal way before the next one began,
/// and how many began.
fn note_run(logs: &Path, what: &str) {
    use std::io::Write;
    let _ = std::fs::create_dir_all(logs);
    let runs = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(logs.join("runs.txt"));
    if let Ok(mut runs) = runs {
        let _ = runs.write_all(format!("{what} {}\n", std::process::id()).as_bytes());
    }
}

/// Called last in `RunEvent::Exit`: this copy's `exit` line, under a scenario only.
pub fn note_exit() {
    if let Some(scenario) = scenario() {
        note_run(&scenario.logs_dir, "exit");
    }
}

/// Makes the scenario's folders, binds the stand-ins' ports and starts them, and writes the
/// providers into a new `config.toml`. A config already there (a restart within one run) keeps
/// its text, and the stand-ins take the ports it names, so a setting changed before the restart
/// stays.
fn prepare(scenario: &Scenario) -> Result<(), String> {
    for dir in [&scenario.data_dir, &scenario.logs_dir] {
        std::fs::create_dir_all(dir).map_err(|e| format!("cannot make {}: {e}", dir.display()))?;
    }
    let config = scenario.data_dir.join("config.toml");
    // A config already there is one this rig wrote, still sending every role and task to the
    // stand-ins; any other could send the scenario's dictations to a real provider (review 1 of
    // PR 932), so it is refused.
    let (speech_port, cleanup_port) = if config.exists() {
        ports_in(&config).ok_or_else(|| {
            format!(
                "{} does not send speech, cleanup and every task to the rig's stand-ins",
                config.display()
            )
        })?
    } else {
        (0, 0)
    };
    let speech = bind(speech_port)?;
    let cleanup = bind(cleanup_port)?;
    // Spec 1037 AC-10: a provider a test added on a loopback port of its own (a Commands host
    // that is not cleanup's) is served by the cleanup stand-in there too.
    let others = if config.exists() {
        other_ports(&config, [speech_port, cleanup_port])
            .into_iter()
            .map(bind)
            .collect::<Result<Vec<_>, _>>()?
    } else if scenario.cleanup.too_long.is_some() {
        vec![bind(0)?]
    } else {
        Vec::new()
    };
    // Spec 975 (R-11, R-13, R-15): the stand-in Google connector on fresh ports, before the
    // connector layer starts; refused if it cannot start; the keychain filled at each start.
    if let Some(g) = &scenario.google {
        google::begin(g, &scenario.data_dir)?;
    }
    // Spec 1049 AC-8: the stand-in GitHub issues server, likewise.
    if let Some(g) = &scenario.github {
        github::begin(g, &scenario.data_dir)?;
    }
    if !config.exists() {
        let mut text = config_text_with(
            port_of(&speech)?,
            port_of(&cleanup)?,
            scenario.speech.protocol,
        )?;
        if scenario.cleanup.fallback.is_some() {
            text = hyperme_core::config::set_fallback(
                &text,
                hyperme_core::config::Role::Cleanup,
                Some((CLEANUP, SPARE)),
            )
            .map_err(|e| e.to_string())?;
        }
        for other in &others {
            text += &other_service(port_of(other)?);
        }
        if let Some(g) = &scenario.google {
            text = google::with_accounts(&text, g)?;
        }
        if let Some(g) = &scenario.github {
            text = github::with_account(&text, g)?;
        }
        text = hyper_hidden(&text, scenario.hide_hyper)?;
        text = day_started(&text, scenario.day_start.as_deref())?;
        text = length_limited(&text, scenario)?;
        // The first start only: a restart keeps the store as the run left it.
        seed_tasks(&scenario.data_dir, &text, &scenario.tasks)?;
        std::fs::write(&config, text)
            .map_err(|e| format!("cannot write {}: {e}", config.display()))?;
    }
    stand_ins::start(speech, cleanup, others, scenario.clone());
    Ok(())
}

/// Issue #1618: the second service in the first config. No task uses it until a test chooses it.
fn other_service(port: u16) -> String {
    format!(
        r#"
[providers.{OTHER}]
name = "Rig other"
protocol = "openai-chat"
endpoint = "http://127.0.0.1:{port}/v1"
roles = ["tasks"]
key_required = false

[[providers.{OTHER}.models]]
id = "{OTHER}"
tools = true
"#
    )
}

/// Spec 1049 AC-10b: the first config with "Show while idle" off when the scenario hides Hyper;
/// otherwise as it is.
fn hyper_hidden(text: &str, hide: bool) -> Result<String, String> {
    if !hide {
        return Ok(text.to_owned());
    }
    hyperme_core::config::set_value(text, "dictation", "show_while_idle", "false")
        .map_err(|e| e.to_string())
}

/// Spec 1049 AC-7: the first config with the scenario's day start, when it names one; otherwise
/// as it is.
fn day_started(text: &str, day_start: Option<&str>) -> Result<String, String> {
    let Some(at) = day_start else {
        return Ok(text.to_owned());
    };
    hyperme_core::config::set_value(text, "tasks", "day_start", &format!("\"{at}\""))
        .map_err(|e| e.to_string())
}

/// #1233: the first config with the scenario's maximum length, or with the lines of 0.3.2.
fn length_limited(text: &str, scenario: &Scenario) -> Result<String, String> {
    if scenario.old_max_length {
        return hyperme_core::config::with_old_max_length(text)
            .ok_or_else(|| "the config has no maximum length to write as 0.3.2 did".to_owned());
    }
    let Some(seconds) = scenario.max_length_s else {
        return Ok(text.to_owned());
    };
    hyperme_core::config::set_value(text, "dictation", "max_length_s", &seconds.to_string())
        .map_err(|e| e.to_string())
}

/// The loopback ports a config's rig providers (named `rig-…`, as a test names the ones it adds)
/// name other than `taken` (the speech and cleanup stand-ins'), each once (spec 1037 AC-10). A
/// catalogue provider on loopback, such as a local model server, is never bound.
fn other_ports(config: &Path, taken: [u16; 2]) -> Vec<u16> {
    let Ok(text) = std::fs::read_to_string(config) else {
        return Vec::new();
    };
    let Ok(config) = hyperme_core::config::Config::parse(&text, config) else {
        return Vec::new();
    };
    let mut ports: Vec<u16> = config
        .providers
        .iter()
        .filter(|(name, _)| name.starts_with("rig-"))
        .filter_map(|(_, p)| {
            p.endpoint
                .strip_prefix("http://127.0.0.1:")?
                .split('/')
                .next()?
                .parse()
                .ok()
        })
        .filter(|port| !taken.contains(port))
        .collect();
    ports.sort_unstable();
    ports.dedup();
    ports
}

fn bind(port: u16) -> Result<std::net::TcpListener, String> {
    std::net::TcpListener::bind(("127.0.0.1", port))
        .map_err(|e| format!("cannot listen on 127.0.0.1:{port}: {e}"))
}

fn port_of(listener: &std::net::TcpListener) -> Result<u16, String> {
    listener
        .local_addr()
        .map(|a| a.port())
        .map_err(|e| e.to_string())
}

/// The ports of the two stand-ins in a config the rig wrote, or `None` when the config does not
/// choose them for speech, cleanup and every task, all on loopback.
fn ports_in(config: &Path) -> Option<(u16, u16)> {
    use hyperme_core::config::Task;
    let text = std::fs::read_to_string(config).ok()?;
    let config = hyperme_core::config::Config::parse(&text, config).ok()?;
    let loopback = |endpoint: &str| {
        endpoint.is_empty()
            || endpoint.starts_with("http://127.0.0.1:")
            || endpoint.starts_with("ws://127.0.0.1:")
    };
    // No fallback either: a fallback is another provider, reached when the stand-in fails. The
    // one exception is the rig's own, the stand-in's spare model (issue #1036).
    let own = |f: &hyperme_core::config::FallbackChoice| f.provider == CLEANUP && f.model == SPARE;
    let chosen = config.speech.provider == SPEECH
        && config.speech.fallback.is_none()
        && config.cleanup.fallback.as_ref().is_none_or(own)
        && loopback(&config.speech.endpoint)
        && config.cleanup.provider == CLEANUP
        && loopback(&config.cleanup.endpoint)
        && Task::ALL.iter().all(|&task| {
            let task = config.task(task);
            task.provider == CLEANUP && loopback(&task.endpoint) && !task.endpoint.is_empty()
        });
    if !chosen {
        return None;
    }
    let port = |name: &str| -> Option<u16> {
        let endpoint = &config.provider(name)?.endpoint;
        let after = endpoint
            .strip_prefix("ws://127.0.0.1:")
            .or_else(|| endpoint.strip_prefix("http://127.0.0.1:"))?;
        after.split('/').next()?.parse().ok()
    };
    Some((port(SPEECH)?, port(CLEANUP)?))
}

/// The scenario's first `config.toml`: the app's default config with two providers added on the
/// stand-ins, neither needing a key, and chosen as Settings would choose them, for speech,
/// cleanup and every task.
#[cfg(test)]
pub fn config_text(speech_port: u16, cleanup_port: u16) -> Result<String, String> {
    config_text_with(speech_port, cleanup_port, SpeechProtocol::Speechmatics)
}

/// [`config_text`], with the speech stand-in reached over `protocol` (#1043, AC-6).
pub fn config_text_with(
    speech_port: u16,
    cleanup_port: u16,
    protocol: SpeechProtocol,
) -> Result<String, String> {
    use hyperme_core::config::{self as edit, DEFAULT_CONFIG, Role, Task};
    let (speech_protocol, speech_path) = match protocol {
        SpeechProtocol::Speechmatics => ("speechmatics-rt", "v2"),
        SpeechProtocol::Assemblyai => ("assemblyai-rt", "v3/ws"),
    };
    let providers = format!(
        r#"
# Added by a rig build (spec 671, R-27): speech and cleanup on loopback stand-ins that answer
# with the scenario's words. No key, no network.
[providers.{SPEECH}]
name = "Rig speech"
protocol = "{speech_protocol}"
endpoint = "ws://127.0.0.1:{speech_port}/{speech_path}"
roles = ["speech"]
key_required = false

[[providers.{SPEECH}.models]]
id = "rig"

[providers.{CLEANUP}]
name = "Rig cleanup"
protocol = "openai-chat"
endpoint = "http://127.0.0.1:{cleanup_port}/v1"
roles = ["cleanup", "tasks"]
key_required = false

[[providers.{CLEANUP}.models]]
id = "rig"
tools = true

[[providers.{CLEANUP}.models]]
id = "rig-commands"
tools = true

[[providers.{CLEANUP}.models]]
id = "rig-chat"
tools = true

[[providers.{CLEANUP}.models]]
id = "rig-email"
tools = true

[[providers.{CLEANUP}.models]]
id = "{SPARE}"
tools = true
"#
    );
    let text = format!("{DEFAULT_CONFIG}{providers}");
    let text =
        edit::choose_provider(&text, Role::Speech, SPEECH, "rig").map_err(|e| e.to_string())?;
    let mut text =
        edit::choose_provider(&text, Role::Cleanup, CLEANUP, "rig").map_err(|e| e.to_string())?;
    // Each task on a model id of its own, so the cleanup stand-in tells the requests apart
    // (spec 975 R-8a).
    for task in Task::ALL {
        text = edit::choose_task_model(&text, task, CLEANUP, &task_model(task), None)
            .map_err(|e| e.to_string())?;
    }
    Ok(text)
}

/// The model id the rig's first config gives `task` (spec 975 R-8a): `rig-commands`,
/// `rig-chat`, `rig-email`; cleanup's is `rig`.
pub fn task_model(task: hyperme_core::config::Task) -> String {
    format!("rig-{}", task.key())
}

/// The loopback stand-ins for speech and cleanup.
mod stand_ins {
    use futures_util::{SinkExt, StreamExt};
    use serde_json::{Value, json};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::{TcpListener, TcpStream};
    use tokio_tungstenite::tungstenite::Message;
    use tokio_tungstenite::tungstenite::protocol::WebSocketConfig;

    use super::Scenario;

    /// What a speech session reads from its socket at a time (#1511): less than one message of
    /// audio, so that a paced session takes the sound in small steps. By default it is 128 KB,
    /// 2.7 s of sound, and a slow session would look stalled between two reads.
    const SPEECH_READ_BYTES: usize = 4096;

    /// `tcp`, of a session that opens while a pace is set (#1511), with its receive buffer set to the
    /// size it already has. It looks like nothing, but without it a paced session looks stalled:
    /// measured on a Mac on 25 December 2026, one send then waited 10 s, also with a size from 64 to
    /// 256 KB set before the connection opened, and with it 5.5 s at most (the table is in pull
    /// request 1540; why is not known). A socket's options are its copies' too, so a copy sets it.
    fn paced(tcp: TcpStream) -> std::io::Result<TcpStream> {
        let tcp = tcp.into_std()?;
        let copy = tokio::net::TcpSocket::from_std_stream(tcp.try_clone()?);
        copy.set_recv_buffer_size(copy.recv_buffer_size()?)?;
        TcpStream::from_std(tcp)
    }

    /// Serves both stand-ins on the app's async runtime, for as long as the process lives.
    pub fn start(
        speech: std::net::TcpListener,
        cleanup: std::net::TcpListener,
        others: Vec<std::net::TcpListener>,
        scenario: Scenario,
    ) {
        tauri::async_runtime::spawn(async move {
            let (Some(speech), Some(cleanup)) = (listener(speech), listener(cleanup)) else {
                tracing::warn!("rig: the stand-ins could not start");
                return;
            };
            for other in others {
                let Some(other) = listener(other) else {
                    tracing::warn!("rig: a stand-in port could not start");
                    continue;
                };
                tokio::spawn(serve_cleanup(other, scenario.cleanup.clone()));
            }
            tokio::join!(
                serve_speech(speech, scenario.speech.clone(), &super::SPEECH_FAULT),
                serve_cleanup(cleanup, scenario.cleanup.clone())
            );
        });
    }

    fn listener(listener: std::net::TcpListener) -> Option<TcpListener> {
        listener.set_nonblocking(true).ok()?;
        TcpListener::from_std(listener).ok()
    }

    /// Speechmatics' real-time protocol, as far as the app's client uses it: `RecognitionStarted`
    /// for `StartRecognition`; for `ForceEndOfUtterance`, after the scenario's delay, its
    /// transcript as one forced `AddTranscript`, or, while `fault` is on (spec 1049 AC-7), an
    /// `Error`; `EndOfTranscript` for `EndOfStream`. A session on `/v3/ws` gets AssemblyAI's
    /// instead ([`assemblyai_session`]), which `fault` leaves alone. The transcripts answered are
    /// counted here, for [`Spoken`].
    // The handshake callback's error type is tungstenite's, large by design.
    #[allow(clippy::result_large_err)]
    pub async fn serve_speech(
        listener: TcpListener,
        speech: super::Speech,
        fault: &'static std::sync::atomic::AtomicBool,
    ) {
        let spoken = std::sync::Arc::new(Spoken::default());
        while let Ok((tcp, _)) = listener.accept().await {
            let speech = speech.clone();
            let spoken = std::sync::Arc::clone(&spoken);
            tokio::spawn(async move {
                let tcp = if super::SPEECH_PACE.load(std::sync::atomic::Ordering::SeqCst) > 0 {
                    let Ok(tcp) = paced(tcp) else {
                        return;
                    };
                    tcp
                } else {
                    tcp
                };
                let mut uri = String::new();
                let accepted = tokio_tungstenite::accept_hdr_async_with_config(
                    tcp,
                    |request: &tokio_tungstenite::tungstenite::handshake::server::Request,
                     response| {
                        uri = request.uri().to_string();
                        Ok(response)
                    },
                    Some(WebSocketConfig::default().read_buffer_size(SPEECH_READ_BYTES)),
                )
                .await;
                let Ok(mut socket) = accepted else {
                    return;
                };
                if uri.starts_with("/v3/ws") {
                    assemblyai_session(socket, &uri, &speech, &spoken).await;
                    return;
                }
                while let Some(Ok(message)) = socket.next().await {
                    let Message::Text(text) = message else {
                        // #1481: audio, and the stall is on: nothing more is read until it is off.
                        while super::SPEECH_STALL.load(std::sync::atomic::Ordering::SeqCst) {
                            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
                        }
                        // #1511: a rest after each message of audio, while a pace is set.
                        let pace = super::SPEECH_PACE.load(std::sync::atomic::Ordering::SeqCst);
                        if pace > 0 {
                            tokio::time::sleep(std::time::Duration::from_millis(pace)).await;
                        }
                        continue;
                    };
                    let Ok(got) = serde_json::from_str::<Value>(text.as_str()) else {
                        continue;
                    };
                    for reply in speech_replies(&got, &speech, fault, &spoken).await {
                        if socket.send(Message::text(reply.to_string())).await.is_err() {
                            return;
                        }
                    }
                }
            });
        }
    }

    /// How many transcripts one speech stand-in answered (spec 1049 AC-7): the Nth answered is
    /// the scenario's Nth of `transcripts`, then `transcript`.
    #[derive(Debug, Default)]
    pub struct Spoken(std::sync::atomic::AtomicUsize);

    impl Spoken {
        /// The next transcript to answer, counted as answered.
        fn next(&self, speech: &super::Speech) -> String {
            let n = self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            speech
                .transcripts
                .get(n)
                .unwrap_or(&speech.transcript)
                .clone()
        }
    }

    /// The `transcription_config` of each `StartRecognition` the speech stand-in got, in order
    /// (issue 1021, AC-5), for `GET /rig/speech-starts`.
    static SPEECH_STARTS: std::sync::Mutex<Vec<Value>> = std::sync::Mutex::new(Vec::new());

    /// AssemblyAI's v3 streaming protocol, as far as the app's client uses it (#1043, AC-6):
    /// `Begin` naming the model the query asked for; for `ForceEndpoint`, after the scenario's
    /// delay, its transcript as one ended, formatted `Turn`; `Termination` for `Terminate`, then
    /// the close. The query's settings go to `/rig/speech-starts`, the key terms as a list.
    async fn assemblyai_session(
        mut socket: tokio_tungstenite::WebSocketStream<TcpStream>,
        uri: &str,
        speech: &super::Speech,
        spoken: &Spoken,
    ) {
        let pairs: Vec<(String, String)> = url::Url::parse(&format!("ws://rig{uri}"))
            .map(|url| url.query_pairs().into_owned().collect())
            .unwrap_or_default();
        let mut start = serde_json::Map::new();
        start.insert("protocol".into(), json!("assemblyai"));
        for (key, value) in &pairs {
            let value = match key.as_str() {
                "keyterms_prompt" => serde_json::from_str(value).unwrap_or(json!(value)),
                _ => json!(value),
            };
            start.insert(key.clone(), value);
        }
        SPEECH_STARTS
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .push(Value::Object(start));
        let model = pairs
            .iter()
            .find(|(k, _)| k == "speech_model")
            .map_or("", |(_, v)| v.as_str());
        let begin = json!({"type": "Begin", "id": "rig", "configuration": {"model": model}});
        if socket.send(Message::text(begin.to_string())).await.is_err() {
            return;
        }
        while let Some(Ok(message)) = socket.next().await {
            let Message::Text(text) = message else {
                continue;
            };
            let Ok(got) = serde_json::from_str::<Value>(text.as_str()) else {
                continue;
            };
            let replies = match got["type"].as_str() {
                Some("ForceEndpoint") => {
                    tokio::time::sleep(std::time::Duration::from_millis(speech.delay_ms)).await;
                    vec![json!({"type": "Turn", "turn_order": 0, "end_of_turn": true,
                        "turn_is_formatted": true, "transcript": spoken.next(speech),
                        "language_code": "en"})]
                }
                Some("Terminate") => vec![json!({"type": "Termination"})],
                _ => Vec::new(),
            };
            let ends = got["type"] == "Terminate";
            for reply in replies {
                if socket.send(Message::text(reply.to_string())).await.is_err() {
                    return;
                }
            }
            if ends {
                let _ = socket.close(None).await;
                return;
            }
        }
    }

    async fn speech_replies(
        got: &Value,
        speech: &super::Speech,
        fault: &std::sync::atomic::AtomicBool,
        spoken: &Spoken,
    ) -> Vec<Value> {
        match got["message"].as_str() {
            Some("StartRecognition") => {
                SPEECH_STARTS
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .push(got["transcription_config"].clone());
                vec![json!({"message": "RecognitionStarted", "id": "rig"})]
            }
            Some("ForceEndOfUtterance") => {
                tokio::time::sleep(std::time::Duration::from_millis(speech.delay_ms)).await;
                // #1486: until the test lets the words come.
                if super::SPEECH_HOLD.load(std::sync::atomic::Ordering::SeqCst) {
                    super::SPEECH_HELD.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    while super::SPEECH_HOLD.load(std::sync::atomic::Ordering::SeqCst) {
                        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
                    }
                    super::SPEECH_HELD.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
                }
                if fault.load(std::sync::atomic::Ordering::SeqCst) {
                    return vec![json!({"message": "Error", "type": "internal_error",
                        "reason": "the rig's speech fault is on"})];
                }
                let words: Vec<Value> = spoken
                    .next(speech)
                    .split_whitespace()
                    .map(|w| json!({"type": "word", "alternatives": [{"content": w, "language": "en"}]}))
                    .collect();
                vec![
                    json!({"message": "AddTranscript", "forced": true, "results": words}),
                    json!({"message": "EndOfUtterance", "forced": true}),
                ]
            }
            Some("EndOfStream") => vec![json!({"message": "EndOfTranscript"})],
            _ => Vec::new(),
        }
    }

    /// The requests the cleanup stand-in answered, by the model each named (spec 975 R-8a).
    static REQUESTS: std::sync::Mutex<std::collections::BTreeMap<String, u64>> =
        std::sync::Mutex::new(std::collections::BTreeMap::new());

    /// The body of every completion request, by the port that received it and then the model
    /// it named (spec 1037 AC-10: which host a command's words reached, and as which model).
    #[allow(clippy::type_complexity)]
    static SAID: std::sync::Mutex<
        std::collections::BTreeMap<u16, std::collections::BTreeMap<String, Vec<String>>>,
    > = std::sync::Mutex::new(std::collections::BTreeMap::new());

    /// Every model request and model list in the order they came, with the port that received
    /// each (spec 1037, R-9): `models` for `GET /v1/models` (a warm-up), else the model named.
    static HITS: std::sync::Mutex<Vec<(u16, String)>> = std::sync::Mutex::new(Vec::new());

    /// The last system message each model was sent (#971).
    static SYSTEMS: std::sync::Mutex<std::collections::BTreeMap<String, String>> =
        std::sync::Mutex::new(std::collections::BTreeMap::new());

    /// An OpenAI-compatible chat completions endpoint that answers every request with the
    /// scenario's words ([`super::Cleanup::answer_for`]), streamed when asked, counts each by the
    /// model it names and keeps the last system message of each (`GET /rig/system`, #971); `GET /v1/models` lists the
    /// four models (`rig` and one per task). `GET /rig/keychain-calls` answers how many times
    /// this process called the real Keychain, for `scripts/rig-sealed.sh` (AC-26); `GET
    /// /rig/requests` the counts by model (spec 975 R-8a); `GET /rig/hits` every model request and
    /// warm-up in order, by port (spec 1037, R-9); `GET /rig/marks` the mark's state
    /// (R-16); `GET /rig/drafts` the drafts each scenario account's seed holds (AC-28); `GET
    /// /rig/speech-starts` the speech sessions' settings (issue 1021, AC-5); `GET /rig/opened` the
    /// addresses the app would have opened, and `GET /rig/github` the issues the stand-in GitHub
    /// server closed (spec 1049 AC-8).
    pub async fn serve_cleanup(listener: TcpListener, cleanup: super::Cleanup) {
        let port = listener.local_addr().map_or(0, |a| a.port());
        while let Ok((tcp, _)) = listener.accept().await {
            let cleanup = cleanup.clone();
            tokio::spawn(async move {
                let _ = answer(tcp, &cleanup, port).await;
            });
        }
    }

    async fn answer(
        mut tcp: TcpStream,
        cleanup: &super::Cleanup,
        port: u16,
    ) -> std::io::Result<()> {
        let request = read_request(&mut tcp).await?;
        if request.starts_with("GET /rig/marks ") {
            let response = match super::marks(super::APP.get()) {
                Some(marks) => {
                    let body = marks.to_string();
                    format!(
                        "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                        body.len()
                    )
                }
                None => "HTTP/1.1 503 Service Unavailable\r\ncontent-length: 0\r\nconnection: close\r\n\r\n"
                    .to_owned(),
            };
            tcp.write_all(response.as_bytes()).await?;
            return tcp.shutdown().await;
        }
        if let Some((status, body)) = super::panel_request(&request, super::APP.get()) {
            let response = format!(
                "HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                body.len()
            );
            tcp.write_all(response.as_bytes()).await?;
            return tcp.shutdown().await;
        }
        let (content_type, body) = if request.starts_with("GET /rig/keychain-calls ") {
            (
                "text/plain",
                hyperme_platform::keychain::keychain_calls().to_string(),
            )
        } else if request.starts_with("GET /rig/drafts ") {
            let labels: Vec<&str> = super::scenario()
                .and_then(|s| s.google.as_ref())
                .map(|g| g.accounts.iter().map(|a| a.label.as_str()).collect())
                .unwrap_or_default();
            (
                "application/json",
                super::google::drafts(&labels).to_string(),
            )
        } else if request.starts_with("GET /rig/opened ") {
            ("application/json", super::opened().to_string())
        } else if request.starts_with("GET /rig/github ") {
            ("application/json", super::github::closed().to_string())
        } else if request.starts_with("GET /rig/speech-starts ") {
            let starts = SPEECH_STARTS
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .clone();
            ("application/json", json!(starts).to_string())
        } else if request.starts_with("GET /rig/requests ") {
            let counts = REQUESTS.lock().unwrap_or_else(|p| p.into_inner()).clone();
            ("application/json", json!(counts).to_string())
        } else if request.starts_with("GET /rig/said ") {
            let said = SAID.lock().unwrap_or_else(|p| p.into_inner()).clone();
            ("application/json", json!(said).to_string())
        } else if request.starts_with("GET /rig/hits ") {
            let hits: Vec<Value> = HITS
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .iter()
                .map(|(port, hit)| json!({"port": port, "hit": hit}))
                .collect();
            ("application/json", json!(hits).to_string())
        } else if request.starts_with("GET /rig/system ") {
            let systems = SYSTEMS.lock().unwrap_or_else(|p| p.into_inner()).clone();
            ("application/json", json!(systems).to_string())
        } else if request.starts_with("GET ") {
            hit(port, "models");
            let models: Vec<Value> = ["rig".to_owned(), super::SPARE.to_owned()]
                .into_iter()
                .chain(hyperme_core::config::Task::ALL.map(super::task_model))
                .map(|id| json!({"id": id, "object": "model"}))
                .collect();
            (
                "application/json",
                json!({"object": "list", "data": models}).to_string(),
            )
        } else if let Some(call) = scripted(&request) {
            count(&request, port);
            let with = call.with.iter().map(|c| (&c.tool, &c.arguments));
            let calls: Vec<Value> = std::iter::once((&call.tool, &call.arguments))
                .chain(with)
                .enumerate()
                .map(|(at, (name, arguments))| {
                    json!({"index": at, "id": format!("rig-call-{at}"), "type": "function",
                           "function": {"name": name, "arguments": arguments}})
                })
                .collect();
            if streamed(&request) {
                let chunk = json!({"choices": [{"index": 0, "delta": {"content": call.text, "tool_calls": calls}}]});
                let end =
                    json!({"choices": [{"index": 0, "delta": {}, "finish_reason": "tool_calls"}]});
                (
                    "text/event-stream",
                    format!("data: {chunk}\n\ndata: {end}\n\ndata: [DONE]\n\n"),
                )
            } else {
                (
                    "application/json",
                    json!({"choices": [{"index": 0, "message": {"role": "assistant", "content": call.text, "tool_calls": calls}, "finish_reason": "tool_calls"}]})
                        .to_string(),
                )
            }
        } else {
            let (model, system) = count(&request, port);
            // Issue #1036: Groq's answer at its limit (console.groq.com/docs/rate-limits).
            if cleanup.limited && model == "rig" {
                let body = r#"{"error":{"message":"Rate limit reached","type":"requests","code":"rate_limit_exceeded"}}"#;
                let response = format!(
                    "HTTP/1.1 429 Too Many Requests\r\nretry-after: 60\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                    body.len()
                );
                tcp.write_all(response.as_bytes()).await?;
                return tcp.shutdown().await;
            }
            let said = request.split_once("\r\n\r\n").map_or("", |(_, b)| b);
            let holds = |words: &String| said.contains(words.as_str());
            if cleanup.limited_has.as_ref().is_some_and(holds) {
                let body = r#"{"error":{"message":"Rate limit reached","type":"tokens","code":"rate_limit_exceeded"}}"#;
                let response = format!(
                    "HTTP/1.1 429 Too Many Requests\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                    body.len()
                );
                tcp.write_all(response.as_bytes()).await?;
                return tcp.shutdown().await;
            }
            if model != super::OTHER && cleanup.too_long.as_ref().is_some_and(holds) {
                let body = r#"{"error":{"message":"Request too large for this model on tokens per minute (TPM): Limit 8000, Requested 17000","type":"tokens","code":"rate_limit_exceeded"}}"#;
                let response = format!(
                    "HTTP/1.1 413 Payload Too Large\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                    body.len()
                );
                tcp.write_all(response.as_bytes()).await?;
                return tcp.shutdown().await;
            }
            let mut text = cleanup.answer_for(&system, said);
            if model == super::SPARE {
                text = cleanup.fallback.as_deref().unwrap_or(text);
            }
            let pace = cleanup.pace_for(&system, said);
            if streamed(&request) && pace > 0 && model != super::SPARE {
                return stream_in_pieces(tcp, text, std::time::Duration::from_millis(pace)).await;
            }
            if streamed(&request) {
                let chunk = json!({"choices": [{"index": 0, "delta": {"content": text}}]});
                let end = json!({"choices": [{"index": 0, "delta": {}, "finish_reason": "stop"}]});
                (
                    "text/event-stream",
                    format!("data: {chunk}\n\ndata: {end}\n\ndata: [DONE]\n\n"),
                )
            } else {
                (
                    "application/json",
                    json!({"choices": [{"index": 0, "message": {"role": "assistant", "content": text}, "finish_reason": "stop"}]})
                        .to_string(),
                )
            }
        };
        if holds_a_result(&request) {
            super::answers_let_go().await;
        }
        let response = format!(
            "HTTP/1.1 200 OK\r\ncontent-type: {content_type}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
            body.len()
        );
        tcp.write_all(response.as_bytes()).await?;
        tcp.shutdown().await
    }

    /// Spec 1049 AC-10: `text` as a stream of one word a piece (its space kept with it), `pace`
    /// apart, each written as soon as it is due, then the end and `[DONE]`. The body has no length
    /// and ends with the connection, as a server-sent stream may.
    async fn stream_in_pieces(
        mut tcp: TcpStream,
        text: &str,
        pace: std::time::Duration,
    ) -> std::io::Result<()> {
        tcp.write_all(
            b"HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\ncache-control: no-cache\r\nconnection: close\r\n\r\n",
        )
        .await?;
        for (n, piece) in text.split_inclusive(' ').enumerate() {
            if n > 0 {
                tokio::time::sleep(pace).await;
            }
            let chunk = json!({"choices": [{"index": 0, "delta": {"content": piece}}]});
            tcp.write_all(format!("data: {chunk}\n\n").as_bytes())
                .await?;
            tcp.flush().await?;
        }
        let end = json!({"choices": [{"index": 0, "delta": {}, "finish_reason": "stop"}]});
        tcp.write_all(format!("data: {end}\n\ndata: [DONE]\n\n").as_bytes())
            .await?;
        tcp.shutdown().await
    }

    /// Counts a completion request under the model its body names (R-8a), keeps its system
    /// message under that model (#971) and its body under the port that received it (spec 1037
    /// AC-10), and returns the model and the system (empty when it has none).
    fn count(request: &str, port: u16) -> (String, String) {
        let body = body(request);
        let model = body
            .as_ref()
            .and_then(|b| b["model"].as_str().map(str::to_owned))
            .unwrap_or_default();
        hit(port, &model);
        let system = body
            .as_ref()
            .and_then(|b| b["messages"].as_array())
            .and_then(|m| m.iter().find(|m| m["role"] == "system"))
            .and_then(|m| m["content"].as_str())
            .unwrap_or_default()
            .to_owned();
        *REQUESTS
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .entry(model.clone())
            .or_default() += 1;
        SYSTEMS
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .insert(model.clone(), system.clone());
        let said = request
            .split_once("\r\n\r\n")
            .map_or("", |(_, b)| b)
            .to_owned();
        SAID.lock()
            .unwrap_or_else(|p| p.into_inner())
            .entry(port)
            .or_default()
            .entry(model.clone())
            .or_default()
            .push(said);
        (model, system)
    }

    fn hit(port: u16, what: &str) {
        HITS.lock()
            .unwrap_or_else(|p| p.into_inner())
            .push((port, what.to_owned()));
    }

    fn body(request: &str) -> Option<Value> {
        request
            .split_once("\r\n\r\n")
            .and_then(|(_, body)| serde_json::from_str::<Value>(body).ok())
    }

    /// The scenario's scripted call for a request (#1027): the first whose tool the request offers
    /// and whose words its last user message holds, with as many tool results after it as the call
    /// waits for ([`super::ScriptedCall::after`]).
    fn scripted(request: &str) -> Option<&'static super::ScriptedCall> {
        let body = body(request)?;
        let offered: Vec<&str> = body["tools"]
            .as_array()?
            .iter()
            .filter_map(|t| t["function"]["name"].as_str())
            .collect();
        let (said, results) = asked(&body)?;
        super::scenario()?.commands.iter().find(|c| {
            offered.contains(&c.tool.as_str())
                && said.contains(&c.when)
                && c.after.is_none_or(|after| after == results)
        })
    }

    /// The last user message of a request, and how many tool results follow it.
    fn asked(body: &Value) -> Option<(&str, usize)> {
        let messages = body["messages"].as_array()?;
        let at = messages.iter().rposition(|m| m["role"] == "user")?;
        let after = messages[at..].iter().filter(|m| m["role"] == "tool");
        Some((messages[at]["content"].as_str()?, after.count()))
    }

    /// Whether the request holds what a tool found for its question ([`super::HOLD_ANSWERS`]).
    fn holds_a_result(request: &str) -> bool {
        body(request).is_some_and(|body| asked(&body).is_some_and(|(_, results)| results > 0))
    }

    /// Whether the request's JSON body asks for a stream.
    fn streamed(request: &str) -> bool {
        body(request).is_some_and(|body| body["stream"] == true)
    }

    /// The request's head and its body, by its `content-length`.
    async fn read_request(tcp: &mut TcpStream) -> std::io::Result<String> {
        let mut bytes = Vec::new();
        let mut buffer = [0u8; 4096];
        loop {
            let read = tcp.read(&mut buffer).await?;
            if read == 0 {
                break;
            }
            bytes.extend_from_slice(&buffer[..read]);
            // Measured in bytes, as `content-length` counts them: a character split between two
            // reads must not end the read early (review of PR 1030).
            if let Some(end) = bytes.windows(4).position(|w| w == b"\r\n\r\n") {
                let head = String::from_utf8_lossy(&bytes[..end]);
                let body = &bytes[end + 4..];
                let length = head
                    .lines()
                    .find_map(|l| {
                        let (name, value) = l.split_once(':')?;
                        name.eq_ignore_ascii_case("content-length")
                            .then(|| value.trim().parse::<usize>().ok())?
                    })
                    .unwrap_or(0);
                if body.len() >= length {
                    break;
                }
            }
        }
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    }
}

/// For tests: a scenario on this thread only, as `install::forced` does for the copy's kind.
#[cfg(test)]
pub mod forced {
    use super::Scenario;
    use std::cell::Cell;

    thread_local! {
        static FORCED: Cell<Option<&'static Scenario>> = const { Cell::new(None) };
        static MODEL: Cell<Option<&'static str>> = const { Cell::new(None) };
    }

    pub(super) fn model() -> Option<&'static str> {
        MODEL.with(Cell::get)
    }

    /// What `during` answers on a Mac of this `model`, as this thread sees it.
    pub fn on_a<T>(model: &'static str, during: impl FnOnce() -> T) -> T {
        MODEL.with(|m| m.set(Some(model)));
        let answer = during();
        MODEL.with(|m| m.set(None));
        answer
    }

    pub(super) fn get() -> Option<&'static Scenario> {
        FORCED.with(Cell::get)
    }

    /// Until the guard drops, [`super::scenario`] on this thread answers `scenario`.
    #[must_use]
    pub fn scenario(scenario: Scenario) -> Guard {
        FORCED.with(|f| f.set(Some(Box::leak(Box::new(scenario)))));
        Guard
    }

    pub struct Guard;

    impl Drop for Guard {
        fn drop(&mut self) {
            FORCED.with(|f| f.set(None));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hyperme_core::secrets::SecretStore;

    /// A scratch home with the real folders' parents made, removed when dropped.
    struct Home(PathBuf);

    impl Home {
        fn new(name: &str) -> Home {
            let dir =
                std::env::temp_dir().join(format!("hyperme-rig-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            Home(std::fs::canonicalize(dir).unwrap())
        }
    }

    impl Drop for Home {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn scenario_in(data: PathBuf, logs: PathBuf) -> Scenario {
        Scenario {
            data_dir: data,
            logs_dir: logs,
            microphone: Microphone::default(),
            speech: Speech {
                transcript: "add a task to call the bank".to_owned(),
                transcripts: Vec::new(),
                delay_ms: 0,
                protocol: SpeechProtocol::Speechmatics,
            },
            cleanup: Cleanup {
                text: "Add a task to call the bank.".to_owned(),
                replies: Vec::new(),
                limited: false,
                fallback: None,
                too_long: None,
                limited_has: None,
            },
            keys: vec![Press {
                at_ms: 2000,
                hold_ms: 1600,
            }],
            google: None,
            commands: vec![],
            hide_hyper: false,
            selection: None,
            github: None,
            tasks: Vec::new(),
            day_start: None,
            max_length_s: None,
            old_max_length: false,
            meetings: false,
            meeting_phrases: Vec::new(),
            learn_quiet_s: None,
            exit_ms: 0,
            real_call_sense: false,
            real_streams: false,
        }
    }

    fn hosted(name: &str) -> Option<String> {
        match name {
            "GITHUB_ACTIONS" => Some("true".to_owned()),
            "RUNNER_ENVIRONMENT" => Some("github-hosted".to_owned()),
            "ImageOS" => Some("macos26".to_owned()),
            _ => None,
        }
    }

    /// #1630: no person's Mac is a virtual one, whatever its variables and its user say.
    #[test]
    fn a_real_stream_needs_a_virtual_mac() {
        assert!(may_open_real("VirtualMac2,1", hosted, "runner"));
        for model in ["MacBookPro18,3", "Mac16,10", ""] {
            assert!(!may_open_real(model, hosted, "runner"), "{model}");
        }
        assert!(!may_open_real("VirtualMac2,1", |_| None, "runner"));
        assert!(!may_open_real("VirtualMac2,1", hosted, "owner"));
        assert!(!hardware().is_empty(), "this Mac does not say what it is");
    }

    /// AC-27: a scenario runs only on a GitHub-hosted macOS runner, by both variables, the
    /// image and the login user; any one missing refuses, and the file is not read first (a
    /// path that does not exist gets the runner's refusal, not a read error).
    #[test]
    fn a_scenario_needs_a_hosted_runner() {
        assert!(on_hosted_runner(hosted, "runner"));
        let without = |missing: &'static str| {
            move |name: &str| if name == missing { None } else { hosted(name) }
        };
        for missing in ["GITHUB_ACTIONS", "RUNNER_ENVIRONMENT", "ImageOS"] {
            assert!(!on_hosted_runner(without(missing), "runner"), "{missing}");
        }
        assert!(!on_hosted_runner(hosted, "owner"), "another user");
        let self_hosted = |name: &str| match name {
            "RUNNER_ENVIRONMENT" => Some("self-hosted".to_owned()),
            other => hosted(other),
        };
        assert!(!on_hosted_runner(self_hosted, "runner"));
        let linux = |name: &str| match name {
            "ImageOS" => Some("ubuntu24".to_owned()),
            other => hosted(other),
        };
        assert!(!on_hosted_runner(linux, "runner"));
        let home = Home::new("guard");
        let refused = load(&home.0.join("none.toml"), |_| None, "owner", &home.0).unwrap_err();
        assert!(refused.contains("GitHub-hosted"), "{refused}");
        let read = load(&home.0.join("none.toml"), hosted, "runner", &home.0).unwrap_err();
        assert!(read.contains("cannot read"), "{read}");
    }

    /// AC-26: a scenario whose data or log folder is, is inside, or holds a real HyperMe's
    /// folder is refused; a relative path or one with `..` is refused; folders of its own pass.
    #[test]
    fn a_real_folder_is_refused() {
        let home = Home::new("real");
        let real = crate::install::real_folders(&home.0);
        let own = home.0.join("rig");
        let fine = scenario_in(own.join("data"), own.join("logs"));
        assert_eq!(check_folders(&fine, &real), Ok(()));
        let mut refused = Vec::new();
        for folder in &real {
            refused.push(folder.clone());
            refused.push(folder.join("inside"));
            refused.push(folder.parent().unwrap().to_path_buf());
        }
        refused.push(home.0.clone());
        // Another case of a real folder's name is the same folder on APFS.
        refused.push(PathBuf::from(real[1].to_string_lossy().to_lowercase()));
        for bad in refused {
            for scenario in [
                scenario_in(bad.clone(), own.join("logs")),
                scenario_in(own.join("data"), bad.clone()),
            ] {
                assert!(
                    check_folders(&scenario, &real).is_err(),
                    "{bad:?} was accepted"
                );
            }
        }
        for bad in [PathBuf::from("rig/data"), own.join("..").join("data")] {
            assert!(check_folders(&scenario_in(bad.clone(), own.join("logs")), &real).is_err());
        }
        // Through a link: a folder of its own that is a link into the dev app's is refused.
        let dev = &real[1];
        std::fs::create_dir_all(dev).unwrap();
        let link = home.0.join("link");
        std::os::unix::fs::symlink(dev, &link).unwrap();
        let through = scenario_in(link.join("data"), own.join("logs"));
        assert!(check_folders(&through, &real).is_err());
        // The whole load refuses a real folder too, on a runner.
        let file = home.0.join("scenario.toml");
        std::fs::write(
            &file,
            format!(
                "data_dir = {:?}\nlogs_dir = {:?}\n[speech]\ntranscript = \"x\"\n[cleanup]\ntext = \"X.\"\n",
                real[0].join("rig"),
                own.join("logs")
            ),
        )
        .unwrap();
        assert!(load(&file, hosted, "runner", &home.0).is_err());
    }

    /// AC-26: with a scenario, the data folder, the log folder and both keychains are the
    /// scenario's: nothing is written under the real folders, and the keychain stores, read,
    /// written and cleared, never call the real Keychain.
    #[test]
    fn a_scenario_is_sealed() {
        let home = Home::new("sealed");
        let _home = crate::install::forced::home(&home.0);
        let own = home.0.join("rig");
        let _scenario = forced::scenario(scenario_in(own.join("data"), own.join("logs")));
        let support = home.0.join("Library").join("Application Support");
        assert_eq!(crate::runtime::data_dir_in(support), own.join("data"));
        let logs = crate::install::LogFolder::of_this_process();
        assert_eq!(logs.dir(), own.join("logs"));
        assert!(logs.warnings().starts_with(own.join("logs")));
        assert!(logs.timing().starts_with(own.join("logs")));
        assert!(logs.permissions().starts_with(own.join("logs")));

        let before = hyperme_platform::keychain::keychain_calls();
        for kind in [
            crate::install::Kind::Installed,
            crate::install::Kind::TestCopy,
            crate::install::Kind::DevApp,
        ] {
            let keys = crate::settings::provider_keychain_for(kind);
            // Checked before any write: a regression must fail here, never touch the Keychain.
            assert!(keys.is_in_memory(), "{kind:?}: not the scenario's keychain");
            assert!(!keys.is_read_only(), "{kind:?}");
            keys.set("rig-test", "made-up").unwrap();
            assert_eq!(keys.get("rig-test").unwrap().as_deref(), Some("made-up"));
            keys.delete("rig-test").unwrap();
        }
        let connectors = crate::connectors::connector_keychain();
        assert!(
            connectors.is_in_memory(),
            "not the scenario's connector keychain"
        );
        assert_eq!(connectors.get("google").unwrap(), None);
        assert_eq!(hyperme_platform::keychain::keychain_calls(), before);
        for real in crate::install::real_folders(&home.0) {
            assert!(!real.exists(), "{real:?} was made");
        }
    }

    /// #1630: real sound could be taken for a phrase, so a scenario has one or the other.
    #[test]
    fn meeting_phrases_are_not_for_real_streams() {
        let home = Home::new("phrases");
        let read = |keys: &str| {
            let own = home.0.join("rig");
            let path = home.0.join("scenario.toml");
            let text = format!(
                "data_dir = {:?}\nlogs_dir = {:?}\nmeetings = true\n{keys}\n\
                 [speech]\ntranscript = \"\"\n[cleanup]\ntext = \"\"\n",
                own.join("data"),
                own.join("logs")
            );
            std::fs::write(&path, text).unwrap();
            load(&path, hosted, "runner", &home.0).map(|_| ())
        };
        assert_eq!(read("real_streams = true"), Ok(()));
        assert_eq!(read("meeting_phrases = [\"harbour\"]"), Ok(()));
        let why = read("real_streams = true\nmeeting_phrases = [\"harbour\"]").unwrap_err();
        assert!(why.contains("meeting_phrases"), "{why}");
    }

    /// R-27: the scenario file reads as written in the module's documentation, and an unknown
    /// key is refused rather than ignored.
    #[test]
    fn a_scenario_reads_as_documented() {
        let text = r#"
data_dir = "/tmp/rig-1/data"
logs_dir = "/tmp/rig-1/logs"
[microphone]
source = "system"
[speech]
transcript = "add a task to call the bank"
delay_ms = 120
[cleanup]
text = "Add a task to call the bank."
[[cleanup.replies]]
system_has = "answer in Spanish"
text = "Cada cuatro años."
[[cleanup.replies]]
said_has = "harbour"
text = "Meet me at the harbour."
[[keys]]
at_ms = 2000
hold_ms = 1600
"#;
        let scenario: Scenario = toml::from_str(text).unwrap();
        assert_eq!(scenario.speech.delay_ms, 120);
        // #971: a reply answers only when the rules hold its words.
        assert_eq!(
            scenario
                .cleanup
                .answer_for("Rules. So answer in Spanish.", ""),
            "Cada cuatro años."
        );
        assert_eq!(
            scenario
                .cleanup
                .answer_for("Rules. So answer in English.", ""),
            "Add a task to call the bank."
        );
        // Spec 1049 AC-7: a reply by the request's words, whatever its rules.
        assert_eq!(
            scenario
                .cleanup
                .answer_for("Rules.", r#"{"content":"meet me at the harbour"}"#),
            "Meet me at the harbour."
        );
        assert_eq!(
            scenario.keys,
            [Press {
                at_ms: 2000,
                hold_ms: 1600
            }]
        );
        assert!(toml::from_str::<Scenario>(&format!("{text}\nkeychain = true\n")).is_err());
    }

    /// R-27, R-1: the config the rig writes resolves to the app's own speech and cleanup
    /// clients with no key, and through them the stand-ins answer the scenario's words: the
    /// transcript after the forced end of utterance, the cleaned text streamed and not.
    #[test]
    fn the_stand_ins_answer_through_the_real_clients() {
        use hyperme_core::traits::{CleanupProvider, LiveSession, SpeechProvider};
        // The fault of this test alone: the process's is another test's to turn on.
        static FAULT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        runtime.block_on(async {
            let speech = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let cleanup = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let cleanup_port = cleanup.local_addr().unwrap().port();
            let text = config_text(speech.local_addr().unwrap().port(), cleanup_port).unwrap();
            let scenario = scenario_in("/a".into(), "/b".into());
            tokio::spawn(stand_ins::serve_speech(
                speech,
                scenario.speech.clone(),
                &FAULT,
            ));
            tokio::spawn(stand_ins::serve_cleanup(cleanup, scenario.cleanup.clone()));

            let config =
                hyperme_core::config::Config::parse(&text, Path::new("config.toml")).unwrap();
            let keys = hyperme_platform::keychain::KeychainStore::in_memory("HyperMe");
            let providers = hyperme_providers::any::resolve(&config, &keys).unwrap();
            let mut session = providers.speech.open().await.unwrap();
            session.send_audio(&[0; 480]).await.unwrap();
            let transcript = session.finish().await.unwrap();
            assert_eq!(transcript.text, scenario.speech.transcript);

            // Issue 1021, AC-5: the stand-in keeps what the session asked for, and no word list.
            use tokio::io::{AsyncReadExt, AsyncWriteExt};
            let mut tcp = tokio::net::TcpStream::connect(("127.0.0.1", cleanup_port))
                .await
                .unwrap();
            tcp.write_all(b"GET /rig/speech-starts HTTP/1.1\r\n\r\n")
                .await
                .unwrap();
            let mut answer = String::new();
            tcp.read_to_string(&mut answer).await.unwrap();
            let starts: serde_json::Value =
                serde_json::from_str(answer.split_once("\r\n\r\n").unwrap().1).unwrap();
            // The list is the process's: every Speechmatics session in it asked for `multi` and
            // no word list (AssemblyAI's, from another test, are told apart by `protocol`).
            let starts = starts.as_array().unwrap();
            assert!(!starts.is_empty());
            for start in starts.iter().filter(|s| s["protocol"] != "assemblyai") {
                assert_eq!(start["language"], "multi");
                assert!(start.get("additional_vocab").is_none(), "{start}");
            }

            let mut cleaned = String::new();
            providers
                .cleanup
                .clean(&transcript.text, None, &mut |piece| cleaned.push_str(piece))
                .await
                .unwrap();
            assert_eq!(cleaned, scenario.cleanup.text);
        });
    }

    /// #1043, AC-6: with the scenario's speech on AssemblyAI, the config the rig writes resolves
    /// to the app's own AssemblyAI client with no key, the stand-in answers its words through it,
    /// and `/rig/speech-starts` holds the session's settings: the dictionary's terms, language
    /// detection, no language list.
    #[test]
    fn the_assemblyai_stand_in_answers_through_the_real_client() {
        use hyperme_core::traits::{LiveSession, SpeechProvider};
        // The fault of this test alone: the process's is another test's to turn on.
        static FAULT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        runtime.block_on(async {
            let speech = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let cleanup = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let cleanup_port = cleanup.local_addr().unwrap().port();
            let text = config_text_with(
                speech.local_addr().unwrap().port(),
                cleanup_port,
                SpeechProtocol::Assemblyai,
            )
            .unwrap();
            let mut scenario = scenario_in("/a".into(), "/b".into());
            scenario.speech.protocol = SpeechProtocol::Assemblyai;
            tokio::spawn(stand_ins::serve_speech(
                speech,
                scenario.speech.clone(),
                &FAULT,
            ));
            tokio::spawn(stand_ins::serve_cleanup(cleanup, scenario.cleanup.clone()));

            let config =
                hyperme_core::config::Config::parse(&text, Path::new("config.toml")).unwrap();
            let keys = hyperme_platform::keychain::KeychainStore::in_memory("HyperMe");
            let dictionary = hyperme_core::dictionary::live(&Default::default());
            let providers = hyperme_providers::any::with_dictionary(
                hyperme_providers::any::resolve(&config, &keys).unwrap(),
                &dictionary,
                40,
            );
            assert!(matches!(
                **providers.speech.main(),
                hyperme_providers::any::AnySpeech::AssemblyAi(_)
            ));
            let mut session = providers.speech.open().await.unwrap();
            session.send_audio(&[0; 2400]).await.unwrap();
            let transcript = session.finish().await.unwrap();
            assert_eq!(transcript.text, scenario.speech.transcript);

            use tokio::io::{AsyncReadExt, AsyncWriteExt};
            let mut tcp = tokio::net::TcpStream::connect(("127.0.0.1", cleanup_port))
                .await
                .unwrap();
            tcp.write_all(b"GET /rig/speech-starts HTTP/1.1\r\n\r\n")
                .await
                .unwrap();
            let mut answer = String::new();
            tcp.read_to_string(&mut answer).await.unwrap();
            let starts: serde_json::Value =
                serde_json::from_str(answer.split_once("\r\n\r\n").unwrap().1).unwrap();
            let start = starts
                .as_array()
                .unwrap()
                .iter()
                .find(|s| s["protocol"] == "assemblyai")
                .cloned()
                .unwrap();
            assert_eq!(start["keyterms_prompt"], serde_json::json!(["Hyper"]));
            assert_eq!(start["language_detection"], "true");
            assert!(start.get("language_codes").is_none(), "{start}");
        });
    }

    /// Issue #1036 (the e2e starts `limit` and `limitraw`, run here through the real clients):
    /// a limited stand-in answers the cleanup model with 429; with the rig's fallback set, the
    /// spare model cleans and the limited model is asked once; with none, the cleanup fails with
    /// the limit.
    #[test]
    fn a_limited_stand_in_sends_cleanup_to_the_rig_fallback() {
        use hyperme_core::traits::{CleanupProvider, ErrorKind};
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        runtime.block_on(async {
            for fallback in [Some("Cleaned by the fallback."), None] {
                let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
                let mut text = config_text(41001, listener.local_addr().unwrap().port()).unwrap();
                if fallback.is_some() {
                    text = hyperme_core::config::set_fallback(
                        &text,
                        hyperme_core::config::Role::Cleanup,
                        Some((CLEANUP, SPARE)),
                    )
                    .unwrap();
                }
                tokio::spawn(stand_ins::serve_cleanup(
                    listener,
                    Cleanup {
                        text: "Never shown.".to_owned(),
                        replies: Vec::new(),
                        limited: true,
                        fallback: fallback.map(str::to_owned),
                        too_long: None,
                        limited_has: None,
                    },
                ));
                let config =
                    hyperme_core::config::Config::parse(&text, Path::new("config.toml")).unwrap();
                let keys = hyperme_platform::keychain::KeychainStore::in_memory("HyperMe");
                let providers = hyperme_providers::any::resolve(&config, &keys).unwrap();
                for _ in 0..2 {
                    let mut cleaned = String::new();
                    let result = providers
                        .cleanup
                        .clean("please send it", None, &mut |p| cleaned.push_str(p))
                        .await;
                    match fallback {
                        Some(words) => {
                            result.unwrap();
                            assert_eq!(cleaned, words);
                            assert!(providers.cleanup.main_limited());
                        }
                        None => assert_eq!(result.unwrap_err().kind, ErrorKind::Limited),
                    }
                }
            }
        });
    }

    /// #1027: a request that offers the scripted tool and holds its words gets the scripted
    /// call through the app's own commands client; one whose words differ gets the cleanup words.
    #[test]
    fn the_cleanup_stand_in_answers_a_scripted_tool_call() {
        use hyperme_core::commands::stages::CommandModel;
        use hyperme_core::commands::tools::ToolRegistry;
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let mut scenario = scenario_in("/a".into(), "/b".into());
        scenario.commands = vec![ScriptedCall {
            when: "call the bank".to_owned(),
            tool: "add_tasks".to_owned(),
            arguments: r#"{"tasks":[{"title":"call the bank"}]}"#.to_owned(),
            after: None,
            text: None,
            with: Vec::new(),
        }];
        let words = scenario.cleanup.clone();
        let _forced = forced::scenario(scenario);
        runtime.block_on(async {
            let cleanup = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let config_text = config_text(41003, cleanup.local_addr().unwrap().port()).unwrap();
            // Commands on cleanup's own model `rig`, not `rig-commands`: the stand-ins' counts are
            // the process's, and `the_cleanup_stand_in_counts_each_kind` running alongside must
            // see no `rig-commands` request it did not send (PR 1031's CI).
            let config_text = hyperme_core::config::choose_task_model(
                &config_text,
                hyperme_core::config::Task::Commands,
                CLEANUP,
                "rig",
                None,
            )
            .unwrap();
            tokio::spawn(stand_ins::serve_cleanup(cleanup, words));
            let config =
                hyperme_core::config::Config::parse(&config_text, Path::new("config.toml"))
                    .unwrap();
            let keys = hyperme_platform::keychain::KeychainStore::in_memory("HyperMe");
            let providers = hyperme_providers::any::resolve(&config, &keys).unwrap();
            let choice = crate::runtime::choose_commands(&config, &keys);
            let models = hyperme_providers::any::command_models(
                &config,
                &choice,
                &keys,
                &providers.cleanup,
            )
            .unwrap();
            let registry = ToolRegistry::built_in();
            let tools = [registry.get("add_tasks").unwrap()];
            let answer = models
                .fields
                .call_tool("system", "Hyper, add a task: call the bank", &tools)
                .await
                .unwrap();
            let hyperme_core::commands::stages::ModelAnswer::Calls(calls) = answer else {
                panic!("{answer:?}");
            };
            assert_eq!(calls.len(), 1, "{calls:?}");
            assert_eq!(calls[0].name, "add_tasks");
            assert_eq!(
                calls[0].arguments,
                serde_json::json!({"tasks": [{"title": "call the bank"}]})
            );
            let other = models
                .fields
                .call_tool("system", "Hyper, add a task: buy milk", &tools)
                .await;
            assert!(
                !matches!(&other, Ok(hyperme_core::commands::stages::ModelAnswer::Calls(c)) if !c.is_empty()),
                "other words get no scripted call: {other:?}"
            );
        });
    }

    /// Spec 1037 AC-10: a provider a test added on a loopback port of its own is served after a
    /// restart; the stand-ins' own ports and the catalogue's remote hosts are not bound again.
    #[test]
    fn a_restart_serves_a_provider_on_a_port_of_its_own() {
        let home = Home::new("other-ports");
        let config = home.0.join("config.toml");
        let added = r#"
[providers.rig-scored]
name = "Rig scored commands"
protocol = "openai-chat"
endpoint = "http://127.0.0.1:41005/v1"
roles = ["cleanup", "tasks"]

[[providers.rig-scored.models]]
id = "rig-scored"
tools = true
price_input_per_million_usd = 0
price_output_per_million_usd = 0
reasoning = ["off"]
"#;
        let text = config_text(41001, 41002).unwrap();
        std::fs::write(&config, &text).unwrap();
        // The catalogue's local model server (Ollama, on loopback) is not the rig's.
        assert_eq!(other_ports(&config, [41001, 41002]), Vec::<u16>::new());
        std::fs::write(&config, format!("{text}{added}")).unwrap();
        assert_eq!(other_ports(&config, [41001, 41002]), vec![41005]);
        assert_eq!(ports_in(&config), Some((41001, 41002)));
    }

    /// Spec 1037 AC-10: `GET /rig/said` gives every request's body by the port that received it
    /// and the model it named, so a test can tell which host received the words; R-9: `GET
    /// /rig/hits` gives the requests and warm-ups in order, so a test can tell which came first.
    #[test]
    fn the_cleanup_stand_in_keeps_each_request_by_port() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        runtime.block_on(async {
            use tokio::io::{AsyncReadExt, AsyncWriteExt};
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let port = listener.local_addr().unwrap().port();
            tokio::spawn(stand_ins::serve_cleanup(
                listener,
                scenario_in("/a".into(), "/b".into()).cleanup,
            ));
            let send = |request: String| async move {
                let mut tcp = tokio::net::TcpStream::connect(("127.0.0.1", port))
                    .await
                    .unwrap();
                tcp.write_all(request.as_bytes()).await.unwrap();
                let mut answer = String::new();
                tcp.read_to_string(&mut answer).await.unwrap();
                answer.split_once("\r\n\r\n").unwrap().1.to_owned()
            };
            let body = serde_json::json!({"model": "rig-said-test", "messages": [
                {"role": "system", "content": "rules"},
                {"role": "user", "content": "first"},
                {"role": "assistant", "content": "ok"},
                {"role": "user", "content": "<command>move it</command>"},
            ]})
            .to_string();
            send(format!(
                "POST /v1/chat/completions HTTP/1.1\r\ncontent-length: {}\r\n\r\n{body}",
                body.len()
            ))
            .await;
            let said: serde_json::Value =
                serde_json::from_str(&send("GET /rig/said HTTP/1.1\r\n\r\n".into()).await).unwrap();
            let got = &said[port.to_string()]["rig-said-test"];
            assert_eq!(got.as_array().map(Vec::len), Some(1), "{said}");
            let got = got[0].as_str().unwrap();
            assert!(got.contains("<command>move it</command>") && got.contains("rules"));

            // Spec 1037, R-9: a warm-up and a request, in the order they came, by port.
            send("GET /v1/models HTTP/1.1\r\n\r\n".into()).await;
            let hits: serde_json::Value =
                serde_json::from_str(&send("GET /rig/hits HTTP/1.1\r\n\r\n".into()).await).unwrap();
            let here: Vec<&str> = hits
                .as_array()
                .unwrap()
                .iter()
                .filter(|h| h["port"] == port)
                .map(|h| h["hit"].as_str().unwrap())
                .collect();
            assert_eq!(here, ["rig-said-test", "models"], "{hits}");
        });
    }

    /// Spec 922: one question gets a call, then another once the first has its result, then the
    /// words; a new question starts the count again, and a call with no `after` answers as before.
    #[test]
    fn scripted_calls_come_in_turn_then_the_words() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let mut scenario = scenario_in("/a".into(), "/b".into());
        let call = |when: &str, n: u32, after: Option<usize>| ScriptedCall {
            when: when.to_owned(),
            tool: "look".to_owned(),
            arguments: format!(r#"{{"n":{n}}}"#),
            after,
            text: Some(format!("words {n}")),
            with: vec![WithCall {
                tool: "note".to_owned(),
                arguments: "{}".to_owned(),
            }],
        };
        scenario.commands = vec![
            call("the harbour", 1, Some(0)),
            call("the harbour", 2, Some(1)),
            call("the tide", 3, None),
        ];
        let words = scenario.cleanup.clone();
        let _forced = forced::scenario(scenario);
        runtime.block_on(async {
            use tokio::io::{AsyncReadExt, AsyncWriteExt};
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let port = listener.local_addr().unwrap().port();
            let text = words.text.clone();
            tokio::spawn(stand_ins::serve_cleanup(listener, words));
            // What the stand-in answers to `asked` once it holds `results`: its call, or words.
            let answer = async |asked: &str, results: usize| {
                let mut messages = vec![
                    serde_json::json!({"role": "user", "content": "earlier"}),
                    serde_json::json!({"role": "tool", "content": "an earlier result"}),
                    serde_json::json!({"role": "user", "content": asked}),
                ];
                for _ in 0..results {
                    messages.push(serde_json::json!({"role": "assistant", "content": null}));
                    messages.push(serde_json::json!({"role": "tool", "content": "found"}));
                }
                let body = serde_json::json!({"model": "rig-turns-test", "messages": messages,
                    "tools": [{"type": "function", "function": {"name": "look"}}]})
                .to_string();
                let mut tcp = tokio::net::TcpStream::connect(("127.0.0.1", port))
                    .await
                    .unwrap();
                let request = format!(
                    "POST /v1/chat/completions HTTP/1.1\r\ncontent-length: {}\r\n\r\n{body}",
                    body.len()
                );
                tcp.write_all(request.as_bytes()).await.unwrap();
                let mut got = String::new();
                tcp.read_to_string(&mut got).await.unwrap();
                let got: serde_json::Value =
                    serde_json::from_str(got.split_once("\r\n\r\n").unwrap().1).unwrap();
                let message = &got["choices"][0]["message"];
                if message["tool_calls"].is_array() {
                    let words = message["content"].as_str().unwrap();
                    assert!(words.starts_with("words "), "beside the call: {words}");
                    let second = &message["tool_calls"][1];
                    assert_eq!(second["function"]["name"], "note");
                    assert_ne!(second["id"], message["tool_calls"][0]["id"]);
                }
                message["tool_calls"][0]["function"]["arguments"]
                    .as_str()
                    .or(message["content"].as_str())
                    .unwrap()
                    .to_owned()
            };
            assert_eq!(answer("the harbour", 0).await, r#"{"n":1}"#);
            assert_eq!(answer("the harbour", 1).await, r#"{"n":2}"#);
            assert_eq!(answer("the harbour", 2).await, text);
            assert_eq!(answer("the tide", 0).await, r#"{"n":3}"#);
            assert_eq!(answer("the tide", 1).await, r#"{"n":3}"#);
            // Held, only what comes after a tool's result waits, until the test lets go.
            let hold = |what: &str| {
                let line = format!("POST /rig/hold/{what} HTTP/1.1\r\n\r\n");
                panel_request(&line, None).map(|(status, _)| status)
            };
            assert_eq!(hold("answers"), Some("202 Accepted"));
            assert_eq!(answer("the harbour", 0).await, r#"{"n":1}"#);
            let mut held = std::pin::pin!(answer("the harbour", 2));
            let early = tokio::time::timeout(Duration::from_millis(300), &mut held).await;
            assert!(early.is_err());
            assert_eq!(hold("off"), Some("202 Accepted"));
            assert_eq!(held.await, text);
            assert_eq!(hold("nothing"), None);
        });
    }

    /// A restart within one run finds the ports in the config the rig wrote.
    #[test]
    fn a_restart_finds_the_stand_ins_ports() {
        let home = Home::new("ports");
        let config = home.0.join("config.toml");
        std::fs::write(&config, config_text(41001, 41002).unwrap()).unwrap();
        assert_eq!(ports_in(&config), Some((41001, 41002)));
        std::fs::write(&config, "").unwrap();
        assert_eq!(ports_in(&config), None);
        // A config that sends cleanup elsewhere is not the rig's (review 1 of PR 932).
        let elsewhere = hyperme_core::config::choose_provider(
            &config_text(41001, 41002).unwrap(),
            hyperme_core::config::Role::Cleanup,
            "groq",
            "openai/gpt-oss-20b",
        )
        .unwrap();
        std::fs::write(&config, elsewhere).unwrap();
        assert_eq!(ports_in(&config), None);
        // A fallback is another provider, reached when a stand-in fails: a config that names
        // one, for speech or for cleanup, is not the rig's either (verifier of PR 932). Each
        // such config parses and holds its fallback, so the refusal is for the fallback alone.
        let rig = config_text(41001, 41002).unwrap();
        for (section, fallback) in [
            (
                "[speech]",
                r#"fallback = { provider = "openai-speech", model = "gpt-live-transcribe" }"#,
            ),
            (
                "[cleanup]",
                r#"fallback = { provider = "groq", model = "openai/gpt-oss-20b" }"#,
            ),
        ] {
            let text = rig.replacen(section, &format!("{section}\n{fallback}"), 1);
            let parsed = hyperme_core::config::Config::parse(&text, &config).unwrap();
            assert!(parsed.speech.fallback.is_some() || parsed.cleanup.fallback.is_some());
            std::fs::write(&config, text).unwrap();
            assert_eq!(
                ports_in(&config),
                None,
                "{section} with a fallback was accepted"
            );
        }
        // Issue #1036: the rig's own fallback, the stand-in's spare model, is the rig's.
        let own = hyperme_core::config::set_fallback(
            &rig,
            hyperme_core::config::Role::Cleanup,
            Some((CLEANUP, SPARE)),
        )
        .unwrap();
        std::fs::write(&config, own).unwrap();
        assert_eq!(ports_in(&config), Some((41001, 41002)));
    }

    /// Slice 7: a capability list in TAURI_CONFIG replaces the one built from capabilities/, so
    /// the rig's config names every file there, and grants the driver nowhere else (AC-28).
    #[test]
    fn the_rig_config_keeps_every_capability() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"));
        let rig: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(dir.join("rig/tauri.rig.json")).unwrap())
                .unwrap();
        let listed = rig["app"]["security"]["capabilities"].as_array().unwrap();
        let mut names: Vec<String> = listed
            .iter()
            .filter_map(|c| c.as_str().map(str::to_owned))
            .collect();
        names.sort();
        let mut files: Vec<String> = std::fs::read_dir(dir.join("capabilities"))
            .unwrap()
            .map(|entry| {
                let text = std::fs::read_to_string(entry.unwrap().path()).unwrap();
                let file: serde_json::Value = serde_json::from_str(&text).unwrap();
                file["identifier"].as_str().unwrap().to_owned()
            })
            .collect();
        files.sort();
        assert_eq!(names, files);
        for file in std::fs::read_dir(dir.join("capabilities")).unwrap() {
            let text = std::fs::read_to_string(file.unwrap().path()).unwrap();
            assert!(
                !text.contains("wdio"),
                "a shipped capability grants the driver"
            );
        }
    }

    /// AC-26: the sealed run compares every real folder, and what macOS and WebKit keep per app
    /// under the installed and dev apps' identifiers. Equal, not a subset: dropping a pair from
    /// `scripts/rig-sealed.sh` fails here (verifier of PR 932).
    #[test]
    fn the_sealed_run_compares_every_real_place() {
        let script = include_str!("../../../scripts/rig-sealed.sh");
        let list = script
            .split("snapshot() {")
            .nth(1)
            .and_then(|rest| rest.split("for folder in").nth(1))
            .and_then(|rest| rest.split("; do").next())
            .expect("rig-sealed.sh's snapshot loop");
        let home = Path::new("/h");
        let compared: std::collections::BTreeSet<PathBuf> = list
            .split('"')
            .skip(1)
            .step_by(2)
            .map(|p| PathBuf::from(p.replacen("$HOME", "/h", 1)))
            .collect();
        let library = home.join("Library");
        let mut expected: std::collections::BTreeSet<PathBuf> =
            crate::install::real_folders(home).into_iter().collect();
        let installed = crate::install::INSTALLED_IDENTIFIER;
        for id in [installed.to_string(), format!("{installed}.dev")] {
            for kept in ["WebKit", "Caches", "HTTPStorages"] {
                expected.insert(library.join(kept).join(&id));
            }
            expected.insert(library.join("Preferences").join(format!("{id}.plist")));
        }
        assert_eq!(compared, expected);
    }

    /// Slice 7 (review 1 of PR 934): the driver is registered only under an accepted scenario,
    /// and main.rs registers it nowhere else.
    #[test]
    fn the_driver_needs_a_scenario() {
        assert!(!driver_on());
        let home = Home::new("driver");
        let _forced = forced::scenario(scenario_in(home.0.join("data"), home.0.join("logs")));
        assert!(driver_on());
        let main = include_str!("main.rs");
        assert_eq!(main.matches("tauri_plugin_wdio::init()").count(), 1);
        assert_eq!(
            main.matches("tauri_plugin_wdio_webdriver::init()").count(),
            1
        );
        let guarded = main.split("if rig::driver_on() {").nth(1).unwrap_or("");
        let block = guarded.split("} else {").next().unwrap_or("");
        assert!(
            block.contains("tauri_plugin_wdio::init()")
                && block.contains("tauri_plugin_wdio_webdriver::init()")
        );
    }

    /// A loopback listener playing the app's redirect: answers 200 to each request and keeps
    /// its request lines.
    async fn redirect_listener() -> (u16, std::sync::Arc<std::sync::Mutex<Vec<String>>>) {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
            .await
            .unwrap();
        let port = listener.local_addr().unwrap().port();
        let seen = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let kept = seen.clone();
        tokio::spawn(async move {
            while let Ok((mut tcp, _)) = listener.accept().await {
                let mut buffer = [0u8; 4096];
                let read = tcp.read(&mut buffer).await.unwrap_or(0);
                let head = String::from_utf8_lossy(&buffer[..read]).into_owned();
                kept.lock()
                    .unwrap()
                    .push(head.lines().next().unwrap_or_default().to_owned());
                let _ = tcp
                    .write_all(
                        b"HTTP/1.1 200 OK\r\ncontent-length: 2\r\nconnection: close\r\n\r\nok",
                    )
                    .await;
            }
        });
        (port, seen)
    }

    fn sign_in_url(auth: &str, redirect: &str) -> String {
        let mut url = url::Url::parse(auth).unwrap();
        url.query_pairs_mut()
            .append_pair("response_type", "code")
            .append_pair("client_id", google::CLIENT_ID)
            .append_pair("redirect_uri", redirect)
            .append_pair("state", "rig-state")
            .append_pair("code_challenge", "challenge")
            .append_pair("code_challenge_method", "S256")
            .append_pair("scope", "https://www.googleapis.com/auth/gmail.readonly");
        url.to_string()
    }

    /// Spec 975 AC-14 (R-14): the rig browser fetches the stand-in's sign-in page and then the
    /// app's own `127.0.0.1` redirect the sign-in named, and refuses Google's real address, any
    /// address that is not the stand-in's, and a redirect that is not the app's.
    #[tokio::test]
    async fn the_rig_browser_goes_nowhere_else() {
        use browser::{admitted, follow};
        let seed: hyperme_standin::google::Seed = toml::from_str(
            &std::fs::read_to_string(
                Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rig/google/two-threads.toml"),
            )
            .unwrap(),
        )
        .unwrap();
        let standin = hyperme_standin::StandIn::try_google(
            vec![hyperme_standin::Account {
                label: "rig".to_owned(),
                token: "standin-access-rig".to_owned(),
                seed,
            }],
            None,
        )
        .await
        .unwrap();
        let auth = standin.oauth().unwrap().auth_url();
        let (port, seen) = redirect_listener().await;
        let redirect = format!("http://127.0.0.1:{port}/callback");

        let fetched = follow(&sign_in_url(&auth, &redirect), Some(&auth))
            .await
            .unwrap();
        assert!(
            fetched.starts_with(&format!("{redirect}?code=")),
            "{fetched}"
        );
        let lines = seen.lock().unwrap().clone();
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(
            lines[0].starts_with("GET /callback?code=") && lines[0].contains("state=rig-state"),
            "{lines:?}"
        );

        // Google's real sign-in, Linear's, GitHub's device page: refused before any fetch.
        for elsewhere in [
            "https://accounts.google.com/o/oauth2/v2/auth?client_id=x",
            "https://linear.app/oauth/authorize?client_id=x",
            "https://github.com/login/device",
        ] {
            let refused = admitted(elsewhere, Some(&auth)).unwrap_err();
            assert!(refused.contains("rig browser opens only"), "{refused}");
            assert!(
                !refused.contains("client_id"),
                "no query in the message: {refused}"
            );
            assert!(follow(elsewhere, Some(&auth)).await.is_err());
        }
        // Another loopback port, another path, or no stand-in at all: refused.
        let other_port = auth.replace(
            &format!(":{}/", url::Url::parse(&auth).unwrap().port().unwrap()),
            &format!(":{port}/"),
        );
        assert!(admitted(&sign_in_url(&other_port, &redirect), Some(&auth)).is_err());
        assert!(
            admitted(
                &sign_in_url(&auth.replace("/authorize", "/token"), &redirect),
                Some(&auth)
            )
            .is_err()
        );
        assert!(admitted(&sign_in_url(&auth, &redirect), None).is_err());

        // A redirect that is not on loopback is not followed, though the stand-in sends it.
        let refused = follow(
            &sign_in_url(&auth, "http://example.com/callback"),
            Some(&auth),
        )
        .await
        .unwrap_err();
        assert!(refused.contains("only the app's own redirect"), "{refused}");
        assert_eq!(seen.lock().unwrap().len(), 1, "nothing more was fetched");
    }

    /// Spec 975 AC-16a (R-14): under a scenario every sign-in's browser is the rig's, which
    /// refuses Linear's and GitHub's pages; `SystemBrowser` is named once, in the one function
    /// that picks the browser, and the device page is refused before GitHub is asked for a code.
    /// The refusal is checked on the rig browser itself, never by opening the chosen browser, so a
    /// wrong choice cannot open a real browser on the machine running the test.
    #[test]
    fn no_real_browser_under_a_scenario() {
        use hyperme_providers::oauth::Browser;
        for page in [
            "https://linear.app/oauth/authorize?client_id=x",
            "https://github.com/login/device",
        ] {
            let refused = browser::RigBrowser.open(page).unwrap_err();
            assert!(refused.contains("rig browser opens only"), "{refused}");
        }
        let connectors = include_str!("connectors.rs");
        assert_eq!(connectors.matches("SystemBrowser").count(), 1);
        let picker = connectors
            .split("fn sign_in_browser()")
            .nth(1)
            .and_then(|rest| rest.split("\n}\n").next())
            .unwrap_or("");
        assert!(picker.contains("SystemBrowser"), "{picker}");
        let guard = picker.find("crate::rig::scenario().is_some()").unwrap();
        let rig = picker.find("&crate::rig::browser::RigBrowser").unwrap();
        let system = picker
            .find("&hyperme_providers::oauth::SystemBrowser")
            .unwrap();
        assert!(guard < rig && rig < system, "{picker}");
        assert_eq!(connectors.matches("sign_in_browser()").count(), 4);
        let device = connectors
            .split("pub async fn connectors_device_start(")
            .nth(1)
            .and_then(|rest| rest.split("\n}\n").next())
            .unwrap_or("");
        let refused = device
            .find("crate::rig::browser::admitted(&device.verification_page, None)?")
            .unwrap();
        assert!(refused < device.find(".start(&asked)").unwrap(), "{device}");
        assert!(
            device[..refused].contains("if crate::rig::scenario().is_some()"),
            "{device}"
        );
    }

    /// Spec 1049 AC-7: a scenario that names a day start starts with it in the config; any other
    /// keeps the default, 04:00.
    #[test]
    fn a_scenario_may_set_the_day_start() {
        let text = config_text(1, 2).unwrap();
        let read = |t: &str| {
            hyperme_core::config::Config::parse(t, Path::new("config.toml"))
                .unwrap()
                .tasks
                .day_start
        };
        assert_eq!(read(&day_started(&text, None).unwrap()), "04:00");
        assert_eq!(read(&day_started(&text, Some("12:07")).unwrap()), "12:07");
        let scenario: Scenario = toml::from_str(
            "data_dir = \"/a\"\nlogs_dir = \"/b\"\nday_start = \"12:07\"\n[speech]\ntranscript = \"x\"\n[cleanup]\ntext = \"y\"\n",
        )
        .unwrap();
        assert_eq!(scenario.day_start.as_deref(), Some("12:07"));
    }

    /// Spec 1049 AC-10b: a scenario that hides Hyper starts with "Show while idle" off; any
    /// other keeps the default, on.
    #[test]
    fn a_scenario_may_start_with_hyper_hidden() {
        let text = config_text(1, 2).unwrap();
        let read = |t: &str| {
            hyperme_core::config::Config::parse(t, Path::new("config.toml"))
                .unwrap()
                .dictation
                .show_while_idle
        };
        assert!(read(&hyper_hidden(&text, false).unwrap()));
        assert!(!read(&hyper_hidden(&text, true).unwrap()));
        let scenario: Scenario = toml::from_str(
            "data_dir = \"/a\"\nlogs_dir = \"/b\"\nhide_hyper = true\n[speech]\ntranscript = \"x\"\n[cleanup]\ntext = \"y\"\n",
        )
        .unwrap();
        assert!(scenario.hide_hyper);
    }

    /// #1233: a scenario sets the first config's maximum length, or writes it as 0.3.2 did, which
    /// the app's start then raises.
    #[test]
    fn a_scenario_sets_the_length_limit() {
        let text = config_text(4401, 4402).unwrap();
        let limit = |t: &str| {
            hyperme_core::config::Config::parse(t, Path::new("config.toml"))
                .unwrap()
                .dictation
                .max_length_s
        };
        let mut s: Scenario = toml::from_str(
            "data_dir = \"/a\"\nlogs_dir = \"/b\"\n\
             [speech]\ntranscript = \"x\"\n[cleanup]\ntext = \"y\"\n",
        )
        .unwrap();
        assert_eq!(limit(&length_limited(&text, &s).unwrap()), 300);
        s.max_length_s = Some(30);
        assert_eq!(limit(&length_limited(&text, &s).unwrap()), 30);
        s.old_max_length = true;
        let old = length_limited(&text, &s).unwrap();
        assert_eq!(limit(&old), 120);
        let raised = hyperme_core::config::raise_max_length(&old).unwrap();
        assert_eq!(limit(&raised), 300);
    }

    /// #1086: `POST /rig/keychain-fault/<account>` makes that account's key unreadable from the
    /// in-memory keychain, and the others still read; a request naming no account is not the
    /// fault's.
    #[test]
    fn the_rig_fails_reads_of_the_account_it_is_given() {
        use hyperme_core::secrets::SecretStore;
        let post = |path: &str| format!("POST {path} HTTP/1.1\r\ncontent-length: 0\r\n\r\n");
        let keys = hyperme_platform::keychain::KeychainStore::in_memory("HyperMe");
        keys.set("rig-unit-faulted", "a-key").unwrap();
        keys.set("rig-unit-kept", "b-key").unwrap();
        let (status, body) =
            panel_request(&post("/rig/keychain-fault/rig-unit-faulted"), None).unwrap();
        assert_eq!(status, "202 Accepted");
        assert_eq!(body, r#"{"failing":"rig-unit-faulted"}"#);
        assert!(keys.get("rig-unit-faulted").is_err());
        assert_eq!(keys.get("rig-unit-kept").unwrap().as_deref(), Some("b-key"));
        assert!(panel_request(&post("/rig/keychain-fault/"), None).is_none());
    }

    /// Spec 1049 AC-7: `POST /rig/speech-fault/on` turns the speech stand-in's fault on and
    /// `/off` clears it; any other state is not the fault's.
    #[test]
    fn the_rig_fails_speech_until_cleared() {
        let post = |path: &str| format!("POST {path} HTTP/1.1\r\ncontent-length: 0\r\n\r\n");
        let (status, body) = panel_request(&post("/rig/speech-fault/on"), None).unwrap();
        assert_eq!(
            (status, body.as_str()),
            ("202 Accepted", r#"{"speech_fails":true}"#)
        );
        assert!(SPEECH_FAULT.load(std::sync::atomic::Ordering::SeqCst));
        let (_, body) = panel_request(&post("/rig/speech-fault/off"), None).unwrap();
        assert_eq!(body, r#"{"speech_fails":false}"#);
        assert!(!SPEECH_FAULT.load(std::sync::atomic::Ordering::SeqCst));
        assert!(panel_request(&post("/rig/speech-fault/maybe"), None).is_none());
    }

    /// #1486: `POST /rig/speech-hold/on` and `/off`, and how many answers wait; Esc needs the app.
    #[test]
    fn the_rig_holds_speech_until_let_go() {
        let ask = |line: &str| {
            panel_request(
                &format!("{line} HTTP/1.1\r\ncontent-length: 0\r\n\r\n"),
                None,
            )
        };
        let (status, body) = ask("POST /rig/speech-hold/on").unwrap();
        assert!(SPEECH_HOLD.load(std::sync::atomic::Ordering::SeqCst));
        ask("POST /rig/speech-hold/off").unwrap();
        assert!(!SPEECH_HOLD.load(std::sync::atomic::Ordering::SeqCst));
        assert_eq!(status, "202 Accepted");
        assert!(body.contains("speech_held"), "{body}");
        assert_eq!(ask("GET /rig/speech-hold").unwrap().0, "200 OK");
        assert!(ask("POST /rig/speech-hold/maybe").is_none());
        assert_eq!(ask("POST /rig/esc").unwrap().0, "503 Service Unavailable");
    }

    /// #1481: `POST /rig/speech-stall/on` stops the speech stand-in's reading and `/off` lets it
    /// read again; a press takes a hold of 1 ms to a minute, and nothing else.
    #[test]
    fn the_rig_stalls_speech_and_holds_a_press() {
        let post = |path: &str| format!("POST {path} HTTP/1.1\r\ncontent-length: 0\r\n\r\n");
        let (status, body) = panel_request(&post("/rig/speech-stall/on"), None).unwrap();
        assert_eq!(
            (status, body.as_str()),
            ("202 Accepted", r#"{"speech_stalls":true}"#)
        );
        let (_, body) = panel_request(&post("/rig/speech-stall/off"), None).unwrap();
        assert_eq!(body, r#"{"speech_stalls":false}"#);
        assert!(!SPEECH_STALL.load(std::sync::atomic::Ordering::SeqCst));
        assert!(panel_request(&post("/rig/speech-stall/maybe"), None).is_none());
        // With no app there is nothing to press: the request is still the press's.
        let (status, _) = panel_request(&post("/rig/press/9000"), None).unwrap();
        assert_eq!(status, "503 Service Unavailable");
        for bad in ["0", "60001", "long"] {
            assert!(panel_request(&post(&format!("/rig/press/{bad}")), None).is_none());
        }
    }

    /// #1511: `POST /rig/speech-pace/<ms>` takes a whole number of ms up to 5 s; through the app's
    /// own Speechmatics client, a paced session reads every message with a rest after each, and
    /// still answers.
    #[test]
    fn the_rig_paces_speech_and_it_still_answers() {
        use hyperme_core::traits::{LiveSession, SpeechProvider};
        static FAULT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        let post = |path: &str| format!("POST {path} HTTP/1.1\r\ncontent-length: 0\r\n\r\n");
        for bad in ["5001", "-1", "slow", ""] {
            let (status, _) =
                panel_request(&post(&format!("/rig/speech-pace/{bad}")), None).unwrap();
            assert_eq!(status, "400 Bad Request", "{bad}");
        }
        let (status, body) = panel_request(&post("/rig/speech-pace/20"), None).unwrap();
        assert_eq!(
            (status, body.as_str()),
            ("202 Accepted", r#"{"speech_pace_ms":20}"#)
        );
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        runtime.block_on(async {
            let speech = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let text = config_text(speech.local_addr().unwrap().port(), 9).unwrap();
            let mut scenario = scenario_in("/a".into(), "/b".into());
            scenario.speech.transcript = "slow words".into();
            tokio::spawn(stand_ins::serve_speech(
                speech,
                scenario.speech.clone(),
                &FAULT,
            ));
            let config =
                hyperme_core::config::Config::parse(&text, Path::new("config.toml")).unwrap();
            let keys = hyperme_platform::keychain::KeychainStore::in_memory("HyperMe");
            let providers = hyperme_providers::any::resolve(&config, &keys).unwrap();
            let mut session = providers.speech.open().await.unwrap();
            let began = std::time::Instant::now();
            // 3 s of sound: 30 messages of 100 ms.
            session.send_audio(&[0; 72_000]).await.unwrap();
            assert_eq!(session.finish().await.unwrap().text, "slow words");
            assert!(began.elapsed() >= Duration::from_millis(600));
        });
        let (_, body) = panel_request(&post("/rig/speech-pace/0"), None).unwrap();
        assert_eq!(body, r#"{"speech_pace_ms":0}"#);
    }

    /// Spec 1049 AC-7, through the app's own Speechmatics client: the stand-in answers its
    /// `transcripts` one a session, in turn, then `transcript`; while its fault is on a session
    /// fails, with no transcript used up, and once cleared the next session gets the next one
    /// (a dictation that failed, then its Retry).
    #[test]
    fn the_speech_stand_in_answers_in_turn_and_fails_while_faulted() {
        use hyperme_core::traits::{LiveSession, SpeechProvider};
        // The fault of this test alone: the process's is another test's to turn on.
        static FAULT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        runtime.block_on(async {
            let speech = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let text = config_text(speech.local_addr().unwrap().port(), 9).unwrap();
            let mut scenario = scenario_in("/a".into(), "/b".into());
            scenario.speech.transcripts = vec!["first words".into(), "second words".into()];
            scenario.speech.transcript = "after the list".into();
            tokio::spawn(stand_ins::serve_speech(
                speech,
                scenario.speech.clone(),
                &FAULT,
            ));
            let config =
                hyperme_core::config::Config::parse(&text, Path::new("config.toml")).unwrap();
            let keys = hyperme_platform::keychain::KeychainStore::in_memory("HyperMe");
            let providers = hyperme_providers::any::resolve(&config, &keys).unwrap();
            let heard = async || {
                let mut session = providers.speech.open().await.unwrap();
                session.send_audio(&[0; 480]).await.unwrap();
                session.finish().await.map(|t| t.text)
            };
            assert_eq!(heard().await.unwrap(), "first words");
            FAULT.store(true, std::sync::atomic::Ordering::SeqCst);
            let failed = heard().await.unwrap_err();
            assert!(failed.message.contains("rig's speech fault"), "{failed:?}");
            FAULT.store(false, std::sync::atomic::Ordering::SeqCst);
            assert_eq!(heard().await.unwrap(), "second words");
            assert_eq!(heard().await.unwrap(), "after the list");
        });
    }

    /// Spec 1049 AC-7: `POST /rig/todo-read-fault/on` makes To do's reads fail and `/off` lets
    /// them through again; any other state is not the fault's.
    #[test]
    fn the_rig_fails_the_todo_read_until_cleared() {
        let post = |path: &str| format!("POST {path} HTTP/1.1\r\ncontent-length: 0\r\n\r\n");
        let (status, body) = panel_request(&post("/rig/todo-read-fault/on"), None).unwrap();
        assert_eq!(
            (status, body.as_str()),
            ("202 Accepted", r#"{"todo_read_fails":true}"#)
        );
        assert!(todo_read_fails());
        let (_, body) = panel_request(&post("/rig/todo-read-fault/off"), None).unwrap();
        assert_eq!(body, r#"{"todo_read_fails":false}"#);
        assert!(!todo_read_fails());
        assert!(panel_request(&post("/rig/todo-read-fault/maybe"), None).is_none());
    }

    /// #1485: `POST /rig/hold-loop/<ms>` takes a whole number of ms up to a minute, and one block of
    /// sound is held for it.
    #[test]
    fn the_rig_takes_a_hold_of_the_recording_loop() {
        let post = |path: &str| format!("POST {path} HTTP/1.1\r\ncontent-length: 0\r\n\r\n");
        for bad in ["60001", "-1", "soon"] {
            let (status, _) = panel_request(&post(&format!("/rig/hold-loop/{bad}")), None).unwrap();
            assert_eq!(status, "400 Bad Request", "{bad}");
        }
        let (status, body) = panel_request(&post("/rig/hold-loop/50"), None).unwrap();
        assert_eq!(
            (status, body.as_str()),
            ("202 Accepted", r#"{"hold_loop_ms":50}"#)
        );
        let started = std::time::Instant::now();
        hold_loop_now();
        assert!(started.elapsed() >= Duration::from_millis(50));
        assert_eq!(HOLD_LOOP.load(std::sync::atomic::Ordering::SeqCst), 0);
    }

    /// #1266: `POST /rig/hold-main/<ms>` takes a whole number of ms up to 5000 and nothing else, and
    /// with no app there is no key state to tell. `POST /rig/keep-pasting/<ms>` is taken by one paste.
    #[test]
    fn the_rig_takes_a_hold_of_the_main_thread() {
        let post = |path: &str| format!("POST {path} HTTP/1.1\r\ncontent-length: 0\r\n\r\n");
        let (status, body) = panel_request(&post("/rig/hold-main/2000"), None).unwrap();
        assert_eq!(
            (status, body.as_str()),
            ("202 Accepted", r#"{"hold_main_ms":2000}"#)
        );
        for bad in ["5001", "-1", "soon"] {
            let (status, _) = panel_request(&post(&format!("/rig/hold-main/{bad}")), None).unwrap();
            assert_eq!(status, "400 Bad Request", "{bad}");
        }
        panel_request(&post("/rig/hold-main/0"), None).unwrap();
        let (status, _) = panel_request(&post("/rig/keep-pasting/15001"), None).unwrap();
        assert_eq!(status, "400 Bad Request");
        let (status, _) = panel_request(&post("/rig/keep-pasting/8000"), None).unwrap();
        assert_eq!(status, "202 Accepted");
        assert_eq!(keep_pasting(), Duration::from_secs(8));
        assert_eq!(keep_pasting(), Duration::ZERO, "taken once");
        for state in ["key-state", "paste-key"] {
            let ask = format!("GET /rig/{state} HTTP/1.1\r\n\r\n");
            let (status, _) = panel_request(&ask, None).unwrap();
            assert_eq!(status, "503 Service Unavailable", "{state}");
        }
    }

    /// Issue 561 (spec 1049 AC-10): `POST /rig/panels-key/native` and `/pill` make the rig say
    /// that panel is key, `/off` gives the answer back to AppKit; any other state is not the
    /// seam's.
    #[test]
    fn the_rig_says_which_panel_is_key_until_off() {
        let post = |path: &str| format!("POST {path} HTTP/1.1\r\ncontent-length: 0\r\n\r\n");
        let (status, body) = panel_request(&post("/rig/panels-key/native"), None).unwrap();
        assert_eq!(
            (status, body.as_str()),
            ("202 Accepted", r#"{"panels_key":"native"}"#)
        );
        assert_eq!(panels_key(), Some((false, true)));
        panel_request(&post("/rig/panels-key/pill"), None).unwrap();
        assert_eq!(panels_key(), Some((true, false)));
        let (_, body) = panel_request(&post("/rig/panels-key/off"), None).unwrap();
        assert_eq!(body, r#"{"panels_key":"off"}"#);
        assert_eq!(panels_key(), None);
        assert!(panel_request(&post("/rig/panels-key/both"), None).is_none());
        assert_eq!(panels_key(), None);
    }

    /// #1455: `POST /rig/hold-history/on` keeps the next page of History back, one page only, until
    /// `/off`; `GET /rig/hold-history` says when it is held. Never let go, it ends by itself.
    #[test]
    fn the_rig_holds_one_page_of_history_until_let_go() {
        let post = |path: &str| format!("POST {path} HTTP/1.1\r\ncontent-length: 0\r\n\r\n");
        let held = || {
            panel_request("GET /rig/hold-history HTTP/1.1\r\n\r\n", None)
                .unwrap()
                .1
        };
        hold_history_page(); // Not asked for: it does not wait.
        let (status, body) = panel_request(&post("/rig/hold-history/on"), None).unwrap();
        assert_eq!(
            (status, body.as_str()),
            ("202 Accepted", r#"{"hold_history":true}"#)
        );
        assert_eq!(held(), r#"{"held":false}"#);
        let page = std::thread::spawn(hold_history_page);
        for _ in 0..500 {
            if held() == r#"{"held":true}"# {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(held(), r#"{"held":true}"#);
        hold_history_page(); // Another page meanwhile goes through.
        assert!(!page.is_finished());
        let (_, body) = panel_request(&post("/rig/hold-history/off"), None).unwrap();
        assert_eq!(body, r#"{"hold_history":false}"#);
        page.join().unwrap();
        assert_eq!(held(), r#"{"held":false}"#);
        assert!(panel_request(&post("/rig/hold-history/maybe"), None).is_none());

        let hold = std::sync::atomic::AtomicU8::new(1);
        hold_while(&hold, Duration::from_millis(40));
        assert_eq!(hold.load(std::sync::atomic::Ordering::SeqCst), 0);
    }

    /// Spec 12 AC-97: the next Forget is kept back, one only, until `/off`; and an answer stays in until
    /// `/off`, with a Forget that waits for it told.
    #[test]
    fn the_rig_holds_a_forget_and_an_answer_until_let_go() {
        let says = |line: &str| {
            let request = format!("{line} HTTP/1.1\r\ncontent-length: 0\r\n\r\n");
            panel_request(&request, None).map(|(_, body)| body)
        };
        let soon = |line: &str, body: &str| {
            for _ in 0..500 {
                if says(line).as_deref() == Some(body) {
                    return;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            panic!("{line} never said {body}");
        };
        hold_forget(); // Not asked for: it does not wait.
        let on = says("POST /rig/hold-forget/on").unwrap();
        assert_eq!(on, r#"{"hold_forget":true}"#);
        let forget = std::thread::spawn(hold_forget);
        soon("GET /rig/hold-forget", r#"{"held":true}"#);
        says("POST /rig/hold-forget/off").unwrap();
        forget.join().unwrap();
        soon("GET /rig/hold-forget", r#"{"held":false}"#);
        assert!(says("POST /rig/hold-forget/maybe").is_none());

        let on = says("POST /rig/hold-answer/on").unwrap();
        assert_eq!(on, r#"{"hold_answer":true}"#);
        soon("GET /rig/hold-answer", r#"{"forget_waits":false}"#);
        let closes = || crate::door::DOOR.close_here(|| {}, Duration::from_secs(60));
        let forget = std::thread::spawn(move || closes().is_some());
        soon("GET /rig/hold-answer", r#"{"forget_waits":true}"#);
        let off = says("POST /rig/hold-answer/off").unwrap();
        assert_eq!(off, r#"{"hold_answer":false}"#);
        assert!(forget.join().unwrap());
        soon("GET /rig/hold-answer", r#"{"forget_waits":false}"#);
        assert!(says("POST /rig/hold-answer/maybe").is_none());
    }

    /// Spec 1049 AC-7 (slice 5): `POST /rig/chat-read-fault/on` makes Chat's reads fail and
    /// `/off` lets them through again; any other state is not the fault's.
    #[test]
    fn the_rig_fails_the_chat_read_until_cleared() {
        let post = |path: &str| format!("POST {path} HTTP/1.1\r\ncontent-length: 0\r\n\r\n");
        let (status, body) = panel_request(&post("/rig/chat-read-fault/on"), None).unwrap();
        assert_eq!(
            (status, body.as_str()),
            ("202 Accepted", r#"{"chat_read_fails":true}"#)
        );
        assert!(chat_read_fails());
        let (_, body) = panel_request(&post("/rig/chat-read-fault/off"), None).unwrap();
        assert_eq!(body, r#"{"chat_read_fails":false}"#);
        assert!(!chat_read_fails());
        assert!(panel_request(&post("/rig/chat-read-fault/maybe"), None).is_none());
    }

    /// Spec 1049 AC-2 (slice 1's part, section 9 "Driving the panel"): an end to end test's event
    /// reaches Rust as Swift's would, through `quick_panel::decode`; what is not an event is
    /// refused with the reason; with no panel yet the answer says so and echoes what Rust read;
    /// a click on Hyper waits for the app's handle; any other request is not the panel's.
    #[test]
    fn the_rig_injects_the_panels_events() {
        let post = |path: &str, body: &str| {
            format!(
                "POST {path} HTTP/1.1\r\ncontent-length: {}\r\n\r\n{body}",
                body.len()
            )
        };
        let (status, body) = panel_request(&post("/rig/panel/2", r#"{"n":1}"#), None).unwrap();
        assert_eq!(status, "409 Conflict");
        let body: serde_json::Value = serde_json::from_str(&body).unwrap();
        assert_eq!(
            body,
            serde_json::json!({"event": {"event": "tab", "n": 1}, "delivered": false, "why": "no panel"})
        );
        let (status, _) = panel_request(&post("/rig/panel/12", ""), None).unwrap();
        assert_eq!(status, "409 Conflict");
        // #1176: a test's edit and ↵ need not say which text of the box they are made on.
        for (path, body) in [
            ("/rig/panel/3", r#"{"text":"hi","caret":2}"#),
            ("/rig/panel/4", r#"{"text":"hi","repeat":false}"#),
        ] {
            let (status, _) = panel_request(&post(path, body), None).unwrap();
            assert_eq!(status, "409 Conflict", "{path} {body}");
        }
        for (path, body) in [
            ("/rig/panel/2", r#"{"n":7}"#),
            ("/rig/panel/99", "{}"),
            ("/rig/panel/x", "{}"),
            ("/rig/panel/1", r#"{"row_id":"r"}"#),
        ] {
            let (status, answer) = panel_request(&post(path, body), None).unwrap();
            assert_eq!(status, "400 Bad Request", "{path} {body}");
            assert!(answer.contains("error"), "{answer}");
        }
        let (status, _) = panel_request(&post("/rig/bubble-click", ""), None).unwrap();
        assert_eq!(status, "503 Service Unavailable");
        // Spec 1049 AC-10b: the shortcut's press, too, waits for the app's handle.
        let (status, _) = panel_request(&post("/rig/shortcut", ""), None).unwrap();
        assert_eq!(status, "503 Service Unavailable");
        assert_eq!(panel_request("GET /rig/marks HTTP/1.1\r\n\r\n", None), None);
        assert_eq!(
            panel_request(&post("/v1/chat/completions", "{}"), None),
            None
        );
    }

    /// #1142: `POST /rig/clock-ahead/<ms>` moves the app's wall clock ahead by that much and 0
    /// sets it back; anything but a whole number of milliseconds up to a day is refused. The clock
    /// is the process's own, so a test that moves it holds `clock::MOVING` (review of #1322).
    #[test]
    fn the_rig_sets_the_wall_clock_ahead() {
        let _moving = clock::MOVING.lock().unwrap_or_else(|p| p.into_inner());
        let before = crate::runtime::unix_ms();
        let (status, body) =
            panel_request("POST /rig/clock-ahead/3600000 HTTP/1.1\r\n\r\n", None).unwrap();
        assert_eq!((status, body.as_str()), ("200 OK", r#"{"ahead":3600000}"#));
        assert!(crate::runtime::unix_ms() >= before + 3_600_000);
        panel_request("POST /rig/clock-ahead/0 HTTP/1.1\r\n\r\n", None).unwrap();
        assert!(crate::runtime::unix_ms() < before + 3_600_000);
        for bad in ["-5", "1.5", "", "soon", "86400001", "18446744073709551615"] {
            let request = format!("POST /rig/clock-ahead/{bad} HTTP/1.1\r\n\r\n");
            assert_eq!(
                panel_request(&request, None).unwrap().0,
                "400 Bad Request",
                "{bad:?}"
            );
        }
    }

    /// Spec 1049 AC-10a, Q-8: `GET /rig/panel-selection` with no native panel showing says so,
    /// never a selection, so the e2e's check before ⌘↑ cannot pass on a panel that is gone.
    #[test]
    fn the_panel_selection_with_no_panel_says_none_is_open() {
        let (status, body) =
            panel_request("GET /rig/panel-selection HTTP/1.1\r\n\r\n", None).unwrap();
        assert_eq!(status, "409 Conflict");
        assert_eq!(body, r#"{"open":false}"#);
    }

    /// Spec 1049 slice 6 (AC-6, AC-6a, R-8): under a scenario the panel's notes are kept in
    /// order, each with the wall clock's Unix ms, and `GET /rig/panel-log` answers them as a JSON
    /// array, as the live job reads them; without a scenario nothing is kept.
    #[test]
    fn the_rig_keeps_the_panels_notes_in_order() {
        note_panel(PanelNote::Closed);
        let home = Home::new("panel-notes");
        let _forced = forced::scenario(scenario_in(home.0.join("data"), home.0.join("logs")));
        note_panel(PanelNote::Placed {
            side: "up_right".to_owned(),
            dragging: true,
        });
        note_panel(PanelNote::HyperSide {
            open: true,
            side: Some("up_right".to_owned()),
        });
        note_panel(PanelNote::Place {
            x: 10.0,
            y: 20.0,
            w: 420.0,
            h: 520.0,
            hop: true,
        });
        note_panel(PanelNote::DragEnded);
        note_panel(PanelNote::HyperMoved);
        note_panel(PanelNote::Closed);
        note_panel(PanelNote::Draft {
            x: 302.0,
            y: 100.0,
            w: 420.0,
            h: 520.0,
        });
        let (status, body) = panel_request("GET /rig/panel-log HTTP/1.1\r\n\r\n", None).unwrap();
        assert_eq!(status, "200 OK");
        let notes: Vec<serde_json::Value> = serde_json::from_str(&body).unwrap();
        let whats: Vec<&str> = notes.iter().map(|n| n["what"].as_str().unwrap()).collect();
        assert_eq!(
            whats,
            [
                "placed",
                "hyper_side",
                "place",
                "drag_ended",
                "hyper_moved",
                "closed",
                "draft"
            ],
            "no scenario: the first close is not kept"
        );
        assert_eq!(notes[0]["side"], "up_right");
        assert_eq!(notes[0]["dragging"], true);
        assert_eq!(notes[1]["open"], true);
        assert_eq!(notes[1]["side"], "up_right");
        assert_eq!(notes[2]["w"], 420.0);
        assert_eq!(notes[2]["hop"], true);
        assert_eq!(
            (&notes[6]["x"], &notes[6]["w"]),
            (&302.0.into(), &420.0.into())
        );
        let at: Vec<u64> = notes.iter().map(|n| n["at"].as_u64().unwrap()).collect();
        assert!(at.windows(2).all(|w| w[0] <= w[1]), "{at:?}");
        assert!(at[0] > 1_700_000_000_000, "Unix ms: {}", at[0]);
    }

    /// Spec 1049 slice 3 (AC-8): `POST /rig/key/<keys>` names the panel keys of 5.4, in order,
    /// each the key the card-key holder would hand the panel; a name that is no panel key (Esc
    /// included, which the runtime handles) or none at all is refused with the reason, and with
    /// no panel open the answer says the keys reached none.
    #[test]
    fn the_rig_sends_the_panel_keys_in_order() {
        use hyperme_platform::card_keys::CardKey;
        assert_eq!(
            rig_keys(
                "down,return,return,cmd-z,shift-return,cmd-return,cmd-up,cmd-1,cmd-2,cmd-3,up"
            )
            .unwrap(),
            [
                CardKey::Down,
                CardKey::Return,
                CardKey::Return,
                CardKey::CmdZ,
                CardKey::ShiftReturn,
                CardKey::CmdReturn,
                CardKey::CmdUp,
                CardKey::CmdDigit(1),
                CardKey::CmdDigit(2),
                CardKey::CmdDigit(3),
                CardKey::Up,
            ]
        );
        for names in ["escape", "", "return,", "cmd-4", "Return"] {
            assert!(rig_keys(names).is_err(), "{names:?}");
        }
        let post = |path: &str| format!("POST {path} HTTP/1.1\r\ncontent-length: 0\r\n\r\n");
        let (status, body) = panel_request(&post("/rig/key/down,return"), None).unwrap();
        assert_eq!(status, "409 Conflict");
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&body).unwrap(),
            serde_json::json!({"keys": ["down", "return"], "delivered": false, "why": "no panel"})
        );
        let (status, body) = panel_request(&post("/rig/key/return,escape"), None).unwrap();
        assert_eq!(status, "400 Bad Request");
        assert!(body.contains("escape"), "{body}");
    }

    /// Spec 1049 AC-10a ("with the rig's clock"), #1107: `HYPERME_RIG_SHEET_IDLE_MS` sets the
    /// sheet's quiet time only as whole milliseconds above zero; anything else keeps two minutes.
    #[test]
    fn the_rig_sets_the_sheet_s_quiet_time_in_milliseconds() {
        assert_eq!(
            sheet_idle_from(Some("1500")),
            Some(Duration::from_millis(1500))
        );
        for value in [None, Some(""), Some("0"), Some("-5"), Some("2s")] {
            assert_eq!(sheet_idle_from(value), None, "{value:?}");
        }
    }

    /// Spec 1049 AC-8 (Reply and Join, "the rig records the URL opened"): under a scenario the
    /// one place the app opens a web address (`tasks_open_meeting`, which Reply goes through too)
    /// records it instead of opening a browser, and `GET /rig/opened` answers every recorded
    /// address in order; without a scenario nothing is recorded, so the caller opens it.
    #[test]
    fn the_rig_records_each_address_the_app_opens() {
        let url = "https://meet.example.com/rig-unit-recorded";
        assert!(!record_opened(url), "no scenario: not recorded");
        let home = Home::new("opened");
        let _forced = forced::scenario(scenario_in(home.0.join("data"), home.0.join("logs")));
        assert_eq!(crate::tasks::tasks_open_meeting(url.to_owned()), Ok(()));
        assert!(record_opened(
            "https://mail.google.com/mail/u/0/#all/rig-unit"
        ));
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let body = runtime.block_on(async {
            use tokio::io::{AsyncReadExt, AsyncWriteExt};
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let port = listener.local_addr().unwrap().port();
            tokio::spawn(stand_ins::serve_cleanup(
                listener,
                scenario_in(home.0.join("data"), home.0.join("logs")).cleanup,
            ));
            let mut tcp = tokio::net::TcpStream::connect(("127.0.0.1", port))
                .await
                .unwrap();
            tcp.write_all(b"GET /rig/opened HTTP/1.1\r\n\r\n")
                .await
                .unwrap();
            let mut answer = String::new();
            tcp.read_to_string(&mut answer).await.unwrap();
            answer.split_once("\r\n\r\n").unwrap().1.to_owned()
        });
        let opened: Vec<String> = serde_json::from_str(&body).unwrap();
        let at = opened
            .iter()
            .position(|u| u == url)
            .expect("Join's address");
        assert_eq!(
            opened.get(at + 1).map(String::as_str),
            Some("https://mail.google.com/mail/u/0/#all/rig-unit"),
            "{opened:?}"
        );
    }

    /// Spec 1049 AC-7 (an overdue task, and twelve rows): a scenario's `[[tasks]]` are in the
    /// task store before the app opens it, through the store's own `add`: one with `due_days`
    /// due that many days from the app's today and planned for no day, the others planned for
    /// today. They read as documented in a scenario.
    #[test]
    fn a_scenario_seeds_its_tasks() {
        use hyperme_core::tasks::TaskStore;
        let scenario: Scenario = toml::from_str(
            "data_dir = \"/a\"\nlogs_dir = \"/b\"\n[speech]\ntranscript = \"x\"\n[cleanup]\ntext = \"y\"\n\
             [[tasks]]\ntitle = \"Call the bank\"\ndue_days = -2\n[[tasks]]\ntitle = \"Water the plants\"\n",
        )
        .unwrap();
        let home = Home::new("seed-tasks");
        let config = config_text(1, 2).unwrap();
        seed_tasks(&home.0, &config, &scenario.tasks).unwrap();
        let rules = hyperme_core::config::Config::parse(&config, Path::new("config.toml"))
            .unwrap()
            .tasks
            .day_rules();
        let (today, _) = crate::tasks::today_of(
            &hyperme_platform::presence::MacClock,
            &rules,
            time::UtcDateTime::now(),
        );
        let store =
            hyperme_platform::task_store::SqliteTaskStore::open(&home.0.join("hyperme.sqlite3"))
                .unwrap();
        let mut open = tauri::async_runtime::block_on(store.open()).unwrap();
        open.sort_by_key(|t| t.id);
        let seen: Vec<_> = open
            .iter()
            .map(|t| (t.title.as_str(), t.day, t.due.map(|d| d.date)))
            .collect();
        assert_eq!(
            seen,
            [
                ("Call the bank", None, Some(today - time::Duration::days(2))),
                ("Water the plants", Some(today), None),
            ]
        );
        seed_tasks(&home.0, &config, &[]).unwrap();
    }

    /// Spec 1049 AC-8 ("a new reply on that thread"): `POST /rig/google/reply/<thread>` adds the
    /// reply through the running stand-in, and says 404 when no seed took it (a thread no seed
    /// holds; another test's stand-in may be running); a request that names no thread is not the
    /// reply's.
    #[test]
    fn a_reply_needs_a_seeded_thread() {
        let post = |path: &str| format!("POST {path} HTTP/1.1\r\ncontent-length: 0\r\n\r\n");
        let (status, body) =
            panel_request(&post("/rig/google/reply/thread-in-no-seed"), None).unwrap();
        assert_eq!(status, "404 Not Found");
        assert_eq!(body, r#"{"accounts":0,"thread":"thread-in-no-seed"}"#);
        assert!(panel_request(&post("/rig/google/reply/"), None).is_none());
    }

    /// Issue #1138: `POST /rig/github/reopen/<owner>/<repo>/<number>` names the issue as the
    /// stand-in does, and says 404 with no stand-in GitHub server holding it closed; a path that
    /// names no issue is not the reopen's.
    #[test]
    fn a_reopen_names_one_issue() {
        let post = |path: &str| format!("POST {path} HTTP/1.1\r\ncontent-length: 0\r\n\r\n");
        let (status, body) =
            panel_request(&post("/rig/github/reopen/no-such/repo/7"), None).unwrap();
        assert_eq!(status, "404 Not Found");
        assert_eq!(body, r#"{"reopened":"no-such/repo#7"}"#);
        assert!(panel_request(&post("/rig/github/reopen/repo/7"), None).is_none());
        assert!(panel_request(&post("/rig/github/reopen/o/r/x"), None).is_none());
    }

    /// Spec 975 AC-16a (R-16, R-17): without a scenario the app's handle is not kept, so there is
    /// no `/rig/marks`; until it is kept, `/rig/marks` has nothing to answer (503).
    #[test]
    fn marks_need_a_scenario() {
        assert!(!keeps_app());
        assert_eq!(marks(None), None);
        let home = Home::new("marks");
        let _forced = forced::scenario(scenario_in(home.0.join("data"), home.0.join("logs")));
        assert!(keeps_app());
        let main = include_str!("main.rs");
        assert_eq!(main.matches(concat!("rig::", "keep_app(")).count(), 1);
        let rig = include_str!("rig.rs");
        assert_eq!(rig.matches(concat!("APP", ".set(")).count(), 1);
    }

    /// Spec 975 R-8a (its count; the delay by kind is slice 5's, AC-9a): the rig's first config
    /// gives each task a model id of its own, the stand-in lists them, and `GET /rig/requests`
    /// counts the completions by the model each named.
    #[test]
    fn the_cleanup_stand_in_counts_each_kind() {
        use hyperme_core::config::Task;
        let text = config_text(41001, 41002).unwrap();
        let config = hyperme_core::config::Config::parse(&text, Path::new("config.toml")).unwrap();
        for task in Task::ALL {
            assert_eq!(config.task(task).model, task_model(task), "{task:?}");
        }
        assert_eq!(config.cleanup.model, "rig");
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        runtime.block_on(async {
            use tokio::io::{AsyncReadExt, AsyncWriteExt};
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let port = listener.local_addr().unwrap().port();
            tokio::spawn(stand_ins::serve_cleanup(
                listener,
                Cleanup {
                    text: "words".to_owned(),
                    replies: Vec::new(),
                    limited: false,
                    fallback: None,
                    too_long: None,
                    limited_has: None,
                },
            ));
            let send = |request: String| async move {
                let mut tcp = tokio::net::TcpStream::connect(("127.0.0.1", port))
                    .await
                    .unwrap();
                tcp.write_all(request.as_bytes()).await.unwrap();
                let mut answer = String::new();
                tcp.read_to_string(&mut answer).await.unwrap();
                answer.split_once("\r\n\r\n").unwrap().1.to_owned()
            };
            let post = |model: &str| {
                let body = serde_json::json!({"model": model, "messages": []}).to_string();
                format!(
                    "POST /v1/chat/completions HTTP/1.1\r\ncontent-length: {}\r\n\r\n{body}",
                    body.len()
                )
            };
            // The counts are the process's; another test's stand-in may count `rig` meanwhile,
            // so only the task models are compared, from before to after.
            let counts = || async {
                let counts: serde_json::Value =
                    serde_json::from_str(&send("GET /rig/requests HTTP/1.1\r\n\r\n".into()).await)
                        .unwrap();
                ["rig-commands", "rig-chat", "rig-email"]
                    .map(|model| counts[model].as_u64().unwrap_or(0))
            };
            let before = counts().await;
            for model in ["rig", "rig-chat", "rig-chat", "rig-email"] {
                send(post(model)).await;
            }
            let after = counts().await;
            assert_eq!(
                [0, 1, 2].map(|i| after[i] - before[i]),
                [0, 2, 1],
                "commands, chat, email"
            );
            let models = send("GET /v1/models HTTP/1.1\r\n\r\n".into()).await;
            for id in [
                "\"rig\"",
                "\"rig-commands\"",
                "\"rig-chat\"",
                "\"rig-email\"",
            ] {
                assert!(models.contains(id), "{models}");
            }
        });
    }

    /// Spec 1049 AC-10: a reply with `piece_ms` reaches the app's own cleanup client as a stream
    /// of one word a piece, paced, whose pieces join to the whole answer; without it, the same
    /// stand-in sends the answer in one piece.
    #[test]
    fn a_paced_reply_streams_a_word_at_a_time() {
        use hyperme_core::traits::CleanupProvider;
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        runtime.block_on(async {
            let cleanup = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let port = cleanup.local_addr().unwrap().port();
            let answer = "A leap year has 366 days, see https://docs.example.com/leap-years";
            let mut scenario = scenario_in("/a".into(), "/b".into());
            scenario.cleanup.replies = vec![Reply {
                system_has: String::new(),
                said_has: "leap".to_owned(),
                text: answer.to_owned(),
                piece_ms: 40,
            }];
            tokio::spawn(stand_ins::serve_cleanup(cleanup, scenario.cleanup.clone()));
            let text = config_text(1, port).unwrap();
            let config =
                hyperme_core::config::Config::parse(&text, Path::new("config.toml")).unwrap();
            let keys = hyperme_platform::keychain::KeychainStore::in_memory("HyperMe");
            let providers = hyperme_providers::any::resolve(&config, &keys).unwrap();
            let mut pieces = Vec::new();
            let began = std::time::Instant::now();
            providers
                .cleanup
                .clean("how long is a leap year", None, &mut |piece| {
                    pieces.push(piece.to_owned())
                })
                .await
                .unwrap();
            assert_eq!(pieces.concat(), answer);
            let words = answer.split_inclusive(' ').count();
            assert_eq!(pieces.len(), words, "{pieces:?}");
            assert!(began.elapsed() >= std::time::Duration::from_millis(40 * (words as u64 - 1)));
            let mut whole = Vec::new();
            providers
                .cleanup
                .clean("something else", None, &mut |piece| {
                    whole.push(piece.to_owned())
                })
                .await
                .unwrap();
            assert_eq!(whole, [scenario.cleanup.text.clone()]);
        });
    }

    /// Spec 1049 AC-10a: a seed task's `due_at` is due on that instant's local day at its local
    /// minute, the seconds dropped.
    #[test]
    fn a_seed_task_due_at_an_instant() {
        let offset = time::UtcOffset::from_hms(1, 0, 0).unwrap();
        // 2026-12-20 22:59:30 UTC is 23:59:30 at +01:00.
        let due = due_at_local(1_797_807_570, offset).unwrap();
        assert_eq!(due.date, time::macros::date!(2026 - 12 - 20));
        assert_eq!(due.time, Some(time::macros::time!(23:59)));
        let task: SeedTask =
            toml::from_str("title = \"Send the invoice\"\ndue_at = 1797807570\n").unwrap();
        assert_eq!(task.due_at, Some(1_797_807_570));
    }
}
