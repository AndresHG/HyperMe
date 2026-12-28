//! The traits that keep platform and network code out of the core (design.md, "Traits").
//! Real implementations live in `hyperme-providers` and `hyperme-platform`; tests use fakes.
//!
//! Async methods return `impl Future + Send`, so the state machine's own future is `Send` and
//! the app can spawn it. Implementations may write them as `async fn`.

use std::fmt;
use std::future::Future;

/// What went wrong in a provider or a device. The message never contains a key (R-25).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    pub kind: ErrorKind,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorKind {
    /// The provider rejected the key (R-21).
    Auth,
    /// Could not connect, or the connection dropped (R-19).
    Network,
    /// The provider refused a new session: the account has as many open at once as its plan
    /// allows (Speechmatics `quota_exceeded`). Trying again shortly may work.
    Busy,
    /// The provider's rate limit or quota for the model is reached (HTTP 429, issue #1036).
    /// Its host asks nothing more of that model until the wait it named is over.
    Limited,
    /// The request is more than the provider takes in one, by the model's size or the plan's
    /// limit: the same request fails again (issue #1618).
    TooLong,
    /// A local device or OS service failed: microphone, clipboard.
    Device,
    /// The answer reached the most it may have and stopped halfway.
    CutOff,
    /// Anything else the provider answered.
    Other,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for Error {}

/// The final transcript of one dictation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Transcript {
    pub text: String,
    /// The language the provider detected, when it says (R-10).
    pub language: Option<String>,
    /// The fallback speech provider that transcribed it, when one did (specs/96, R-27).
    pub via: Option<Via>,
}

/// A streaming speech-to-text provider. It is never told which language to expect (R-10).
pub trait SpeechProvider {
    type Session: LiveSession + Send;

    /// Opens and configures a streaming session, on key-down.
    fn open(&self) -> impl Future<Output = Result<Self::Session, Error>> + Send;

    /// Replaces the words the next sessions give the model in advance: the dictionary's
    /// written forms, from [`crate::dictionary::Dictionary::speech_terms`] (#1043). Each
    /// provider keeps what its service takes; providers that take none ignore them.
    fn set_terms(&self, _terms: &[String]) {}
}

/// One dictation being streamed. Dropping it closes the session.
pub trait LiveSession {
    /// Sends one chunk of mono PCM16 at the provider's rate.
    fn send_audio(&mut self, pcm: &[i16]) -> impl Future<Output = Result<(), Error>> + Send;

    /// Key release: sends the provider's explicit finalize message and waits for the final
    /// transcript (R-9).
    fn finish(self) -> impl Future<Output = Result<Transcript, Error>> + Send;
}

/// The fallback provider that stood in for the main one (specs/96-provider-settings, R-27): for
/// the pill's "via" and the timing line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Via {
    /// The catalogue id, for the timing line and the trace.
    pub provider: String,
    pub model: String,
    /// As people write it, for the pill: "OpenAI".
    pub name: String,
}

/// A language model that rewrites a raw transcript into clean text.
pub trait CleanupProvider {
    /// Replaces the dictionary line the cleanup prompt carries (spec 93, R-4, R-10a). The line
    /// is `Dictionary::prompt_line()`. Providers that build no prompt ignore it.
    fn set_dictionary(&self, _line: &str) {}

    /// Opens the connection ahead of time, on key-down (R-2).
    fn warm(&self) -> impl Future<Output = Result<(), Error>> + Send;

    /// Streams the cleaned text of `raw`, calling `on_text` with each piece. `app` is the
    /// frontmost app's name (R-11).
    fn clean(
        &self,
        raw: &str,
        app: Option<&str>,
        on_text: &mut (dyn FnMut(&str) + Send),
    ) -> impl Future<Output = Result<(), Error>> + Send;

    /// The fallback that answered the last [`clean`](Self::clean), if one did (specs/96, R-24,
    /// R-27). Only one dictation runs at a time, so the engine reads it right after the call.
    fn fallback_used(&self) -> Option<Via> {
        None
    }

    /// Whether the main provider answered the last [`clean`](Self::clean) with its limit
    /// ([`ErrorKind::Limited`], issue #1036), whoever cleaned the text in the end. Read as
    /// [`fallback_used`](Self::fallback_used) is.
    fn main_limited(&self) -> bool {
        false
    }
}

/// A language model that rewrites the selected text as a spoken instruction asks (specs/151,
/// R-11 to R-15). Its own trait, so [`CleanupProvider`] and its fakes stay as they are; the
/// cleanup provider implements both, and the fallback wrapper forwards both (R-26). Which
/// fallback answered is read through [`CleanupProvider::fallback_used`], as for a cleanup.
pub trait TextEditor {
    /// Streams the replacement for `selection`, calling `on_text` with each piece. The answer
    /// is raw: [`crate::edit::fit`] makes it ready to paste. `app` is the frontmost app's name.
    fn edit(
        &self,
        instruction: &str,
        selection: &str,
        app: Option<&str>,
        on_text: &mut (dyn FnMut(&str) + Send),
    ) -> impl Future<Output = Result<(), Error>> + Send;
}

/// Microphone capture. While started, the platform glue sends each captured frame to the
/// state machine as `Event::Audio`.
pub trait Microphone {
    fn start(&mut self) -> Result<(), Error>;
    fn stop(&mut self);

    /// Lets one of HyperMe's own sounds, `length` long, be heard while recording. False when it
    /// must not play: the output is muted for the dictation and something else is playing on it
    /// (#1233 AC-6). A microphone that mutes nothing has nothing to do.
    fn hear_sound(&mut self, _length: std::time::Duration) -> bool {
        true
    }

    /// How long ago the first sample since the last start was captured (spec 25 AC-2: the first
    /// callback's arrival less its buffer length), read on the microphone's own clock (#1224).
    /// Asked once, when the first frame reaches the dictation, so the caller's clock and the
    /// microphone's meet at that instant. `None` when it is not known, or would mean waiting.
    fn first_sample_ago(&self) -> Option<std::time::Duration> {
        None
    }

    /// How the input in use is connected: `built_in`, `bluetooth`, `usb`, `virtual` or `other`,
    /// never its name or id (spec 671 AC-18, #1224). Asked once, with [`first_sample_ago`](Self::first_sample_ago). `None`
    /// when it is not known without asking the system, or would mean waiting.
    fn input_kind(&self) -> Option<&'static str> {
        None
    }
}

/// Puts text at the cursor of the frontmost app (R-15).
pub trait Inserter {
    fn paste(&mut self, text: &str) -> impl Future<Output = Result<(), Error>> + Send;

    /// Leaves `text` on the clipboard without pasting, for a retry whose app is no longer in
    /// front (R-31).
    fn copy(&mut self, text: &str) -> impl Future<Output = Result<(), Error>> + Send;

    /// Spec 151, R-7, R-8: copies the frontmost app's selection with the copy shortcut and
    /// returns its text, or `None` when the clipboard does not change within `wait`. The
    /// clipboard as it was before is kept: the next [`paste`](Self::paste) puts it back after
    /// pasting, or [`restore_clipboard`](Self::restore_clipboard) does (R-20). An inserter that
    /// cannot copy answers `None`; an error means the copy was refused, which says nothing about
    /// what is selected (#1498).
    fn copy_selection(
        &mut self,
        _wait: std::time::Duration,
    ) -> impl Future<Output = Result<Option<String>, Error>> + Send {
        async { Ok(None) }
    }

    /// Puts back the clipboard kept by [`copy_selection`](Self::copy_selection) when the edit
    /// ends without a paste, unless something else wrote to it since (R-20).
    fn restore_clipboard(&mut self) {}

    /// Whether the last [`paste`](Self::paste) only left the text on the clipboard, because the
    /// place it was meant for was gone or pasting would have put it in the wrong place (spec 391
    /// issue 561): the dictation then ends as copied, not pasted, so the user is told.
    fn only_copied(&mut self) -> bool {
        false
    }
}

/// Identifies the focused element at key-down, for the check before an edit's paste (spec 151,
/// R-18): the app's process id and the element's hash.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FocusId {
    pub pid: i32,
    pub element: usize,
}

/// What Accessibility says about the selection at key-down (spec 151, R-6, R-9).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Probe {
    /// Text is selected in the focused element.
    Text { text: String, focus: FocusId },
    /// The element exposes a selection, and it is empty.
    Empty,
    /// The app does not say, or did not answer in time: the copy fallback may try (R-7). The
    /// frontmost app's process id, when known, for the focus check on that path.
    Unknown { pid: Option<i32> },
    /// A secure text field, or secure input is on: never read, never copied (R-9).
    Secure,
}

/// Whether an edit may be pasted (spec 151, R-18, R-19).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    /// Same app, element and selected text, and editable.
    Same,
    /// Focus moved, or the selection changed: show the result with Copy instead.
    Moved,
    /// The element cannot be edited (a web page, a PDF): show the result with Copy.
    ReadOnly,
    /// The copy path, where there is no element to compare: the same app is in front.
    CannotTell,
}

/// Reads the selection of the frontmost app through Accessibility, without the clipboard or a
/// keystroke (spec 151, R-1, R-6, R-9, R-18, R-19). The ⌘C fallback is the inserter's
/// ([`Inserter::copy_selection`]), since it owns the clipboard. Costs nothing between calls.
pub trait Selection: Send + Sync {
    /// Called on key-down, off the recording path (R-1).
    fn probe(&self) -> Probe;
    /// Called just before the paste, with the probe from key-down.
    fn still_focused(&self, probe: &Probe) -> Focus;
}

/// Identifies one dictation in the history.
pub type DictationId = i64;

/// One voice edit for the history (spec 151, R-28).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EditRecord<'a> {
    /// What was said after the name: "make this shorter".
    pub instruction: &'a str,
    /// The selection before the edit.
    pub original: &'a str,
    /// The edited text, pasted or shown with Copy.
    pub result: &'a str,
    /// The speech transcript before the dictionary (spec 267, R-1).
    pub transcript: &'a str,
    pub language: Option<&'a str>,
}

/// The dictation history on disk (R-18, R-28, R-31): each dictation's audio, written while it
/// is captured, and its text. What is kept depends on the history setting: with history off,
/// a successful dictation leaves nothing behind, and a failed one keeps its audio for a retry.
pub trait History {
    /// A dictation starts recording, with the frontmost app's name.
    fn begin(&mut self, app: Option<&str>) -> Result<DictationId, Error>;
    /// Appends captured audio: mono PCM16 at the speech provider's rate.
    fn append(&mut self, id: DictationId, pcm: &[i16]) -> Result<(), Error>;
    /// The text was pasted or copied. `transcript` is the speech provider's text before the
    /// dictionary, kept for benchmarks (spec 267, R-1).
    fn done(
        &mut self,
        id: DictationId,
        text: &str,
        transcript: &str,
        language: Option<&str>,
    ) -> Result<(), Error>;
    /// A voice edit replaced a selection, or was shown with Copy (spec 151, R-28): kept as one
    /// row with its instruction, the original selection and the edited text, under the same
    /// rules as [`done`](Self::done). A history without edit columns keeps the result as a
    /// dictation's text.
    fn edited(&mut self, id: DictationId, edit: &EditRecord<'_>) -> Result<(), Error> {
        self.done(id, edit.result, edit.transcript, edit.language)
    }
    /// A voice edit failed and is offered for Retry (spec 151, R-27, R-28): the row is marked
    /// failed, with its instruction and original, so it is never left recording. A successful
    /// Retry then calls [`edited`](Self::edited) on the same row.
    fn edit_failed(
        &mut self,
        id: DictationId,
        message: &str,
        edit: &EditRecord<'_>,
    ) -> Result<(), Error> {
        let _ = edit;
        self.failed(id, message)
    }
    /// The dictation failed; its audio stays for a retry.
    fn failed(&mut self, id: DictationId, message: &str) -> Result<(), Error>;
    /// Cancelled once recording had ended (#1486): it is offered for Undo, so its audio stays,
    /// and it is listed as cancelled.
    fn cancelled(&mut self, id: DictationId) -> Result<(), Error> {
        self.failed(id, "Cancelled")
    }
    /// The Undo of a [`cancelled`](Self::cancelled) dictation is no longer offered. With history
    /// off nothing is left behind.
    fn undo_over(&mut self, _id: DictationId) -> Result<(), Error> {
        Ok(())
    }
    /// Cancelled, or nothing was heard: the dictation and its audio are deleted.
    fn discard(&mut self, id: DictationId) -> Result<(), Error>;
    /// The saved audio of a dictation, for a retry.
    fn audio(&self, id: DictationId) -> Result<Vec<i16>, Error>;
    /// The app a dictation was dictated into, for the cleanup prompt of a retry from Home
    /// (#98 R-16).
    fn app(&self, id: DictationId) -> Result<Option<String>, Error>;
    /// A retry from Home succeeded: the dictation's text is replaced, its audio kept (#98
    /// R-16). With history off, nothing is left behind, as with [`done`](Self::done).
    fn replace_text(
        &mut self,
        id: DictationId,
        text: &str,
        language: Option<&str>,
    ) -> Result<(), Error>;
}

/// A correction for the personal dictionary, from Home's "Fix a word" (#98 R-17, R-20): the
/// word or phrase the speech model heard, and what it should be. The hand-off agreed with the
/// dictionary (#93), which owns the implementation and storage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Correction {
    pub heard: String,
    pub wanted: String,
    /// The dictation it was fixed in, if any.
    pub dictation: Option<DictationId>,
    /// That dictation's language, if known.
    pub language: Option<String>,
    /// The user confirmed a [`Refusal::CommonWord`] warning.
    pub confirmed_common: bool,
}

/// What became of a correction that was not refused outright.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Added {
    Added,
    /// Not added yet: send it again with `confirmed_common` if the user confirms.
    NeedsConfirm(Refusal),
}

/// Why a correction needs the user's confirmation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// The heard word is common and would be replaced everywhere.
    CommonWord,
}

/// The personal dictionary, as Home sees it (#98 R-20). Hard refusals (too long, duplicate,
/// list full) are an `Err` with a message to show.
pub trait Dictionary {
    fn add_correction(&mut self, c: Correction) -> Result<Added, Error>;
}

/// Watches the field HyperMe just pasted into, so the dictionary can learn from the user's
/// fixes (spec 93, R-16, R-20, R-21). The rules are [`crate::field_watch::FieldWatch`]; an
/// implementation reports what the OS shows and costs nothing between watches.
pub trait FieldWatcher: Send + Sync {
    /// Starts watching after `pasted` went into the focused field, ending any watch before it.
    /// When the watch ends with the stretch changed, `done` gets the pasted text and what the
    /// stretch holds. A field that must not or cannot be read is not watched.
    fn watch(&self, pasted: String, done: Box<dyn FnOnce(String, String) + Send>);
    /// Ends the watch now, because the next dictation started (R-20).
    fn stop(&self);
}

/// The start and stop sounds (R-32), and the warning before the maximum length (R-7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sound {
    Start,
    Stop,
    /// Ten seconds are left (#1233): one tone, [`crate::audio::WARNING_HZ`].
    Ending,
}

/// Plays a sound without blocking.
pub trait Sounds {
    fn play(&self, sound: Sound);
}

/// What the user is typing into.
pub trait FocusInfo {
    /// The frontmost app's name, for the cleanup prompt (R-11).
    fn frontmost_app(&self) -> Option<String>;

    /// Whether secure input is on, as it is while a password field has focus (R-17).
    fn secure_input(&self) -> bool;
}

/// One dictation's stage timings (R-30). Numbers, the language code and flags only: never any
/// text. `first_audio_ms` and `release_ms` count from key-down (when the engine took it), and
/// `first_sample_ms` from the key press itself; the rest count from key release,
/// like flowbench's columns (`stt_ms`, `first_ms`, `total_ms`), so results compare with Phase 0.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimingLine {
    /// The first captured frame. `None` if no audio arrived.
    pub first_audio_ms: Option<u64>,
    /// Key press to the first captured sample, spec 25 AC-2's measure (#1224): the press's wait for
    /// the engine is in it. `None` if no audio arrived, the microphone could not tell, or no key
    /// started the dictation.
    pub first_sample_ms: Option<u64>,
    /// Key release, or the maximum length.
    pub release_ms: u64,
    /// The final transcript.
    pub stt_ms: u64,
    /// The first cleaned token. `None` for a short dictation (no cleanup) or a fallback.
    pub first_ms: Option<u64>,
    /// The text ready: cleaned, short-formatted, or raw after a fallback.
    pub total_ms: u64,
    /// The paste shortcut sent.
    pub paste_ms: u64,
    pub language: Option<String>,
    pub words: usize,
    /// The raw transcript was used (deadline or cleanup error).
    pub fallback: bool,
    /// The fallback speech provider and model that answered, when one did (specs/96, R-27).
    pub speech_via: Option<(String, String)>,
    /// The fallback cleanup provider and model that answered, when one did (specs/96, R-27).
    pub cleanup_via: Option<(String, String)>,
    /// A voice edit's selection (spec 151, R-29); `None` for a dictation.
    pub edit: Option<EditTiming>,
}

/// How a voice edit's selection was read (spec 151, R-29). Numbers and a word, never text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditTiming {
    /// `ax` (Accessibility) or `copy` (the Cmd+C fallback).
    pub read: String,
    /// The selection's length in words.
    pub words: usize,
    /// How long reading it took.
    pub read_ms: u64,
}

/// Where timing lines go when the timing log is on (R-30). The state machine calls it once per
/// pasted dictation, and never when the setting is off.
pub trait TimingLog {
    fn record(&mut self, line: &TimingLine);
}
