//! The dictation state machine (design.md, "The state machine").
//!
//! ```text
//! Idle -key down-> Recording -key up (held >= min) or max length-> Transcribing -final->
//!   Cleaning (skipped for short transcripts) -text or deadline-> Pasting -> Done -> Idle
//! Short hold or Esc before paste -> Cancelled -> Idle;  speech failure -> Failed -> Idle
//!
//! Hands-free (#167): Recording -tap, then key down within the double-tap window-> Locked
//!   -key down, Stop or max length-> Transcribing ...;  a tap with no second key down -> Cancelled
//! ```
//!
//! One async task owns all state. Platform callbacks send it [`Event`]s over a channel; it
//! reports each [`Status`] for the pill over another. Only one dictation runs at a time.

use std::future::Future;
use std::pin::{Pin, pin};
use std::sync::{Arc, Mutex, PoisonError};
use std::task::Poll;
use std::time::Duration;

use tokio::sync::{mpsc, watch};
use tokio::time::{Instant, sleep_until, timeout};

use crate::audio::{CAPTURE_RATE, Notch, WARNING_HEARD, WARNING_HZ, WARNING_LISTEN};
use crate::commands::handler::{Command, Commands, LeftOut, Ran};
use crate::commands::questions::{self, Asked, Question, Questions};
use crate::commands::refers::{Refers, refers};
use crate::commands::route::{Route, route};
use crate::config::{self, CleanupLevel, Config};
use crate::dictionary::Dictionary;
use crate::edit::{self, Answer, Length};
use crate::tone::AppStyle;
use crate::trace::{DictationTrace, Outcome};
use crate::traits::EditRecord;
use crate::traits::{
    CleanupProvider, DictationId, Error, ErrorKind, Focus, FocusInfo, History, Inserter,
    LiveSession, Microphone, Probe, Selection, Sound, Sounds, SpeechProvider, TextEditor,
};

/// The numbers the state machine needs from the config.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    /// R-5: a shorter hold is cancelled.
    pub min_hold: Duration,
    /// R-7: recording stops here and is processed.
    pub max_length: Duration,
    /// #167 AC-1: a key-down this soon after a tap locks recording (hands-free).
    pub double_tap: Duration,
    /// R-13: transcripts with fewer words skip cleanup.
    pub short_words: usize,
    /// R-12: after this, the raw transcript is used. A long one gets more ([`cleanup_deadline`]).
    pub cleanup_deadline: Duration,
    /// R-32: the start and stop sounds, and the warning before the maximum length.
    pub sounds: bool,
    /// Spec 93, R-1: the user's dictionary, applied to every final transcript. The app loads it
    /// from the `dictation.dictionary` file; empty by default.
    pub dictionary: Dictionary,
    /// Spec 93, R-5: above this many entries, the prompt carries only the relevant ones.
    pub prompt_cap: usize,
}

impl Settings {
    pub fn from_config(config: &Config) -> Self {
        Settings {
            min_hold: Duration::from_millis(config.dictation.min_hold_ms),
            max_length: Duration::from_secs(config.dictation.max_length_s),
            double_tap: Duration::from_millis(config.dictation.double_tap_ms),
            // P2-2: level `none` sends every dictation down the short path, with no model call.
            short_words: match config.cleanup.level {
                CleanupLevel::None => usize::MAX,
                CleanupLevel::Light | CleanupLevel::Medium => {
                    config.dictation.short_dictation_words as usize
                }
            },
            cleanup_deadline: Duration::from_millis(config.cleanup.deadline_ms),
            sounds: config.dictation.sounds,
            dictionary: Dictionary::default(),
            prompt_cap: config.dictation.dictionary_prompt_cap as usize,
        }
    }
}

/// The seconds counted down before the maximum length (R-7, #1233).
const COUNTDOWN_S: u64 = 10;
/// A shorter limit has no countdown: it would run through most of the dictation.
const SHORTEST_COUNTED: Duration = Duration::from_secs(30);

/// How much more sound than its window a tap may be followed by before it is over (#1485): the
/// microphone hands its sound over a little after it was said, and not evenly.
const TAP_SLACK: Duration = Duration::from_millis(200);

/// A key event's stamp this old when it is read is taken to be on another clock: no time rather
/// than a wrong one. Another clock is off by the Mac's uptime or its sleep, so by far more.
pub const OLDEST_STAMP: Duration = Duration::from_secs(5);

/// How long the audio that waits may take to go out: after the release, on top of the length
/// recorded (#1481), where it covers opening the session too, up to 35 s and as much for the
/// fallback; on a Retry, on top of twice the length and from the open session (#1511).
const SENDING: Duration = Duration::from_secs(75);

/// `sending` within [`SENDING`] and `more`; past it, a dropped connection.
async fn sent_in_time<T>(
    more: Duration,
    sending: impl Future<Output = Result<T, Error>>,
) -> Result<T, Error> {
    timeout(SENDING + more, sending).await.unwrap_or_else(|_| {
        Err(Error {
            kind: ErrorKind::Network,
            message: "the connection dropped: too slow for the audio".to_owned(),
        })
    })
}

/// R-12, #1233 AC-8 (owner, 22 December 2026): what a long dictation's cleanup may take past the
/// configured deadline: this much for each whole 100 words, and never more than the most, whatever
/// the maximum length. With the default 1500 ms the longest wait is 3250 ms.
const CLEANUP_MS_PER_100_WORDS: u64 = 250;
const CLEANUP_MOST_EXTRA_MS: u64 = 1_750;

/// The cleanup deadline of a transcript of `words` words.
fn cleanup_deadline(words: usize, base: Duration) -> Duration {
    let whole_hundreds = words - words % 100;
    base + crate::edit::grown(
        whole_hundreds,
        0,
        CLEANUP_MS_PER_100_WORDS,
        CLEANUP_MOST_EXTRA_MS,
    )
}

/// How the key is holding a recording (#167).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Hold {
    /// The key is down: its release stops recording, or is a tap.
    Held,
    /// A tap: a key-down before this moment locks recording, unless more samples than this were
    /// taken before it.
    Tapped(Instant, u64),
    /// Hands-free: the next key-down stops recording.
    Locked,
}

/// What the platform glue tells the state machine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// The dictation hotkey went down.
    KeyDown,
    /// The dictation hotkey went up, at a time nobody took (the ask box's microphone): now.
    KeyUp,
    /// The dictation hotkey went up, and when (R-5): by the system's own stamp, or when the listener
    /// read it if it has none to believe. That can only be late, which keeps a dictation.
    KeyUpAt(std::time::Instant),
    /// The optional command key went down (spec 27, R-1, R-26): a dictation like `KeyDown`'s,
    /// routed as a command without the name. Its key-up is the dictation key's.
    CommandKeyDown,
    /// When the key of the key-down just sent was pressed, by the system's own stamp on it
    /// (#1224 AC-10). Sent after that key-down, so the microphone never waits for it; it
    /// labels the trace, can only make a hold longer, and says whether a press read late is the
    /// second one of a double tap (R-5). A start with no key (the ask box's microphone) sends none.
    PressedAt(std::time::Instant),
    /// Esc, or the pill's ✕: cancel (R-6).
    Esc,
    /// The pill's stop button: stop a locked dictation and process it (#167 AC-4). Ignored
    /// otherwise.
    Stop,
    /// One captured frame of mono PCM16 at the speech provider's rate.
    Audio(Vec<i16>),
    /// Retry a dictation from its saved audio. `None`: the last failed dictation, from the
    /// pill or the menu (R-31); pasted if its app is still in front, else copied. `Some(id)`:
    /// that dictation, whatever its state, from Home (#98 R-16); always copied, since Home has
    /// focus, and its text replaced.
    Retry(Option<DictationId>),
    /// A click on the pill's Undo (#1486): the dictation just cancelled, from its saved audio;
    /// pasted if its app is still in front, else copied. Ignored for any other dictation.
    Undo(DictationId),
}

/// What the pill shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    Idle,
    Recording,
    /// Hands-free: recording goes on without the key held, until a key-down, the pill's stop
    /// button or the maximum length (#167).
    Locked,
    /// Recording goes on, and stops by itself in `left_s` seconds (R-7, #1233): sent once a
    /// second, from 10 to 1.
    Ending {
        left_s: u64,
        hands_free: bool,
    },
    Transcribing,
    Cleaning,
    Pasting,
    /// The text was pasted. `raw` when it is the raw transcript after a cleanup failure or the
    /// deadline (R-12, R-20). `via` names the fallback provider that answered, if one did
    /// (specs/96, R-27): "Pasted · via OpenAI".
    Done {
        raw: bool,
        via: Option<String>,
    },
    /// Short hold or Esc: nothing pasted.
    Cancelled,
    /// Esc once recording had ended (#1486): nothing pasted, the audio is kept, and the pill
    /// offers Undo for [`UNDO_FOR`].
    CancelledKept {
        id: DictationId,
    },
    /// R-14.
    NothingHeard,
    /// A key-down while a dictation is still being processed; it is ignored.
    StillWorking,
    /// A key-down while a password field has focus: nothing is recorded (R-17). The pill says
    /// "Not available in password fields".
    SecureInput,
    /// Nothing pasted; the message says why (R-19). With `retry`, the audio is saved and the
    /// pill and menu offer Retry (R-31).
    Failed {
        message: String,
        retry: bool,
    },
    /// A retry finished after the user left the app it was dictated into, so the text was
    /// copied to the clipboard instead of pasted (R-31).
    Copied {
        raw: bool,
    },
    /// Spec 151, R-22: a voice edit of the selection is being written ("Editing…").
    Editing,
    /// Spec 151, R-21: the selection was replaced in one paste ("Replaced · ⌘Z to undo"), by a
    /// fallback when `via` names one (R-26).
    Replaced {
        via: Option<String>,
    },
    /// Spec 151, R-18, R-19: focus moved or the text is read-only, so the edited text is shown
    /// in a card with Copy instead of pasted.
    Edited {
        text: String,
    },
    /// Spec 151, R-4: "Hyper, make this shorter" with nothing selected.
    SelectTextFirst,
    /// Spec 151, R-16: the model judged the instruction is not an edit; nothing changed.
    NotAnEdit,
    /// Spec 151, R-10: the selection is over the word limit; nothing was sent.
    SelectionTooLong {
        limit: u64,
    },
    /// Spec 27, R-18: the command is a question, handed to the question handler; the pill names
    /// the route ("Question") while it answers.
    Question,
    /// Spec 27: the question handler showed its answer.
    Answered,
    /// Spec 27, R-18: the command goes to the command handler; the pill names the route
    /// ("Action") while it works out what was meant.
    Action,
    /// Spec 27: the command handler took the command; its card follows once the dictation has
    /// ended. Also the question handler with a request for the agent (spec 922, R-2): its card
    /// is up, and the answer goes on there.
    Acted,
}

/// Voice edits of the selection (spec 151). Without them (an engine in a test), the engine
/// never reads the selection or routes a transcript, and every dictation takes the 0.1 path.
pub struct Edits {
    pub selection: Arc<dyn Selection>,
    pub config: config::Edit,
}

impl std::fmt::Debug for Edits {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Edits")
            .field("config", &self.config)
            .finish_non_exhaustive()
    }
}

impl Edits {
    /// Edits for `config` (R-33).
    pub fn from_config(config: &Config, selection: Arc<dyn Selection>) -> Edits {
        Edits {
            selection,
            config: config.edit.clone(),
        }
    }
}

/// How long Undo is offered after a cancel (#1486): the pill's notice goes after this.
pub const UNDO_FOR: Duration = Duration::from_secs(3);
/// What a click on the last moment of the notice may take to arrive here.
const UNDO_GRACE: Duration = Duration::from_millis(500);

/// A cancelled dictation that Undo gives back until `until` (#1486).
#[derive(Debug, Clone)]
struct Undoable {
    dictation: FailedDictation,
    until: Instant,
}

/// An edit that failed with its instruction and selection kept, for Retry (spec 151, R-27).
#[derive(Debug, Clone)]
struct FailedEdit {
    instruction: String,
    selection: String,
    probe: Probe,
    app: Option<String>,
    /// The history row the edit is kept in once it succeeds (R-28); discarded if it never does.
    history: Option<DictationId>,
    /// The speech transcript before the dictionary, for the history (spec 267, R-1).
    transcript: String,
    language: Option<String>,
    /// How the selection was read and how long it took, for the timing log (R-29).
    read: &'static str,
    read_ms: u64,
}

/// How an edit ended, for what [`run_edit`] keeps (R-20, R-28).
enum EditEnd {
    /// The edited text was pasted; the paste's own restore puts the clipboard back.
    Pasted(String),
    /// The edited text was shown with Copy (R-18, R-19).
    Shown(String),
    /// It failed, with this message, and is offered for Retry, which keeps its history row
    /// (R-27).
    Retry(String),
    /// Nothing to keep: cancelled, too long, not an edit, or a paste that failed.
    Dropped,
}

/// A dictation pasted into the app in front, for learning from the user's fixes and for the
/// dictionary's use counts (spec 93, D6, R-16). Stays in the app; never stored as it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pasted {
    /// What was pasted.
    pub text: String,
    /// The transcript it came from, after the dictionary: where heard forms are found.
    pub transcript: String,
    /// The app it was pasted into.
    pub app: Option<String>,
    /// The dictionary entries this dictation used, written as in the dictionary.
    pub used: Vec<String>,
    /// Substitutions the dictionary made (spec 235, R-1: Insights' fixes).
    pub replacements: usize,
    /// Samples of audio the dictation was made from, at the microphone's rate (spec 235,
    /// R-1: speaking time).
    pub audio_samples: u64,
}

/// The speech and cleanup providers one dictation uses.
#[derive(Debug)]
pub struct Providers<S, C> {
    pub speech: S,
    pub cleanup: C,
}

/// The providers in use, which Settings can replace while the app runs (specs/96-provider-
/// settings, R-8). The engine reads it once on key-down and keeps that pair for the whole
/// dictation, so a change never reaches one in progress (R-9).
pub type ProviderSwitch<S, C> = watch::Receiver<Arc<Providers<S, C>>>;

/// Providers that never change, for tools and tests with no Settings window.
pub fn fixed<S, C>(speech: S, cleanup: C) -> ProviderSwitch<S, C> {
    // The receiver keeps the last value after the sender is dropped.
    watch::channel(Arc::new(Providers { speech, cleanup })).1
}

/// Everything the state machine drives, one implementation per trait.
#[derive(Debug)]
pub struct Parts<M, S, C, I, F, H, N> {
    pub mic: M,
    pub providers: ProviderSwitch<S, C>,
    pub inserter: I,
    pub focus: F,
    pub history: H,
    pub sounds: N,
}

pub struct Engine<M, S, C, I, F, H, N> {
    parts: Parts<M, S, C, I, F, H, N>,
    settings: Settings,
    status: mpsc::UnboundedSender<Status>,
    /// The last dictation that failed with its audio saved, for Retry (R-31).
    failed: Option<FailedDictation>,
    /// The dictation just cancelled with its audio saved, while Undo is offered (#1486). A slot
    /// of its own, so Retry never pastes words the user cancelled.
    cancelled: Option<Undoable>,
    /// A dictionary saved in Settings, waiting for the next dictation (spec 93, R-10a).
    dictionary: DictionaryUpdates,
    /// The dictionary line of the last saved dictionary, given to the cleanup provider of each
    /// dictation, so it holds across a provider switch (spec 93, R-10a; specs/96, R-8).
    dictionary_line: Option<String>,
    /// The last saved dictionary's written forms, given to the speech provider of each
    /// dictation as words to expect (#1043, AC-7), like `dictionary_line`.
    speech_terms: Option<Vec<String>>,
    /// Where each pasted dictation is told (spec 93, D6).
    pasted: Option<mpsc::UnboundedSender<Pasted>>,
    /// Where a copy of each block of sound goes, for the level meter (#1485).
    sound: Option<mpsc::Sender<Vec<i16>>>,
    /// Voice edits (spec 151).
    edits: Option<Edits>,
    /// Questions (spec 27, R-13 "Read"; spec 271).
    questions: Option<Questions>,
    /// Commands (spec 27, slice 6).
    commands: Option<Commands>,
    /// The last edit that failed, for Retry (spec 151, R-27).
    failed_edit: Option<FailedEdit>,
    /// Until when a second press would have locked the tap that has just ended (R-5): one made by
    /// then may be read only now.
    tap_until: Option<Instant>,
}

/// Gives this dictation's providers the last saved dictionary (spec 93, R-10a; specs/96, R-8):
/// its line to the cleanup prompt, and its written forms to the speech provider as words to
/// expect (#1043, AC-7). Nothing is given until a dictionary is saved: the providers were built
/// with the one on disk.
fn hand_dictionary<S: SpeechProvider, C: CleanupProvider>(
    providers: &Providers<S, C>,
    line: Option<&str>,
    terms: Option<&[String]>,
) {
    if let Some(line) = line {
        providers.cleanup.set_dictionary(line);
    }
    if let Some(terms) = terms {
        providers.speech.set_terms(terms);
    }
}

/// Hands a changed dictionary to a running engine (spec 93, R-10a). The newest one wins; the
/// engine picks it up when the next dictation or retry starts, so a dictation in flight keeps
/// the dictionary it started with.
#[derive(Debug, Clone, Default)]
pub struct DictionaryUpdates(Arc<Mutex<Option<Dictionary>>>);

impl DictionaryUpdates {
    pub fn send(&self, dictionary: Dictionary) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(dictionary);
    }

    fn take(&self) -> Option<Dictionary> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).take()
    }
}

impl<M, S, C, I, F, H, N> std::fmt::Debug for Engine<M, S, C, I, F, H, N> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Engine")
            .field("settings", &self.settings)
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Clone)]
struct FailedDictation {
    id: DictationId,
    /// The app that was in front when it was dictated.
    app: Option<String>,
}

/// Tells the app of a pasted dictation, if it listens (spec 93, D6).
fn tell(
    to: Option<&mpsc::UnboundedSender<Pasted>>,
    text: &Text,
    app: Option<String>,
    audio_samples: u64,
) {
    if let Some(to) = to {
        let _ = to.send(Pasted {
            text: text.text.clone(),
            transcript: text.transcript.clone(),
            app,
            used: text.used.clone(),
            replacements: text.replacements,
            audio_samples,
        });
    }
}

/// How a dictation ended, for the run loop.
#[derive(Debug, PartialEq, Eq)]
enum Flow {
    Ended,
    /// The event channel closed: the app is quitting.
    Closed,
}

/// The outcome of waiting on a future while still listening for Esc.
enum Waited<T> {
    Done(T),
    Cancelled,
    Closed,
}

/// Why transcription and cleanup ended without text.
enum NoText {
    Cancelled,
    NothingHeard,
    Speech(Error),
    Closed,
}

/// The text to insert. Stage timings are on the dictation's trace (spec 182, R-13).
struct Text {
    text: String,
    /// The speech provider's transcript before the dictionary, kept in the history for
    /// benchmarks (spec 267, R-1).
    heard: String,
    /// The transcript after the dictionary, and the entries it used (spec 93, D6).
    transcript: String,
    used: Vec<String>,
    /// Substitutions the dictionary made (spec 235, R-1).
    replacements: usize,
    /// The raw transcript, after a cleanup failure or the deadline.
    raw: bool,
    language: Option<String>,
    /// The fallback provider that answered, by name (specs/96, R-27).
    via: Option<String>,
}

impl<M, S, C, I, F, H, N> Engine<M, S, C, I, F, H, N>
where
    M: Microphone + Send,
    S: SpeechProvider + Send + Sync,
    C: CleanupProvider + TextEditor + Send + Sync,
    I: Inserter + Send,
    F: FocusInfo + Send,
    H: History + Send,
    N: Sounds + Send,
{
    pub fn new(
        parts: Parts<M, S, C, I, F, H, N>,
        settings: Settings,
        status: mpsc::UnboundedSender<Status>,
    ) -> Self {
        Engine {
            parts,
            settings,
            status,
            failed: None,
            cancelled: None,
            dictionary: DictionaryUpdates::default(),
            dictionary_line: None,
            speech_terms: None,
            pasted: None,
            sound: None,
            edits: None,
            questions: None,
            commands: None,
            failed_edit: None,
            tap_until: None,
        }
    }

    /// Turns voice edits on (spec 151). Build them with [`Edits::from_config`].
    pub fn edits(&mut self, edits: Option<Edits>) {
        self.edits = edits;
    }

    /// Hands questions to `questions` (spec 27, spec 271). Build them with
    /// [`Questions::from_config`]. They are routed only where voice edits route, so they need edits on too.
    pub fn questions(&mut self, questions: Option<Questions>) {
        self.questions = questions;
    }

    /// Hands commands to `commands` (spec 27, slice 6). Build them with
    /// [`Commands::from_config`]. They are routed only where voice edits route, so they need edits on too.
    pub fn commands(&mut self, commands: Option<Commands>) {
        self.commands = commands;
    }

    /// Tells `to` of each dictation pasted (spec 93, D6): learning and use counts.
    pub fn tell_pasted(&mut self, to: mpsc::UnboundedSender<Pasted>) {
        self.pasted = Some(to);
    }

    /// Copies each block of a dictation's sound to `to` as it is taken (#1485); one that finds
    /// `to` full is not copied, so whoever reads it never holds a dictation back.
    pub fn tell_sound(&mut self, to: mpsc::Sender<Vec<i16>>) {
        self.sound = Some(to);
    }

    /// Where Settings sends a changed dictionary (spec 93, R-10a).
    pub fn dictionary_updates(&self) -> DictionaryUpdates {
        self.dictionary.clone()
    }

    /// Uses the newest saved dictionary, if one is waiting: substitution and the cleanup prompt.
    fn apply_dictionary_update(&mut self) {
        if let Some(dictionary) = self.dictionary.take() {
            self.dictionary_line = Some(dictionary.prompt_line(self.settings.prompt_cap));
            self.speech_terms = Some(dictionary.speech_terms());
            self.settings.dictionary = dictionary;
        }
    }

    /// Runs until the event channel closes.
    pub async fn run(mut self, mut events: mpsc::Receiver<Event>) {
        loop {
            // #1486 AC-3: once the notice is gone the dictation can no longer be undone.
            let undo_ends = self.cancelled.as_ref().map(|c| c.until);
            let event = tokio::select! {
                event = events.recv() => event,
                () = sleep_until(undo_ends.unwrap_or_else(Instant::now)), if undo_ends.is_some() => {
                    self.undo_over(None);
                    continue;
                }
            };
            let Some(event) = event else { break };
            // #1486 AC-7: nor once anything newer runs.
            match event {
                Event::KeyDown | Event::CommandKeyDown | Event::Retry(None) => self.undo_over(None),
                Event::Retry(Some(id)) => self.undo_over(Some(id)),
                _ => {}
            }
            if matches!(
                event,
                Event::KeyDown | Event::CommandKeyDown | Event::Retry(_) | Event::Undo(_)
            ) {
                self.apply_dictionary_update();
            }
            // Spec 151, R-27: Retry offers the last edit only until the next dictation starts.
            if matches!(event, Event::KeyDown | Event::CommandKeyDown)
                && let Some(id) = self.failed_edit.take().and_then(|f| f.history)
            {
                let _ = self.parts.history.discard(id);
            }
            let flow = match event {
                Event::KeyDown => self.dictate(&mut events, false).await,
                Event::CommandKeyDown => self.dictate(&mut events, true).await,
                Event::Retry(None) if self.failed_edit.is_some() => {
                    self.retry_edit(&mut events).await
                }
                Event::Retry(None) => self.retry(&mut events).await,
                Event::Undo(id) => self.undo(id, &mut events).await,
                Event::Retry(Some(id)) => self.retry_by_id(id, &mut events).await,
                Event::KeyUp
                | Event::KeyUpAt(_)
                | Event::PressedAt(_)
                | Event::Esc
                | Event::Stop
                | Event::Audio(_) => continue,
            };
            let _ = self.status.send(Status::Idle);
            if flow == Flow::Closed {
                return;
            }
        }
    }

    /// Undo is no longer offered (#1486). `retried`: that row's Retry in History was pressed, so
    /// the user wants its words: from now on it is kept as a failed dictation is.
    fn undo_over(&mut self, retried: Option<DictationId>) {
        let Some(kept) = self.cancelled.take() else {
            return;
        };
        let id = kept.dictation.id;
        let history = &mut self.parts.history;
        let ended = if retried == Some(id) {
            history.failed(id, "Cancelled")
        } else {
            history.undo_over(id)
        };
        // With history off this deletes it; what fails here goes at the next launch.
        if let Err(error) = ended {
            tracing::warn!("a cancelled dictation, its Undo over: {error}");
        }
    }

    /// One dictation; `command_key`: started with the command key, so it is a command whatever
    /// was said (spec 27, R-1).
    async fn dictate(&mut self, events: &mut mpsc::Receiver<Event>, command_key: bool) -> Flow {
        let Engine {
            parts,
            settings,
            status,
            failed,
            cancelled,
            dictionary_line,
            speech_terms,
            pasted,
            sound,
            edits,
            questions,
            commands,
            failed_edit,
            tap_until,
            ..
        } = self;
        let last_tap = tap_until.take();
        let Parts {
            mic,
            providers,
            inserter,
            focus,
            history,
            sounds,
        } = parts;
        let emit = |s: Status| {
            // The pill may be gone while the app quits; the dictation goes on regardless.
            let _ = status.send(s);
        };
        // R-17: never record while a password field has focus.
        if focus.secure_input() {
            emit(Status::SecureInput);
            return Flow::Ended;
        }
        let start = Instant::now();
        // Spec 182: the trace starts with the dictation; its spans replace the stage timings.
        let mut trace = DictationTrace::dictation();
        // R-8, R-9: the providers set at key-down serve this dictation start to end.
        let current = Arc::clone(&providers.borrow());
        let Providers { speech, cleanup } = &*current;
        hand_dictionary(
            &current,
            dictionary_line.as_deref(),
            speech_terms.as_deref(),
        );
        // R-1, R-2: capture, the speech session and the cleanup warm-up start together; the
        // state is Recording before either connection completes (AC-1). Capture starts before
        // the app lookup and the history entry, so neither adds to key-down latency (AC-2);
        // frames wait in the event channel until the loop below appends them.
        // Inside the trace's root, so the output's mute and restore join it (#1075).
        if let Err(error) = trace.in_scope(|| mic.start()) {
            trace.fail("microphone");
            emit(Status::Failed {
                message: format!("Microphone: {error}"),
                retry: false,
            });
            return Flow::Ended;
        }
        // The microphone is capturing now, so Recording goes out before the start sound (R-32):
        // `NSSound` holds this thread for 13 ms at the median and up to 77 ms (#441).
        emit(Status::Recording);
        if settings.sounds {
            sounds.play(Sound::Start);
        }
        // The send above woke the app's status task onto this worker's next slot, which other
        // workers cannot take: let it run before the blocking reads below (the frontmost app,
        // the history row), or the pill shows Recording only after them (review of #459).
        tokio::task::yield_now().await;
        // Spec 151, R-1: the selection is read on its own thread while recording, so key-down
        // to recording is untouched; only an edit waits for it.
        let probe = edits
            .as_ref()
            .map(|e| probe_selection(Arc::clone(&e.selection)));
        // R-11: the app the user is dictating into.
        let app = focus.frontmost_app();
        // R-18, R-31: audio goes to disk as it is captured. A history that cannot be written
        // does not stop the dictation; it only loses the retry.
        let id = history.begin(app.as_deref()).ok();
        if let Some(id) = id {
            trace.history_id(id);
        }
        // #1486 AC-3: the store gives a deleted dictation's number to the next one, so a failed one
        // that was deleted in History must not leave its Retry to this one.
        failed.take_if(|f| Some(f.id) == id);
        // Once: the longest length and a failed session stop it before the sound that waits is
        // taken (#1485).
        let mut stopped = false;
        let mut stop_mic = |mic: &mut M| {
            if std::mem::replace(&mut stopped, true) {
                return;
            }
            mic.stop();
            if settings.sounds {
                sounds.play(Sound::Stop);
            }
        };
        let fail_speech = |history: &mut H,
                           failed: &mut Option<FailedDictation>,
                           trace: &mut DictationTrace,
                           error: &Error| {
            trace.fail("speech");
            let retry = match id {
                Some(id) => {
                    let kept = history.failed(id, &error.message).is_ok();
                    if kept {
                        *failed = Some(FailedDictation {
                            id,
                            app: app.clone(),
                        });
                    }
                    kept
                }
                None => false,
            };
            emit(Status::Failed {
                message: format!("Speech: {error}"),
                retry,
            });
        };
        let discard = |history: &mut H| {
            if let Some(id) = id {
                let _ = history.discard(id);
            }
        };
        // #1486: Esc once recording has ended keeps the dictation for Undo. It is offered only
        // once the audio is kept (AC-6), and never for the command key, whose words are a command
        // and not text to paste (AC-4).
        let cancel = |history: &mut H, cancelled: &mut Option<Undoable>| {
            let kept = id.filter(|&id| !command_key && history.cancelled(id).is_ok());
            if let Some(id) = kept {
                *cancelled = Some(Undoable {
                    dictation: FailedDictation {
                        id,
                        app: app.clone(),
                    },
                    until: Instant::now() + UNDO_FOR + UNDO_GRACE,
                });
                emit(Status::CancelledKept { id });
            } else {
                discard(history);
                emit(Status::Cancelled);
            }
        };
        // #1481: the session opens and takes the audio beside the loop below, which only hands
        // each block over. So a network that stalls, or is slower than the audio, never holds back
        // the key release, Esc or the longest length. What came before it opened goes out as one.
        // What waits is bounded by the longest length: 14 MB at five minutes, 29 MB at ten.
        let (blocks, mut waiting) = mpsc::unbounded_channel::<Vec<i16>>();
        let mut speaking = pin!(async {
            let mut live = speech.open().await?;
            let mut early = Vec::new();
            while let Ok(pcm) = waiting.try_recv() {
                early.extend(pcm);
            }
            if !early.is_empty() {
                live.send_audio(&early).await?;
            }
            while let Some(pcm) = waiting.recv().await {
                live.send_audio(&pcm).await?;
            }
            Ok::<_, Error>(live)
        });
        let mut warm = pin!(async {
            // A failed warm-up shows up again, with its message, in the cleanup call.
            let _ = cleanup.warm().await;
        });
        let mut warming = true;
        let mut max_length = pin!(sleep_until(start + settings.max_length));
        // The next second the countdown shows; 0 once it is over, or when there is none.
        let mut left_s = if settings.max_length < SHORTEST_COUNTED {
            0
        } else {
            COUNTDOWN_S
        };
        // The warning's tone is taken out of the audio up to this sample (#1233 AC-5).
        let mut warning: Option<(Notch, u64)> = None;
        let mut first_audio = false;
        // Spec 235, R-1: the audio's length, counted here so it is known without a history.
        let mut samples: u64 = 0;
        let mut hold = Hold::Held;
        // When the key went down: earlier than `start` on a Mac out of breath.
        let mut pressed = start;
        // The end of the window that the press just taken locked in, until its own time comes.
        let mut locked_in: Option<Instant> = None;
        // #1485: the microphone is stopped, and the sound and keys that waited are being taken.
        let mut over = false;
        // Why the speech session failed, told once that sound is kept.
        let mut broken = None;

        // #1485: this loop can be held, by a disk that does not answer or a Mac out of breath,
        // while sound and keys wait in `events`. Each is then taken in its order, and nothing but
        // the longest length, which stops the microphone, comes before them. So the last words
        // are never left out, and no key is acted on before the sound that came before it.
        loop {
            let tapped = match hold {
                // The window's sound is past and no press came with it: the tap is over, whatever
                // still waits. The clock below says so only with an empty queue.
                Hold::Tapped(until, sound) if samples > sound => {
                    *tap_until = Some(until);
                    stop_mic(mic);
                    discard(history);
                    emit(Status::Cancelled);
                    return Flow::Ended;
                }
                Hold::Tapped(until, _) => Some(until),
                _ => None,
            };
            if over && events.is_empty() {
                break;
            }
            tokio::select! {
                biased;
                // R-7: as if the key had been released (AC-5). First, so a disk slower than the
                // sound cannot keep the microphone open.
                () = &mut max_length, if !over => {
                    stop_mic(mic);
                    left_s = 0;
                    over = true;
                }
                // R-19, R-31: the audio so far is kept for a retry. It ends well only once `blocks`
                // is dropped, after this loop.
                Err(error) = &mut speaking, if broken.is_none() => {
                    stop_mic(mic);
                    left_s = 0;
                    over = true;
                    broken = Some(error);
                }
                () = &mut warm, if warming => warming = false,
                event = events.recv() => match event {
                    None => {
                        stop_mic(mic);
                        discard(history);
                        return Flow::Closed;
                    }
                    Some(Event::Audio(mut pcm)) => {
                        if !first_audio {
                            first_audio = true;
                            // #1224: asked now, so its clock and the trace's meet here.
                            trace.first_audio(mic.input_kind(), mic.first_sample_ago());
                        }
                        if let Some(to) = sound {
                            let _ = to.try_send(pcm.clone());
                        }
                        warning.take_if(|(_, until)| samples >= *until);
                        if let Some((notch, _)) = &mut warning {
                            notch.run(&mut pcm);
                        }
                        samples += pcm.len() as u64;
                        if let Some(id) = id {
                            let _ = history.append(id, &pcm);
                        }
                        // Taken by `speaking`, which ends the loop below when it fails.
                        let _ = blocks.send(pcm);
                    }
                    // R-5: a tap waits for a second key-down that locks recording (#167
                    // AC-1); without one it is cancelled when the window ends (AC-2).
                    // Both count from when the key went up, not from now: this loop may read it late.
                    Some(event @ (Event::KeyUp | Event::KeyUpAt(_))) => {
                        let up = match event {
                            Event::KeyUpAt(at) => Instant::from_std(at),
                            _ => Instant::now(),
                        };
                        match hold {
                            Hold::Held
                                if up.saturating_duration_since(pressed) < settings.min_hold =>
                            {
                                let sound = (settings.double_tap + TAP_SLACK).as_millis() as u64
                                    * u64::from(CAPTURE_RATE)
                                    / 1000;
                                hold = Hold::Tapped(up + settings.double_tap, samples + sound);
                            }
                            Hold::Held => break,
                            // AC-3: the key is not held in hands-free.
                            Hold::Tapped(..) | Hold::Locked => {}
                        }
                    }
                    Some(Event::KeyDown | Event::CommandKeyDown) => match hold {
                        Hold::Tapped(until, _) => {
                            hold = Hold::Locked;
                            locked_in = Some(until);
                            emit(Status::Locked);
                        }
                        // AC-3: the next key-down stops a locked dictation.
                        Hold::Locked => break,
                        Hold::Held => {}
                    },
                    // #1224 AC-10: a press after `start` (a hands-free lock's) is no wait.
                    Some(Event::PressedAt(at)) => {
                        // R-5: the press that locked was made after the window, and read as late
                        // as the release. It is a hold, and its own release ends it.
                        let made = Instant::from_std(at);
                        if locked_in.take().is_some_and(|until| made > until)
                            && made <= Instant::now()
                        {
                            hold = Hold::Held;
                            pressed = made;
                            emit(Status::Recording);
                        }
                        if let Some(wait) = start.into_std().checked_duration_since(at) {
                            trace.press_wait(wait);
                            if wait < OLDEST_STAMP {
                                pressed = Instant::from_std(at);
                                // R-5: the second press of a double tap, read after its tap ended.
                                if hold == Hold::Held && last_tap.is_some_and(|t| pressed <= t) {
                                    hold = Hold::Locked;
                                    emit(Status::Locked);
                                }
                            }
                        }
                    }
                    // AC-4, AC-7.
                    Some(Event::Stop) if hold == Hold::Locked => break,
                    // R-6. The longest length or a failed session has ended recording already, while
                    // sound still waited: kept for Undo then (#1486 AC-1). An Esc pressed just before
                    // that is kept too, since the two look the same here.
                    Some(Event::Esc) => {
                        stop_mic(mic);
                        // By the clock too: a loop held past the longest length can find Esc here
                        // before the runtime fires `max_length`.
                        if over || start.elapsed() >= settings.max_length {
                            cancel(history, cancelled);
                        } else {
                            discard(history);
                            emit(Status::Cancelled);
                        }
                        return Flow::Ended;
                    }
                    Some(Event::Stop | Event::Retry(_) | Event::Undo(_)) => {}
                },
                // R-5, AC-2: no second key-down; dropping the session closes it (AC-4).
                () = sleep_until(tapped.unwrap_or(start)), if tapped.is_some() && events.is_empty() => {
                    *tap_until = tapped;
                    stop_mic(mic);
                    discard(history);
                    emit(Status::Cancelled);
                    return Flow::Ended;
                }
                // Last: seconds that passed while sound waited are not worth more than the sound.
                () = sleep_until(start + settings.max_length - Duration::from_secs(left_s)),
                    if left_s > 0 =>
                {
                    emit(Status::Ending {
                        left_s,
                        hands_free: hold == Hold::Locked,
                    });
                    if left_s == COUNTDOWN_S
                        && settings.sounds
                        && mic.hear_sound(WARNING_HEARD)
                    {
                        // Filtering starts before the sound does, and ends by the audio's own
                        // length and not by the clock: on a slow connection the frames that
                        // hold the tone wait in the queue and come late.
                        let notch = Notch::new(f64::from(WARNING_HZ), CAPTURE_RATE);
                        let until = start.elapsed() + WARNING_LISTEN;
                        let until = until.as_millis() as u64 * u64::from(CAPTURE_RATE) / 1000;
                        warning = Some((notch, until));
                        sounds.play(Sound::Ending);
                    }
                    left_s -= 1;
                }
            }
        }
        if let Some(error) = broken {
            fail_speech(history, failed, &mut trace, &error);
            return Flow::Ended;
        }

        trace.released();
        stop_mic(mic);
        emit(Status::Transcribing);
        // The blocks still waiting go out; with none, the session is there at once. A network at
        // half the speed the audio needs takes as long again as was recorded; slower fails here.
        drop(blocks);
        let sending = pin!(sent_in_time(start.elapsed(), speaking));
        let live = match wait(sending, events, warm.as_mut(), &mut warming, &emit).await {
            Waited::Done(Ok(live)) => live,
            Waited::Done(Err(error)) => {
                fail_speech(history, failed, &mut trace, &error);
                return Flow::Ended;
            }
            Waited::Cancelled => {
                cancel(history, cancelled);
                return Flow::Ended;
            }
            Waited::Closed => return Flow::Closed,
        };
        let heard = transcribe(
            live,
            &[],
            settings,
            events,
            warm.as_mut(),
            &mut warming,
            &emit,
            &mut trace,
        )
        .await;
        let heard = match heard {
            Ok(heard) => heard,
            Err(NoText::Speech(error)) => {
                fail_speech(history, failed, &mut trace, &error);
                return Flow::Ended;
            }
            Err(NoText::Cancelled) => {
                cancel(history, cancelled);
                return Flow::Ended;
            }
            Err(NoText::NothingHeard) => {
                discard(history);
                return Flow::Ended;
            }
            Err(NoText::Closed) => return Flow::Closed,
        };
        // Spec 151 on the spec 27 router (R-2 to R-5): only with edits on (R-33).
        if let (Some(edits), Some(probe)) = (edits.as_ref(), probe) {
            let (probe, probe_ms) =
                match wait(pin!(probe), events, warm.as_mut(), &mut warming, &emit).await {
                    // A probe that panicked counts as not knowing.
                    Waited::Done(probe) => probe.unwrap_or((Probe::Unknown { pid: None }, 0)),
                    Waited::Cancelled => {
                        cancel(history, cancelled);
                        return Flow::Ended;
                    }
                    Waited::Closed => return Flow::Closed,
                };
            let maybe_selected = matches!(probe, Probe::Text { .. } | Probe::Unknown { .. });
            let routed = route(&heard.substituted.text, command_key, maybe_selected);
            // Spec 27, slice 6: a named command that is neither a question (stage 1) nor an
            // edit goes to the command handler, which works out what was meant within its
            // deadline; the engine then ends, and the handler's card follows once the dictation
            // is idle. Over a selection (R-5, R-17), words a keyword row names as a command
            // ("create a ticket for this") go too, with the selection as "this" when they
            // refer to it and the app said what it is, never with ⌘C; so do words with a keyword
            // when the app cannot say what is selected, so no ⌘C is spent on them.
            let is_question = |text: &str| questions.as_ref().is_some_and(|q| q.is_question(text));
            let reads_as_edit = |text: &str| edit::reads_as_edit(text, &edits.config.verbs);
            // Spec 922 R-2a: where the agent's door is open, a question meets the router first.
            // One that comes to no command is asked in Chat, as below.
            let door = match (&routed, commands.as_ref()) {
                (Route::Command { text } | Route::Edit { instruction: text }, Some(c)) => {
                    is_question(text) && c.handler.routes_question(text)
                }
                _ => false,
            };
            // Spec 27 R-30, #1567: the selection goes with a command or a question only when its
            // words refer to it; when they may, it stays here, held apart.
            let referred = |text: &str| match &probe {
                Probe::Text { text: selected, .. } if !selected.trim().is_empty() => {
                    match refers(text) {
                        Refers::Yes => (Some(selected.clone()), None),
                        Refers::Unsure => (None, Some(LeftOut::new(selected.clone()))),
                        Refers::No => (None, None),
                    }
                }
                _ => (None, None),
            };
            let early = match (&routed, commands.as_ref()) {
                (Route::Command { text } | Route::Edit { instruction: text }, Some(c)) if door => {
                    Some((c, text.clone(), referred(text)))
                }
                // Spec 381 R-21, R-23: with nothing selected, words a 0.3 row names reach the
                // router even when they open with an edit's verb ("summarize …").
                (Route::Command { text }, Some(c))
                    if !is_question(text)
                        && (!reads_as_edit(text)
                            || c.wins_over_edit(text, matches!(probe, Probe::Empty))) =>
                {
                    Some((c, text.clone(), (None, None)))
                }
                (Route::Edit { instruction }, Some(c))
                    if c.is_command(instruction)
                        && !is_question(instruction)
                        && !reads_as_edit(instruction) =>
                {
                    Some((c, instruction.clone(), referred(instruction)))
                }
                _ => None,
            };
            let handed = early.is_some();
            let mut handed_question = None;
            let mut work_it_out = false;
            if let Some((c, text, (selection, left_out))) = early {
                let command = Command {
                    text: text.clone(),
                    words: heard.substituted.text.clone(),
                    dictation: id,
                    app: app.clone(),
                    selection,
                    left_out,
                    trace_key: Some(trace.key()),
                    question: door,
                };
                match hand_over(
                    c,
                    command,
                    inserter,
                    history,
                    failed,
                    events,
                    warm.as_mut(),
                    &mut warming,
                    &emit,
                    &mut trace,
                )
                .await
                {
                    Handed::Ended(flow) => return flow,
                    Handed::Question { agent } => {
                        handed_question = Some(text);
                        work_it_out = agent;
                    }
                }
            }
            // Spec 27, R-13 "Read": a question goes to the question handler, which answers it
            // in its own card (spec 271); the engine does not answer it. The selection goes
            // along only when the app said what it is and the words refer to it: a question never
            // copies with ⌘C.
            let asked = match (&routed, questions.as_ref()) {
                (Route::Edit { instruction: text } | Route::Command { text }, Some(q))
                    if q.is_question(text) || handed_question.as_ref() == Some(text) =>
                {
                    Some((q, text.clone()))
                }
                _ => None,
            };
            if let Some((q, text)) = asked {
                let (selection, _) = referred(&text);
                return ask_question(
                    q,
                    text,
                    selection,
                    work_it_out,
                    id,
                    &app,
                    history,
                    failed,
                    events,
                    warm.as_mut(),
                    &mut warming,
                    &emit,
                    &mut trace,
                )
                .await;
            }
            let found = match routed {
                Route::Dictation => None,
                Route::Edit { instruction } => {
                    let (selection, copied) = match &probe {
                        Probe::Text { text, .. } => (Some((text.clone(), "ax", probe_ms)), false),
                        // R-9: a password field may have taken focus since key-down; then
                        // nothing is copied.
                        Probe::Unknown { .. } if focus.secure_input() => (None, false),
                        // R-7: the copy fallback, only now that the transcript asks for an edit.
                        Probe::Unknown { .. } => {
                            let wait = Duration::from_millis(edits.config.copy_wait_ms);
                            let started = Instant::now();
                            let copied = match inserter.copy_selection(wait).await {
                                Ok(copied) => copied,
                                // #1498 AC-3: refused, as HyperMe is ending. It is not known
                                // whether anything was selected, so the row stays as it is, as
                                // after a refused paste, and the next start offers Retry.
                                Err(error) => {
                                    trace.fail("copy");
                                    emit(Status::Failed {
                                        message: format!("Copy: {error}"),
                                        retry: false,
                                    });
                                    return Flow::Ended;
                                }
                            };
                            let ms = started.elapsed().as_millis() as u64;
                            let wrote = copied.is_some();
                            (copied.map(|text| (text, "copy", ms)), wrote)
                        }
                        Probe::Empty | Probe::Secure => (None, false),
                    };
                    // Only white space selected is nothing to edit (R-4). A copy that found
                    // only that has written to the clipboard, so it is put back.
                    let selection = selection.filter(|(s, _, _)| !s.trim().is_empty());
                    if selection.is_none() && copied {
                        inserter.restore_clipboard();
                    }
                    Some((instruction, selection))
                }
                Route::Command { text } => Some((text, None)),
            };
            match found {
                None => {}
                Some((instruction, Some((selection, read, read_ms)))) => {
                    let job = FailedEdit {
                        instruction,
                        selection,
                        probe,
                        app: app.clone(),
                        history: id,
                        transcript: heard.heard.clone(),
                        language: heard.language.clone(),
                        read,
                        read_ms,
                    };
                    return run_edit(
                        job,
                        cleanup,
                        inserter,
                        history,
                        edits,
                        failed_edit,
                        events,
                        &emit,
                        &mut trace,
                    )
                    .await;
                }
                // R-4: nothing selected. Words that read as an edit say "Select text first".
                Some((command, None)) if edit::reads_as_edit(&command, &edits.config.verbs) => {
                    discard(history);
                    trace.end(Outcome::Cancelled);
                    emit(Status::SelectTextFirst);
                    return Flow::Ended;
                }
                // Spec 27, slice 6: anything else with nothing to edit (the app could not say
                // what was selected, and the copy found nothing) is a command for the handler,
                // unless the handler already had it. The handler never hands words back to paste (R-23).
                Some((command, None)) => {
                    if let (Some(c), false) = (commands.as_ref(), handed) {
                        let job = Command {
                            text: command.clone(),
                            words: heard.substituted.text.clone(),
                            dictation: id,
                            app: app.clone(),
                            selection: None,
                            left_out: None,
                            trace_key: Some(trace.key()),
                            question: false,
                        };
                        match hand_over(
                            c,
                            job,
                            inserter,
                            history,
                            failed,
                            events,
                            warm.as_mut(),
                            &mut warming,
                            &emit,
                            &mut trace,
                        )
                        .await
                        {
                            Handed::Ended(flow) => return flow,
                            Handed::Question { agent } => {
                                if let Some(q) = questions.as_ref() {
                                    return ask_question(
                                        q,
                                        command,
                                        None,
                                        agent,
                                        id,
                                        &app,
                                        history,
                                        failed,
                                        events,
                                        warm.as_mut(),
                                        &mut warming,
                                        &emit,
                                        &mut trace,
                                    )
                                    .await;
                                }
                            }
                        }
                    }
                }
            }
        }
        let text = clean(
            heard,
            cleanup,
            settings,
            app.as_deref(),
            events,
            warm.as_mut(),
            &mut warming,
            &emit,
            &mut trace,
        )
        .await;
        let text = match text {
            Ok(text) => text,
            Err(NoText::Speech(error)) => {
                fail_speech(history, failed, &mut trace, &error);
                return Flow::Ended;
            }
            Err(NoText::Cancelled) => {
                cancel(history, cancelled);
                return Flow::Ended;
            }
            Err(NoText::NothingHeard) => {
                discard(history);
                return Flow::Ended;
            }
            Err(NoText::Closed) => return Flow::Closed,
        };

        emit(Status::Pasting);
        if let Err(error) = inserter.paste(&text.text).await {
            trace.fail("paste");
            emit(Status::Failed {
                message: format!("Paste: {error}"),
                retry: false,
            });
            return Flow::Ended;
        }
        trace.inserted();
        // Issue 561: words the inserter only copied (their field went, or a paste would have
        // landed in HyperMe's own panel) end as copied, so the user is told and no paste is
        // watched.
        let copied = inserter.only_copied();
        trace.end(if copied {
            Outcome::Copied
        } else {
            Outcome::Pasted
        });
        if !copied {
            tell(pasted.as_ref(), &text, app, samples);
        }
        if let Some(id) = id {
            let _ = trace.history_write(|| {
                history.done(id, &text.text, &text.heard, text.language.as_deref())
            });
        }
        emit(if copied {
            Status::Copied { raw: text.raw }
        } else {
            Status::Done {
                raw: text.raw,
                via: text.via,
            }
        });
        Flow::Ended
    }

    /// Spec 151, R-27: runs the last failed edit again with the same instruction and selection,
    /// without recording, and checks focus again before pasting.
    async fn retry_edit(&mut self, events: &mut mpsc::Receiver<Event>) -> Flow {
        let Some(job) = self.failed_edit.take() else {
            return Flow::Ended;
        };
        let Some(edits) = self.edits.as_ref() else {
            // Not reached while the app runs: edits are set once at launch.
            let _ = self.status.send(Status::Failed {
                message: "Voice edits are off".to_owned(),
                retry: false,
            });
            return Flow::Ended;
        };
        let current = Arc::clone(&self.parts.providers.borrow());
        if let Some(line) = self.dictionary_line.as_deref() {
            current.cleanup.set_dictionary(line);
        }
        let status = &self.status;
        let emit = |s: Status| {
            let _ = status.send(s);
        };
        let mut trace = DictationTrace::retry(None);
        run_edit(
            job,
            &current.cleanup,
            &mut self.parts.inserter,
            &mut self.parts.history,
            edits,
            &mut self.failed_edit,
            events,
            &emit,
            &mut trace,
        )
        .await
    }

    /// R-31: the last failed dictation, again.
    async fn retry(&mut self, events: &mut mpsc::Receiver<Event>) -> Flow {
        match self.failed.take() {
            Some(failed) => self.again(failed, false, events).await,
            None => Flow::Ended,
        }
    }

    /// #1486 AC-2: the dictation just cancelled, again, while it is the one offered: a second or
    /// late click finds nothing.
    async fn undo(&mut self, id: DictationId, events: &mut mpsc::Receiver<Event>) -> Flow {
        match self.cancelled.take_if(|c| c.dictation.id == id) {
            Some(kept) => self.again(kept.dictation, true, events).await,
            None => Flow::Ended,
        }
    }

    /// R-31: sends a dictation's saved audio again; pastes the result, or copies it when the app
    /// it was dictated into is no longer in front. `undo`: it was cancelled, and Esc now leaves
    /// it so; if it fails it is a failed dictation, with Retry (#1486 AC-10).
    async fn again(
        &mut self,
        failed: FailedDictation,
        undo: bool,
        events: &mut mpsc::Receiver<Event>,
    ) -> Flow {
        let Engine {
            parts,
            settings,
            status,
            failed: slot,
            dictionary_line,
            speech_terms,
            pasted,
            ..
        } = self;
        let emit = |s: Status| {
            let _ = status.send(s);
        };
        let Parts {
            providers,
            inserter,
            focus,
            history,
            ..
        } = parts;
        // R-9: this retry uses the providers set now, start to end.
        let current = Arc::clone(&providers.borrow());
        let Providers { speech, cleanup } = &*current;
        hand_dictionary(
            &current,
            dictionary_line.as_deref(),
            speech_terms.as_deref(),
        );
        let keep_for_retry =
            |history: &mut H, slot: &mut Option<FailedDictation>, stage: &str, error: &Error| {
                if undo {
                    let _ = history.failed(failed.id, &error.message);
                }
                *slot = Some(failed.clone());
                emit(Status::Failed {
                    message: format!("{stage}: {error}"),
                    retry: true,
                });
            };
        let cancel = |history: &mut H, slot: &mut Option<FailedDictation>| {
            if undo {
                let _ = history.undo_over(failed.id);
            } else {
                *slot = Some(failed.clone());
            }
            emit(Status::Cancelled);
        };
        let mut trace = DictationTrace::retry(Some(failed.id));
        trace.history_id(failed.id);
        let audio = match history.audio(failed.id) {
            Ok(audio) => audio,
            Err(error) => {
                trace.fail("history");
                emit(Status::Failed {
                    message: format!("Retry: {error}"),
                    retry: false,
                });
                return Flow::Ended;
            }
        };
        emit(Status::Transcribing);
        // No warm-up to drive on a retry.
        let mut warm = pin!(std::future::ready(()));
        let mut warming = false;
        let open = pin!(speech.open());
        let live = match wait(open, events, warm.as_mut(), &mut warming, &emit).await {
            Waited::Done(Ok(live)) => live,
            Waited::Done(Err(error)) => {
                trace.fail("speech");
                keep_for_retry(history, slot, "Speech", &error);
                return Flow::Ended;
            }
            Waited::Cancelled => {
                cancel(history, slot);
                return Flow::Ended;
            }
            Waited::Closed => return Flow::Closed,
        };
        let text = transcribe_and_clean(
            live,
            &audio,
            cleanup,
            settings,
            failed.app.as_deref(),
            events,
            warm.as_mut(),
            &mut warming,
            &emit,
            &mut trace,
        )
        .await;
        let text = match text {
            Ok(text) => text,
            Err(NoText::Speech(error)) => {
                trace.fail("speech");
                keep_for_retry(history, slot, "Speech", &error);
                return Flow::Ended;
            }
            Err(NoText::Cancelled) => {
                cancel(history, slot);
                return Flow::Ended;
            }
            Err(NoText::NothingHeard) => {
                let _ = history.discard(failed.id);
                return Flow::Ended;
            }
            Err(NoText::Closed) => return Flow::Closed,
        };
        // R-17: never into a password field, which may have the focus by now (#1486, review).
        let same_app =
            failed.app.is_some() && focus.frontmost_app() == failed.app && !focus.secure_input();
        emit(Status::Pasting);
        let inserted = if same_app {
            inserter.paste(&text.text).await
        } else {
            inserter.copy(&text.text).await
        };
        if let Err(error) = inserted {
            trace.fail("paste");
            keep_for_retry(history, slot, "Paste", &error);
            return Flow::Ended;
        }
        trace.inserted();
        // Issue 561: a paste the inserter only copied counts as copied (review of PR 568).
        let same_app = same_app && !inserter.only_copied();
        trace.end(if same_app {
            Outcome::Pasted
        } else {
            Outcome::Copied
        });
        if same_app {
            tell(pasted.as_ref(), &text, failed.app, audio.len() as u64);
        }
        let _ = trace.history_write(|| {
            history.done(failed.id, &text.text, &text.heard, text.language.as_deref())
        });
        emit(if same_app {
            Status::Done {
                raw: text.raw,
                via: text.via,
            }
        } else {
            Status::Copied { raw: text.raw }
        });
        Flow::Ended
    }
}

impl<M, S, C, I, F, H, N> Engine<M, S, C, I, F, H, N>
where
    M: Microphone + Send,
    S: SpeechProvider + Sync,
    C: CleanupProvider + Sync,
    I: Inserter + Send,
    F: FocusInfo + Send,
    H: History + Send,
    N: Sounds + Send,
{
    /// #98 R-16: sends one dictation's saved audio again, copies the new text and replaces the
    /// item's text. On any failure the old text stays. The last failed dictation, which the
    /// pill and menu retry, is left alone, unless this was that dictation and it succeeded.
    async fn retry_by_id(&mut self, id: DictationId, events: &mut mpsc::Receiver<Event>) -> Flow {
        let Engine {
            parts,
            settings,
            status,
            failed: slot,
            dictionary_line,
            speech_terms,
            ..
        } = self;
        let emit = |s: Status| {
            let _ = status.send(s);
        };
        let Parts {
            providers,
            inserter,
            history,
            ..
        } = parts;
        // specs/96, R-9: this retry uses the providers set now, start to end.
        let current = Arc::clone(&providers.borrow());
        let Providers { speech, cleanup } = &*current;
        hand_dictionary(
            &current,
            dictionary_line.as_deref(),
            speech_terms.as_deref(),
        );
        // The pill and menu keep offering Retry for the last failed dictation, if any.
        let fail = |message: String| {
            emit(Status::Failed {
                message,
                retry: slot.is_some(),
            });
        };
        let mut trace = DictationTrace::retry(Some(id));
        trace.history_id(id);
        let (audio, app) = match history.audio(id).and_then(|a| Ok((a, history.app(id)?))) {
            Ok(found) => found,
            Err(error) => {
                trace.fail("history");
                fail(format!("Retry: {error}"));
                return Flow::Ended;
            }
        };
        emit(Status::Transcribing);
        let mut warm = pin!(std::future::ready(()));
        let mut warming = false;
        let open = pin!(speech.open());
        let live = match wait(open, events, warm.as_mut(), &mut warming, &emit).await {
            Waited::Done(Ok(live)) => live,
            Waited::Done(Err(error)) => {
                trace.fail("speech");
                fail(format!("Speech: {error}"));
                return Flow::Ended;
            }
            Waited::Cancelled => {
                emit(Status::Cancelled);
                return Flow::Ended;
            }
            Waited::Closed => return Flow::Closed,
        };
        let text = transcribe_and_clean(
            live,
            &audio,
            cleanup,
            settings,
            app.as_deref(),
            events,
            warm.as_mut(),
            &mut warming,
            &emit,
            &mut trace,
        )
        .await;
        let text = match text {
            Ok(text) => text,
            Err(NoText::Speech(error)) => {
                trace.fail("speech");
                fail(format!("Speech: {error}"));
                return Flow::Ended;
            }
            Err(NoText::Cancelled) => {
                emit(Status::Cancelled);
                return Flow::Ended;
            }
            // Nothing heard on a retry keeps the item as it was: it is not discarded.
            Err(NoText::NothingHeard) => return Flow::Ended,
            Err(NoText::Closed) => return Flow::Closed,
        };
        emit(Status::Pasting);
        if let Err(error) = inserter.copy(&text.text).await {
            trace.fail("paste");
            fail(format!("Copy: {error}"));
            return Flow::Ended;
        }
        trace.inserted();
        trace.end(Outcome::Copied);
        let _ =
            trace.history_write(|| history.replace_text(id, &text.text, text.language.as_deref()));
        if slot.as_ref().is_some_and(|f| f.id == id) {
            *slot = None;
        }
        emit(Status::Copied { raw: text.raw });
        Flow::Ended
    }
}

/// From an open session to the text to insert: [`transcribe`], then [`clean`].
#[allow(clippy::too_many_arguments)]
async fn transcribe_and_clean<L: LiveSession, C: CleanupProvider>(
    live: L,
    unsent: &[i16],
    cleanup: &C,
    settings: &Settings,
    app: Option<&str>,
    events: &mut mpsc::Receiver<Event>,
    mut warm: Pin<&mut impl Future<Output = ()>>,
    warming: &mut bool,
    emit: &impl Fn(Status),
    trace: &mut DictationTrace,
) -> Result<Text, NoText> {
    let heard = transcribe(
        live,
        unsent,
        settings,
        events,
        warm.as_mut(),
        warming,
        emit,
        trace,
    )
    .await?;
    clean(
        heard, cleanup, settings, app, events, warm, warming, emit, trace,
    )
    .await
}

/// The final transcript, after the dictionary: what the router reads (spec 27, R-2) and what
/// [`clean`] cleans.
struct Heard {
    /// The speech provider's transcript before the dictionary (spec 267, R-1).
    heard: String,
    substituted: crate::dictionary::Substituted,
    used: Vec<String>,
    words: usize,
    language: Option<String>,
    speech_via: Option<String>,
}

/// Sends the audio not yet sent, finalizes (R-9, AC-6), and applies the dictionary (spec 93,
/// R-1). Nothing heard ends here (R-14).
#[allow(clippy::too_many_arguments)]
async fn transcribe<L: LiveSession>(
    mut live: L,
    unsent: &[i16],
    settings: &Settings,
    events: &mut mpsc::Receiver<Event>,
    mut warm: Pin<&mut impl Future<Output = ()>>,
    warming: &mut bool,
    emit: &impl Fn(Status),
    trace: &mut DictationTrace,
) -> Result<Heard, NoText> {
    // Both inside the wait, so Esc ends a send that is stuck too (#1481).
    let finish = pin!(async {
        if !unsent.is_empty() {
            // Twice its length: a dictation also sends while it records, and a Retry starts from
            // nothing. So whatever network brings a dictation through brings its Retry too.
            let length = Duration::from_secs(unsent.len() as u64) / CAPTURE_RATE;
            sent_in_time(2 * length, live.send_audio(unsent)).await?;
        }
        live.finish().await
    });
    let transcript = match wait(finish, events, warm.as_mut(), warming, emit).await {
        Waited::Done(Ok(transcript)) => transcript,
        Waited::Done(Err(error)) => return Err(NoText::Speech(error)),
        Waited::Cancelled => return Err(NoText::Cancelled),
        Waited::Closed => return Err(NoText::Closed),
    };
    trace.transcript(transcript.language.as_deref());
    // specs/96, R-27: a fallback that transcribed it is named on the pill and the timing line.
    if let Some(via) = &transcript.via {
        trace.speech_via(&via.provider, &via.model);
    }
    let speech_via = transcript.via.as_ref().map(|v| v.name.clone());
    let language = transcript.language.clone();
    // Spec 93, R-1: the dictionary fixes the raw transcript once, so the short path, the
    // cleanup and the raw fallback all get the user's words.
    let heard = transcript.text.trim().to_owned();
    let substituted = settings.dictionary.substitute(transcript.text.trim());
    trace.dictionary(substituted.made);
    let raw = substituted.text.as_str();
    let used: Vec<String> = substituted
        .seen
        .iter()
        .filter_map(|&at| settings.dictionary.terms().get(at))
        .map(|t| t.written.clone())
        .collect();
    let words = raw.split_whitespace().count();
    trace.words(words);
    // R-14.
    if words == 0 {
        trace.end(Outcome::NothingHeard);
        emit(Status::NothingHeard);
        return Err(NoText::NothingHeard);
    }
    Ok(Heard {
        heard,
        used,
        words,
        language,
        speech_via,
        substituted,
    })
}

/// Cleans the transcript within the deadline (R-11 to R-13, R-20).
#[allow(clippy::too_many_arguments)]
async fn clean<C: CleanupProvider>(
    heard: Heard,
    cleanup: &C,
    settings: &Settings,
    app: Option<&str>,
    events: &mut mpsc::Receiver<Event>,
    warm: Pin<&mut impl Future<Output = ()>>,
    warming: &mut bool,
    emit: &impl Fn(Status),
    trace: &mut DictationTrace,
) -> Result<Text, NoText> {
    let Heard {
        heard,
        substituted,
        used,
        words,
        language,
        speech_via,
    } = heard;
    let raw = substituted.text.as_str();
    // Issue 219: the app in front shapes the text after the model too.
    let style = AppStyle::for_app(app);
    if words < settings.short_words {
        // R-13: no cleanup for short dictations.
        let text = style.finish(&format_short(raw));
        trace.ready(false);
        return Ok(Text {
            text,
            raw: false,
            language,
            transcript: raw.to_owned(),
            heard: heard.clone(),
            used: used.clone(),
            replacements: substituted.made,
            via: speech_via,
        });
    }
    // Spec 93, R-5: above the prompt cap, the prompt carries the entries relevant to this one.
    if let Some(line) = settings
        .dictionary
        .relevant_line(&substituted, settings.prompt_cap)
    {
        cleanup.set_dictionary(&line);
    }
    emit(Status::Cleaning);
    trace.cleanup_started();
    let mut cleaned = String::new();
    let mut first_token = false;
    let outcome = {
        let mut on_text = |piece: &str| {
            if !piece.is_empty() && !first_token {
                first_token = true;
                trace.first_token();
            }
            cleaned.push_str(piece);
        };
        let clean = pin!(timeout(
            cleanup_deadline(words, settings.cleanup_deadline),
            cleanup.clean(raw, app, &mut on_text),
        ));
        wait(clean, events, warm, warming, emit).await
    };
    // Issue #1036: the main provider's limit, for the notice that says so.
    let limited = matches!(&outcome, Waited::Done(Ok(Err(e))) if e.kind == ErrorKind::Limited);
    if limited || cleanup.main_limited() {
        trace.cleanup_limited();
    }
    match outcome {
        Waited::Done(Ok(Ok(()))) if !cleaned.trim().is_empty() => {
            // R-27: a fallback that answered is named on the pill and the timing line.
            let via = cleanup.fallback_used();
            if let Some(via) = &via {
                trace.cleanup_via(&via.provider, &via.model);
            }
            trace.ready(false);
            Ok(Text {
                text: style.finish(&cleaned),
                raw: false,
                language,
                transcript: raw.to_owned(),
                heard: heard.clone(),
                used: used.clone(),
                replacements: substituted.made,
                via: joined_via(speech_via, via.map(|v| v.name)),
            })
        }
        // R-12 (deadline), R-20 (error) and an empty answer: the raw transcript.
        Waited::Done(_) => {
            trace.ready(true);
            Ok(Text {
                text: style.finish(raw),
                raw: true,
                language,
                transcript: raw.to_owned(),
                heard: heard.clone(),
                used: used.clone(),
                replacements: substituted.made,
                via: speech_via,
            })
        }
        Waited::Cancelled => Err(NoText::Cancelled),
        Waited::Closed => Err(NoText::Closed),
    }
}

/// The names of the fallbacks that answered, for "Pasted · via …": one name when speech and
/// cleanup fell back to the same provider.
fn joined_via(speech: Option<String>, cleanup: Option<String>) -> Option<String> {
    match (speech, cleanup) {
        (Some(s), Some(c)) if s != c => Some(format!("{s} and {c}")),
        (s, c) => s.or(c),
    }
}

/// Waits for `fut` while still handling events: Esc cancels, a key-down says "Still working",
/// anything else is ignored. Keeps driving the cleanup warm-up so it is not dropped half-way.
async fn wait<T>(
    mut fut: Pin<&mut impl Future<Output = T>>,
    events: &mut mpsc::Receiver<Event>,
    mut warm: Pin<&mut impl Future<Output = ()>>,
    warming: &mut bool,
    emit: &impl Fn(Status),
) -> Waited<T> {
    loop {
        tokio::select! {
            out = &mut fut => return Waited::Done(out),
            () = &mut warm, if *warming => *warming = false,
            event = events.recv() => match event {
                None => return Waited::Closed,
                Some(Event::Esc) => return Waited::Cancelled,
                Some(Event::KeyDown | Event::CommandKeyDown) => emit(Status::StillWorking),
                Some(
                    Event::KeyUp
                    | Event::KeyUpAt(_)
                    | Event::PressedAt(_)
                    | Event::Stop
                    | Event::Audio(_)
                    | Event::Retry(_)
                    | Event::Undo(_),
                ) => {}
            },
        }
    }
}

/// Spec 151, R-1: reads the selection on tokio's blocking pool and hands the probe back;
/// nothing stays running after the read (R-32).
fn probe_selection(selection: Arc<dyn Selection>) -> tokio::task::JoinHandle<(Probe, u64)> {
    tokio::task::spawn_blocking(move || {
        // R-29: how long the read took, for the timing log.
        let started = std::time::Instant::now();
        let probe = selection.probe();
        (probe, started.elapsed().as_millis() as u64)
    })
}

/// What came of handing a command to the command handler.
enum Handed {
    /// The dictation is over: the handler took it, it failed, or it was cancelled.
    Ended(Flow),
    /// A question, or a request for the agent (spec 922, R-2): ask the question handler.
    Question { agent: bool },
}

/// Hands `command` to the command handler (spec 27, slice 6) and ends the dictation by what it
/// says. The words are never lost (R-15, R-21): a command taken waits for its card with the
/// dictation kept in History, marked not finished (the app removes it once the command is done
/// or pasted as text); a failure or Esc keeps it with its audio for Retry, which pastes the
/// words; and with no history entry to keep them, the words go to the clipboard. A question
/// (`Command::question`) is still asked when the handler failed or ran late (spec 922, R-2a).
#[allow(clippy::too_many_arguments)]
async fn hand_over<I: Inserter, H: History>(
    commands: &Commands,
    command: Command,
    inserter: &mut I,
    history: &mut H,
    failed: &mut Option<FailedDictation>,
    events: &mut mpsc::Receiver<Event>,
    warm: Pin<&mut impl Future<Output = ()>>,
    warming: &mut bool,
    emit: &impl Fn(Status),
    trace: &mut DictationTrace,
) -> Handed {
    emit(Status::Action);
    let (id, app, words, question) = (
        command.dictation,
        command.app.clone(),
        command.words.clone(),
        command.question,
    );
    // The handler's stages open their spans inside this one (R-29).
    let ran = wait(
        pin!(tokio::time::timeout(
            questions::BACKSTOP,
            tracing::Instrument::instrument(commands.handler.run(command), trace.command())
        )),
        events,
        warm,
        warming,
        emit,
    )
    .await;
    let failure = match ran {
        Waited::Done(Ok(Ran::Taken)) => {
            if let Some(id) = id {
                let _ = history.failed(id, NOT_FINISHED);
            }
            trace.end(Outcome::Acted);
            emit(Status::Acted);
            return Handed::Ended(Flow::Ended);
        }
        Waited::Done(Ok(Ran::Question)) => return Handed::Question { agent: false },
        Waited::Done(Ok(Ran::WorkItOut)) => return Handed::Question { agent: true },
        Waited::Done(Ok(Ran::Failed(_)) | Err(_)) if question => {
            return Handed::Question { agent: false };
        }
        Waited::Done(Ok(Ran::Failed(message))) => Some(message),
        Waited::Done(Err(_)) => Some("Took too long".to_owned()),
        Waited::Cancelled => None,
        Waited::Closed => return Handed::Ended(Flow::Closed),
    };
    let reason = failure.as_deref().unwrap_or("Cancelled");
    let kept = match id {
        Some(id) if history.failed(id, reason).is_ok() => {
            *failed = Some(FailedDictation { id, app });
            true
        }
        _ => false,
    };
    // No entry to keep the words: they go to the clipboard instead (R-20, R-21).
    let copied = !kept && inserter.copy(&words).await.is_ok();
    match failure {
        Some(message) => {
            trace.end(Outcome::Failed);
            let message = if copied {
                format!("{message} · words copied")
            } else {
                message
            };
            emit(Status::Failed {
                message,
                retry: kept,
            });
        }
        None => {
            trace.end(Outcome::Cancelled);
            emit(Status::Cancelled);
        }
    }
    Handed::Ended(Flow::Ended)
}

/// What History says of a command whose card is waiting: the app removes the entry once the
/// command is done or pasted as text (spec 27, slice 6).
pub const NOT_FINISHED: &str = "Command not finished";

/// Asks `text` of the question handler (spec 27, R-13 "Read"; spec 271) and ends the dictation:
/// discards the entry only if the handler kept the question, else keeps it for Retry (R-15,
/// R-21, R-28 as amended). One kept with [`questions::Kept::set_and_go_on`] (the agent's; spec 922)
/// ends the dictation at once: the answer goes on without the engine, which records again.
#[allow(clippy::too_many_arguments)]
async fn ask_question<H: History>(
    questions: &Questions,
    text: String,
    selection: Option<String>,
    work_it_out: bool,
    id: Option<DictationId>,
    app: &Option<String>,
    history: &mut H,
    failed: &mut Option<FailedDictation>,
    events: &mut mpsc::Receiver<Event>,
    warm: Pin<&mut impl Future<Output = ()>>,
    warming: &mut bool,
    emit: &impl Fn(Status),
    trace: &mut DictationTrace,
) -> Flow {
    emit(Status::Question);
    let kept = questions::Kept::default();
    let question = Question {
        text,
        dictation: id,
        selection,
        app: app.clone(),
        kept: kept.clone(),
        work_it_out,
    };
    let handler = Arc::clone(&questions.handler);
    let mut asking =
        Box::pin(
            async move { tokio::time::timeout(questions::BACKSTOP, handler.ask(question)).await },
        );
    // `None`: the question is kept and its answer goes on without the engine. The handler says
    // so while it is polled, so looking after each poll misses nothing.
    let asked = wait(
        pin!(std::future::poll_fn(|cx| match asking.as_mut().poll(cx) {
            Poll::Ready(asked) => Poll::Ready(Some(asked)),
            Poll::Pending if kept.goes_on() => Poll::Ready(None),
            Poll::Pending => Poll::Pending,
        })),
        events,
        warm,
        warming,
        emit,
    )
    .await;
    let ended = match asked {
        Waited::Done(None) => {
            tokio::spawn(asking);
            if let Some(id) = id {
                let _ = history.discard(id);
            }
            trace.end(Outcome::Acted);
            emit(Status::Acted);
            return Flow::Ended;
        }
        Waited::Done(Some(asked)) => Some(asked),
        Waited::Cancelled => None,
        Waited::Closed => return Flow::Closed,
    };
    // The handler's future goes before anything is said, since it closes its own card as it is
    // dropped: what it holds is what it said it holds.
    drop(asking);
    let asked = match ended {
        Some(Ok(asked)) => asked,
        Some(Err(_)) => Asked::Failed {
            message: "Took too long".to_owned(),
            kept: kept.get(),
        },
        None => Asked::Cancelled { kept: kept.get() },
    };
    let kept_here = if asked.kept() {
        if let Some(id) = id {
            let _ = history.discard(id);
        }
        false
    } else {
        let reason = match &asked {
            Asked::Failed { message, .. } => message.as_str(),
            _ => "Cancelled",
        };
        match id {
            Some(id) if history.failed(id, reason).is_ok() => {
                *failed = Some(FailedDictation {
                    id,
                    app: app.clone(),
                });
                true
            }
            _ => false,
        }
    };
    match asked {
        Asked::Answered => {
            trace.end(Outcome::Answered);
            emit(Status::Answered);
        }
        Asked::Failed { message, .. } => {
            trace.end(Outcome::Failed);
            emit(Status::Failed {
                message,
                retry: kept_here,
            });
        }
        Asked::Cancelled { .. } => {
            trace.end(Outcome::Cancelled);
            emit(Status::Cancelled);
        }
    }
    Flow::Ended
}

/// One voice edit, from the selection to the replaced text (spec 151, R-10 to R-28). The single
/// exit point decides what is kept: unless the edited text was pasted (whose own restore puts
/// the clipboard back), the clipboard kept by a copy fallback is put back here (R-20); an edit
/// whose text exists is kept in the history, one offered for Retry keeps its row, and any other
/// ending removes the row the dictation began (R-28).
#[allow(clippy::too_many_arguments)]
async fn run_edit<C: CleanupProvider + TextEditor, I: Inserter, H: History>(
    job: FailedEdit,
    editor: &C,
    inserter: &mut I,
    history: &mut H,
    edits: &Edits,
    failed_edit: &mut Option<FailedEdit>,
    events: &mut mpsc::Receiver<Event>,
    emit: &impl Fn(Status),
    trace: &mut DictationTrace,
) -> Flow {
    let (flow, end) = edit_steps(
        &job,
        editor,
        inserter,
        edits,
        failed_edit,
        events,
        emit,
        trace,
    )
    .await;
    if !matches!(end, EditEnd::Pasted(_)) {
        inserter.restore_clipboard();
    }
    let Some(id) = job.history else {
        return flow;
    };
    match end {
        EditEnd::Pasted(text) | EditEnd::Shown(text) => {
            let _ = trace.history_write(|| {
                history.edited(
                    id,
                    &EditRecord {
                        instruction: &job.instruction,
                        original: &job.selection,
                        result: &text,
                        transcript: &job.transcript,
                        language: job.language.as_deref(),
                    },
                )
            });
        }
        // R-27: kept for Retry, marked failed so it is never left recording.
        EditEnd::Retry(message) => {
            let _ = history.edit_failed(
                id,
                &message,
                &EditRecord {
                    instruction: &job.instruction,
                    original: &job.selection,
                    result: "",
                    transcript: &job.transcript,
                    language: job.language.as_deref(),
                },
            );
        }
        EditEnd::Dropped => {
            let _ = history.discard(id);
        }
    }
    flow
}

/// The steps of [`run_edit`]: the flow, and how the edit ended.
#[allow(clippy::too_many_arguments)]
async fn edit_steps<C: CleanupProvider + TextEditor, I: Inserter>(
    job: &FailedEdit,
    editor: &C,
    inserter: &mut I,
    edits: &Edits,
    failed_edit: &mut Option<FailedEdit>,
    events: &mut mpsc::Receiver<Event>,
    emit: &impl Fn(Status),
    trace: &mut DictationTrace,
) -> (Flow, EditEnd) {
    let words = match edit::length(&job.selection, &edits.config) {
        Length::Fits(words) => words,
        // R-10: never sent.
        Length::TooLong(_) => {
            emit(Status::SelectionTooLong {
                limit: edits.config.max_words,
            });
            return (Flow::Ended, EditEnd::Dropped);
        }
    };
    trace.edit(job.read, words, job.read_ms);
    emit(Status::Editing);
    trace.cleanup_started();
    // R-25: every piece is kept here and nothing is pasted until the whole answer has passed
    // `fit`; a provider that fails part-way leaves nothing behind.
    let mut answer = String::new();
    let outcome = {
        let mut on_text = |piece: &str| {
            if !piece.is_empty() && answer.is_empty() {
                trace.first_token();
            }
            answer.push_str(piece);
        };
        // R-24: a deadline that grows with the selection.
        let request = pin!(timeout(
            edit::deadline(words, &edits.config),
            editor.edit(
                &job.instruction,
                &job.selection,
                job.app.as_deref(),
                &mut on_text
            ),
        ));
        let mut warm = pin!(std::future::ready(()));
        let mut warming = false;
        wait(request, events, warm.as_mut(), &mut warming, emit).await
    };
    let mut fail = |message: String| {
        trace.fail("edit");
        *failed_edit = Some(job.clone());
        emit(Status::Failed {
            message: message.clone(),
            retry: true,
        });
        message
    };
    let text = match outcome {
        Waited::Done(Ok(Ok(()))) => match edit::fit(&answer, &job.selection) {
            Answer::Text(text) => text,
            Answer::NotAnEdit => {
                emit(Status::NotAnEdit);
                return (Flow::Ended, EditEnd::Dropped);
            }
            Answer::Empty => {
                let message = fail("Edit: the model gave no text".to_owned());
                return (Flow::Ended, EditEnd::Retry(message));
            }
        },
        // R-24.
        Waited::Done(Err(_)) => {
            let message = fail("Edit took too long".to_owned());
            return (Flow::Ended, EditEnd::Retry(message));
        }
        // R-25: the selection stays as it is; the message names the provider.
        Waited::Done(Ok(Err(error))) => {
            let message = fail(format!("Edit: {error}"));
            return (Flow::Ended, EditEnd::Retry(message));
        }
        // R-23.
        Waited::Cancelled => {
            emit(Status::Cancelled);
            return (Flow::Ended, EditEnd::Dropped);
        }
        Waited::Closed => return (Flow::Closed, EditEnd::Dropped),
    };
    let via = editor.fallback_used();
    if let Some(via) = &via {
        trace.cleanup_via(&via.provider, &via.model);
    }
    trace.ready(false);
    // R-18, R-19: paste only where the selection still is. The Accessibility reads can take a
    // few hundred milliseconds in a slow app, so they run on the blocking pool, and Esc still
    // cancels while they do.
    let check = {
        let (selection, probe) = (Arc::clone(&edits.selection), job.probe.clone());
        tokio::task::spawn_blocking(move || selection.still_focused(&probe))
    };
    let mut warm = pin!(std::future::ready(()));
    let mut warming = false;
    let focus = match wait(pin!(check), events, warm.as_mut(), &mut warming, emit).await {
        // A check that panicked cannot tell: show the card rather than paste blind.
        Waited::Done(focus) => focus.unwrap_or(Focus::Moved),
        Waited::Cancelled => {
            emit(Status::Cancelled);
            return (Flow::Ended, EditEnd::Dropped);
        }
        Waited::Closed => return (Flow::Closed, EditEnd::Dropped),
    };
    match focus {
        Focus::Same | Focus::CannotTell => {}
        Focus::Moved | Focus::ReadOnly => {
            trace.end(Outcome::Copied);
            emit(Status::Edited { text: text.clone() });
            return (Flow::Ended, EditEnd::Shown(text));
        }
    }
    emit(Status::Pasting);
    // R-17, R-21: one paste, so one ⌘Z undoes it; the paste puts the clipboard back (R-20).
    // R-17, R-25 (review of PR 324): a paste that fails must not lose the edit: it goes to the
    // card with Copy, as when focus moved.
    if inserter.paste(&text).await.is_err() {
        trace.fail("paste");
        emit(Status::Edited { text: text.clone() });
        return (Flow::Ended, EditEnd::Shown(text));
    }
    // Issue 561 (review of PR 568): an edit the inserter only copied replaced nothing: it goes
    // to the card with Copy, as when focus moved.
    if inserter.only_copied() {
        trace.end(Outcome::Copied);
        emit(Status::Edited { text: text.clone() });
        return (Flow::Ended, EditEnd::Shown(text));
    }
    trace.inserted();
    trace.end(Outcome::Pasted);
    emit(Status::Replaced {
        via: via.map(|v| v.name),
    });
    (Flow::Ended, EditEnd::Pasted(text))
}

/// R-13: a short transcript with its first letter capitalised and a full stop added when it
/// ends without one.
pub fn format_short(raw: &str) -> String {
    let raw = raw.trim();
    let mut text = String::with_capacity(raw.len() + 1);
    let mut capitalised = false;
    for c in raw.chars() {
        if !capitalised && c.is_alphabetic() {
            text.extend(c.to_uppercase());
            capitalised = true;
        } else {
            text.push(c);
        }
    }
    if !text.ends_with(['.', '!', '?', '…']) {
        text.push('.');
    }
    text
}
