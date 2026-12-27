//! Fakes for every trait the state machine uses, and a harness that runs it. They record what
//! happened, with the time on tokio's clock, in one shared [`Log`].

#![allow(dead_code)]

pub mod tasks;

use std::sync::{Arc, Mutex};
use std::time::Duration;

use std::collections::BTreeMap;

use hyperme_core::dictation::{Engine, Event, Parts, Providers, Settings, Status};
use hyperme_core::trace::{FinishedTrace, TimingSink, TraceLayer, TraceSink};
use hyperme_core::traits::{
    Added, CleanupProvider, Correction, DictationId, Dictionary, Error, ErrorKind, FocusInfo,
    History, Inserter, LiveSession, Microphone, Sound, Sounds, SpeechProvider, TimingLine,
    TimingLog, Transcript,
};
use std::sync::atomic::{AtomicBool, Ordering};
use tokio::sync::{mpsc, watch};
use tokio::time::{Instant, sleep};
use tracing::instrument::WithSubscriber;
use tracing_subscriber::layer::SubscriberExt;

/// What happened, in order, with when.
#[derive(Clone)]
pub struct Log {
    start: Instant,
    entries: Arc<Mutex<Vec<(Duration, String)>>>,
    /// The microphone's output is muted and something plays on it (#1233 AC-6).
    pub output_busy: Arc<AtomicBool>,
}

impl Log {
    pub fn new() -> Self {
        Log {
            start: Instant::now(),
            entries: Arc::default(),
            output_busy: Arc::default(),
        }
    }

    pub fn push(&self, what: impl Into<String>) {
        let at = self.start.elapsed();
        self.entries.lock().unwrap().push((at, what.into()));
    }

    pub fn entries(&self) -> Vec<String> {
        self.entries
            .lock()
            .unwrap()
            .iter()
            .map(|(_, what)| what.clone())
            .collect()
    }

    /// When `what` first happened, in ms from the log's start.
    pub fn at(&self, what: &str) -> Option<u128> {
        let entries = self.entries.lock().unwrap();
        entries
            .iter()
            .find(|(_, w)| w == what)
            .map(|(at, _)| at.as_millis())
    }

    pub fn has(&self, what: &str) -> bool {
        self.at(what).is_some()
    }

    /// Index of the first entry equal to `what`.
    pub fn index(&self, what: &str) -> usize {
        self.entries()
            .iter()
            .position(|w| w == what)
            .unwrap_or_else(|| panic!("no `{what}` in {:?}", self.entries()))
    }

    pub fn pasted(&self) -> Vec<String> {
        self.entries()
            .iter()
            .filter_map(|w| w.strip_prefix("paste: ").map(str::to_owned))
            .collect()
    }
}

pub fn err(kind: ErrorKind, message: &str) -> Error {
    Error {
        kind,
        message: message.to_owned(),
    }
}

pub struct FakeMic {
    pub log: Log,
}

impl Microphone for FakeMic {
    fn start(&mut self) -> Result<(), Error> {
        self.log.push("mic start");
        Ok(())
    }

    fn stop(&mut self) {
        self.log.push("mic stop");
    }

    fn hear_sound(&mut self, length: Duration) -> bool {
        self.log
            .push(format!("output back {} ms", length.as_millis()));
        !self.log.output_busy.load(Ordering::SeqCst)
    }

    /// #1224: its first sample was captured 21 ms before the first frame, as with two
    /// 512-frame buffers at 48 kHz.
    fn first_sample_ago(&self) -> Option<Duration> {
        Some(Duration::from_millis(21))
    }

    fn input_kind(&self) -> Option<&'static str> {
        Some("bluetooth")
    }
}

#[derive(Clone)]
pub struct FakeSpeech {
    pub log: Log,
    pub open_delay: Duration,
    pub open_error: Option<Error>,
    pub finish_delay: Duration,
    /// Shared by every session, so a test can make the next attempt succeed.
    pub finish_error: Arc<Mutex<Option<Error>>>,
    pub transcript: String,
    pub language: Option<String>,
    /// The fallback named on the transcript, as a fallback session would.
    pub via: Option<hyperme_core::traits::Via>,
    /// How long the next sends take, in turn (#1481); `Duration::MAX` never returns.
    pub sends: Arc<Mutex<std::collections::VecDeque<Duration>>>,
    /// Every other send takes this many times as long as its audio lasts (#1481): 2 is a network
    /// at half the speed the audio needs.
    pub slower: u32,
}

impl FakeSpeech {
    pub fn new(log: &Log, transcript: &str) -> Self {
        FakeSpeech {
            log: log.clone(),
            open_delay: Duration::ZERO,
            open_error: None,
            finish_delay: Duration::ZERO,
            finish_error: Arc::default(),
            transcript: transcript.to_owned(),
            language: Some("en".to_owned()),
            via: None,
            sends: Arc::default(),
            slower: 0,
        }
    }
}

pub struct FakeSession {
    speech: FakeSpeech,
}

impl SpeechProvider for FakeSpeech {
    type Session = FakeSession;

    fn set_terms(&self, terms: &[String]) {
        self.log.push(format!("terms: {}", terms.join(", ")));
    }

    async fn open(&self) -> Result<FakeSession, Error> {
        self.log.push("speech open start");
        if !self.open_delay.is_zero() {
            sleep(self.open_delay).await;
        }
        if let Some(error) = self.open_error.clone() {
            self.log.push("speech open failed");
            return Err(error);
        }
        self.log.push("speech opened");
        Ok(FakeSession {
            speech: self.clone(),
        })
    }
}

impl LiveSession for FakeSession {
    async fn send_audio(&mut self, pcm: &[i16]) -> Result<(), Error> {
        let next = self.speech.sends.lock().unwrap().pop_front();
        match next.unwrap_or(ms(pcm.len() as u64 / 24) * self.speech.slower) {
            Duration::MAX => std::future::pending().await,
            Duration::ZERO => {}
            takes => sleep(takes).await,
        }
        let first = pcm.first().copied().unwrap_or_default();
        self.speech
            .log
            .push(format!("audio {} from {first}", pcm.len()));
        Ok(())
    }

    async fn finish(self) -> Result<Transcript, Error> {
        let log = self.speech.log.clone();
        log.push("finalize");
        if !self.speech.finish_delay.is_zero() {
            sleep(self.speech.finish_delay).await;
        }
        if let Some(error) = self.speech.finish_error.lock().unwrap().clone() {
            return Err(error);
        }
        log.push("final transcript");
        Ok(Transcript {
            text: self.speech.transcript.clone(),
            language: self.speech.language.clone(),
            via: self.speech.via.clone(),
        })
    }
}

impl Drop for FakeSession {
    fn drop(&mut self) {
        self.speech.log.push("session closed");
    }
}

pub struct FakeCleanup {
    pub log: Log,
    pub warm_delay: Duration,
    pub delay: Duration,
    pub reply: Result<String, Error>,
    /// What `fallback_used` answers, as a fallback wrapper would after the call.
    pub via: Option<hyperme_core::traits::Via>,
    /// Spec 151: what a voice edit answers, and after how long.
    pub edit_reply: Result<String, Error>,
    pub edit_delay: Duration,
    /// What `warm` answers after its delay: `None` is `Ok`.
    pub warm_error: Option<Error>,
    /// What `main_limited` answers, as a fallback wrapper would after the call (issue #1036).
    pub limited: bool,
}

impl FakeCleanup {
    pub fn new(log: &Log, reply: &str) -> Self {
        FakeCleanup {
            log: log.clone(),
            warm_delay: Duration::ZERO,
            delay: Duration::ZERO,
            reply: Ok(reply.to_owned()),
            via: None,
            edit_reply: Ok("Edited.".to_owned()),
            edit_delay: Duration::ZERO,
            warm_error: None,
            limited: false,
        }
    }
}

impl CleanupProvider for FakeCleanup {
    fn set_dictionary(&self, line: &str) {
        self.log.push(format!("dictionary:{line}"));
    }

    async fn warm(&self) -> Result<(), Error> {
        self.log.push("warm start");
        if !self.warm_delay.is_zero() {
            sleep(self.warm_delay).await;
        }
        self.log.push("warmed");
        self.warm_error.clone().map_or(Ok(()), Err)
    }

    async fn clean(
        &self,
        raw: &str,
        app: Option<&str>,
        on_text: &mut (dyn FnMut(&str) + Send),
    ) -> Result<(), Error> {
        self.log
            .push(format!("clean: {raw} [{}]", app.unwrap_or("-")));
        if !self.delay.is_zero() {
            sleep(self.delay).await;
        }
        let reply = self.reply.clone()?;
        // Two pieces, as a stream would deliver them.
        let (a, b) = reply.split_at(reply.len() / 2);
        on_text(a);
        on_text(b);
        Ok(())
    }

    fn fallback_used(&self) -> Option<hyperme_core::traits::Via> {
        self.via.clone()
    }

    fn main_limited(&self) -> bool {
        self.limited
    }
}

impl hyperme_core::traits::TextEditor for FakeCleanup {
    async fn edit(
        &self,
        instruction: &str,
        selection: &str,
        app: Option<&str>,
        on_text: &mut (dyn FnMut(&str) + Send),
    ) -> Result<(), Error> {
        self.log.push(format!(
            "edit: {instruction} | {selection} [{}]",
            app.unwrap_or("-")
        ));
        if !self.edit_delay.is_zero() {
            sleep(self.edit_delay).await;
        }
        let reply = self.edit_reply.clone()?;
        let (a, b) = reply.split_at(reply.len() / 2);
        on_text(a);
        on_text(b);
        Ok(())
    }
}

pub struct FakeInserter {
    pub log: Log,
    /// Spec 151, R-7: what the frontmost app copies on Cmd+C; `None` copies nothing.
    pub copies: Option<String>,
    /// Every Cmd+C is refused, as once HyperMe is ending (#1498).
    pub copy_refused: bool,
    /// Every paste fails, as when the paste shortcut cannot be sent.
    pub paste_fails: bool,
    /// Every paste only copies, as when the field it was meant for is gone (issue 561).
    pub only_copies: bool,
}

impl Inserter for FakeInserter {
    fn only_copied(&mut self) -> bool {
        self.only_copies
    }

    async fn copy_selection(&mut self, wait: Duration) -> Result<Option<String>, Error> {
        self.log.push("copy selection");
        if self.copy_refused {
            return Err(err(ErrorKind::Device, "HyperMe is ending"));
        }
        if self.copies.is_none() {
            sleep(wait).await;
        }
        Ok(self.copies.clone())
    }

    fn restore_clipboard(&mut self) {
        self.log.push("restore clipboard");
    }

    async fn paste(&mut self, text: &str) -> Result<(), Error> {
        if self.paste_fails {
            self.log.push(format!("paste failed: {text}"));
            return Err(err(ErrorKind::Device, "could not send the paste shortcut"));
        }
        self.log.push(format!("paste: {text}"));
        Ok(())
    }

    async fn copy(&mut self, text: &str) -> Result<(), Error> {
        self.log.push(format!("copy: {text}"));
        Ok(())
    }
}

/// A history in memory. Logs each call; keeps each dictation's audio.
#[derive(Clone)]
pub struct FakeHistory {
    pub log: Log,
    pub audio: Arc<Mutex<BTreeMap<DictationId, Vec<i16>>>>,
    /// The app each dictation was dictated into.
    apps: Arc<Mutex<BTreeMap<DictationId, Option<String>>>>,
    /// The speech transcript each `done` was given (spec 267, R-1).
    pub transcripts: Arc<Mutex<BTreeMap<DictationId, String>>>,
    next: Arc<Mutex<DictationId>>,
    /// Every write fails, as with a full disk (spec 235, AC-2).
    broken: bool,
    /// The sound of a cancelled dictation cannot be kept (#1486 AC-6).
    pub cancel_fails: bool,
    /// How long the first append of a dictation holds its thread, and each one after it (#1485):
    /// a disk that does not answer, and one slower than the sound.
    pub append_blocks: (Duration, Duration),
    /// The samples appended to all dictations, the discarded ones too.
    pub appended: Arc<Mutex<usize>>,
}

impl FakeHistory {
    pub fn new(log: &Log) -> Self {
        FakeHistory {
            log: log.clone(),
            audio: Arc::default(),
            apps: Arc::default(),
            transcripts: Arc::default(),
            next: Arc::default(),
            broken: false,
            cancel_fails: false,
            append_blocks: Default::default(),
            appended: Arc::default(),
        }
    }

    /// A history whose every write fails (spec 235, AC-2).
    pub fn broken(log: &Log) -> Self {
        FakeHistory {
            broken: true,
            ..Self::new(log)
        }
    }

    /// Dictation `id` deleted in History; as in the store, the next one gets its number.
    pub fn delete_newest(&self, id: DictationId) {
        self.audio.lock().unwrap().remove(&id);
        *self.next.lock().unwrap() = id - 1;
    }

    pub fn samples(&self, id: DictationId) -> usize {
        self.audio.lock().unwrap().get(&id).map_or(0, Vec::len)
    }
}

impl History for FakeHistory {
    fn begin(&mut self, app: Option<&str>) -> Result<DictationId, Error> {
        if self.broken {
            self.log.push("history begin failed".to_owned());
            return Err(err(ErrorKind::Device, "history: disk full"));
        }
        let mut next = self.next.lock().unwrap();
        *next += 1;
        self.audio.lock().unwrap().insert(*next, Vec::new());
        self.apps
            .lock()
            .unwrap()
            .insert(*next, app.map(str::to_owned));
        self.log
            .push(format!("history begin {} [{}]", *next, app.unwrap_or("-")));
        Ok(*next)
    }

    fn append(&mut self, id: DictationId, pcm: &[i16]) -> Result<(), Error> {
        let (first, rest) = self.append_blocks;
        std::thread::sleep(if self.samples(id) == 0 { first } else { rest });
        self.audio
            .lock()
            .unwrap()
            .get_mut(&id)
            .unwrap()
            .extend_from_slice(pcm);
        *self.appended.lock().unwrap() += pcm.len();
        Ok(())
    }

    fn done(
        &mut self,
        id: DictationId,
        text: &str,
        transcript: &str,
        language: Option<&str>,
    ) -> Result<(), Error> {
        self.transcripts
            .lock()
            .unwrap()
            .insert(id, transcript.to_owned());
        self.log.push(format!(
            "history done {id}: {text} ({})",
            language.unwrap_or("-")
        ));
        Ok(())
    }

    fn edited(
        &mut self,
        id: DictationId,
        edit: &hyperme_core::traits::EditRecord<'_>,
    ) -> Result<(), Error> {
        self.log.push(format!(
            "history edit {id}: {} | {} -> {}",
            edit.instruction, edit.original, edit.result
        ));
        Ok(())
    }

    fn edit_failed(
        &mut self,
        id: DictationId,
        message: &str,
        edit: &hyperme_core::traits::EditRecord<'_>,
    ) -> Result<(), Error> {
        self.log.push(format!(
            "history edit failed {id}: {} | {message}",
            edit.instruction
        ));
        Ok(())
    }

    fn failed(&mut self, id: DictationId, _message: &str) -> Result<(), Error> {
        self.log.push(format!("history failed {id}"));
        Ok(())
    }

    fn cancelled(&mut self, id: DictationId) -> Result<(), Error> {
        if self.cancel_fails {
            return Err(err(ErrorKind::Device, "history: disk full"));
        }
        self.log.push(format!("history cancelled {id}"));
        Ok(())
    }

    fn undo_over(&mut self, id: DictationId) -> Result<(), Error> {
        self.log.push(format!("history undo over {id}"));
        Ok(())
    }

    fn discard(&mut self, id: DictationId) -> Result<(), Error> {
        self.audio.lock().unwrap().remove(&id);
        self.log.push(format!("history discard {id}"));
        Ok(())
    }

    fn audio(&self, id: DictationId) -> Result<Vec<i16>, Error> {
        self.audio
            .lock()
            .unwrap()
            .get(&id)
            .cloned()
            .ok_or_else(|| err(ErrorKind::Other, "no such dictation"))
    }

    fn app(&self, id: DictationId) -> Result<Option<String>, Error> {
        self.apps
            .lock()
            .unwrap()
            .get(&id)
            .cloned()
            .ok_or_else(|| err(ErrorKind::Other, "no such dictation"))
    }

    fn replace_text(
        &mut self,
        id: DictationId,
        text: &str,
        language: Option<&str>,
    ) -> Result<(), Error> {
        self.log.push(format!(
            "history replace {id}: {text} ({})",
            language.unwrap_or("-")
        ));
        Ok(())
    }
}

/// A dictionary that records every correction and answers from a queue: `Ok(Added::Added)`
/// once the queue is empty (#98 R-20).
#[derive(Default)]
pub struct FakeDictionary {
    pub corrections: Vec<Correction>,
    pub answers: std::collections::VecDeque<Result<Added, Error>>,
}

impl Dictionary for FakeDictionary {
    fn add_correction(&mut self, c: Correction) -> Result<Added, Error> {
        self.corrections.push(c);
        self.answers.pop_front().unwrap_or(Ok(Added::Added))
    }
}

/// Collects timing lines.
#[derive(Clone, Default)]
pub struct FakeTiming {
    pub lines: Arc<Mutex<Vec<TimingLine>>>,
}

/// Collects every finished trace (spec 182).
#[derive(Clone, Default)]
pub struct FakeTraces {
    pub traces: Arc<Mutex<Vec<FinishedTrace>>>,
}

impl FakeTraces {
    pub fn all(&self) -> Vec<FinishedTrace> {
        self.traces.lock().unwrap().clone()
    }
}

impl TraceSink for FakeTraces {
    fn finished(&self, trace: &FinishedTrace) {
        self.traces.lock().unwrap().push(trace.clone());
    }
}

impl TimingLog for FakeTiming {
    fn record(&mut self, line: &TimingLine) {
        self.lines.lock().unwrap().push(line.clone());
    }
}

pub struct FakeSounds {
    pub log: Log,
    /// How long the start sound holds the caller's thread, as `NSSound` may (#441).
    pub start_blocks: Duration,
}

impl Sounds for FakeSounds {
    fn play(&self, sound: Sound) {
        if sound == Sound::Start && !self.start_blocks.is_zero() {
            std::thread::sleep(self.start_blocks);
        }
        self.log.push(format!("sound {sound:?}"));
    }
}

pub struct FakeFocus {
    /// Whether a password field has focus (secure input on).
    pub secure: bool,
    /// Secure input turned on while the engine runs, after key-down (spec 151, R-9).
    pub secure_now: Arc<AtomicBool>,
    /// The frontmost app; changeable while the engine runs.
    pub app: Arc<Mutex<String>>,
    /// How long reading the frontmost app holds the caller's thread, as a busy Mac may.
    pub app_blocks: Duration,
}

impl FakeFocus {
    pub fn textedit() -> Self {
        FakeFocus {
            secure: false,
            secure_now: Arc::default(),
            app: Arc::new(Mutex::new("TextEdit".to_owned())),
            app_blocks: Duration::ZERO,
        }
    }
}

impl FocusInfo for FakeFocus {
    fn frontmost_app(&self) -> Option<String> {
        if !self.app_blocks.is_zero() {
            std::thread::sleep(self.app_blocks);
        }
        Some(self.app.lock().unwrap().clone())
    }

    fn secure_input(&self) -> bool {
        self.secure || self.secure_now.load(std::sync::atomic::Ordering::SeqCst)
    }
}

/// Spec 151: what Accessibility reports at key-down, and whether focus stays.
pub struct FakeSelection {
    pub log: Log,
    pub probe: hyperme_core::traits::Probe,
    /// How long the probe blocks its thread, as a slow app would.
    pub probe_delay: Duration,
    pub focus: hyperme_core::traits::Focus,
    /// How long the focus check blocks its thread, as a slow app would.
    pub focus_delay: Duration,
}

impl FakeSelection {
    /// "A long text." selected in TextEdit, focus kept.
    pub fn text(log: &Log, text: &str) -> Self {
        FakeSelection {
            log: log.clone(),
            probe: hyperme_core::traits::Probe::Text {
                text: text.to_owned(),
                focus: hyperme_core::traits::FocusId { pid: 7, element: 1 },
            },
            probe_delay: Duration::ZERO,
            focus: hyperme_core::traits::Focus::Same,
            focus_delay: Duration::ZERO,
        }
    }

    pub fn with(log: &Log, probe: hyperme_core::traits::Probe) -> Self {
        FakeSelection {
            probe,
            ..Self::text(log, "")
        }
    }
}

impl hyperme_core::traits::Selection for FakeSelection {
    fn probe(&self) -> hyperme_core::traits::Probe {
        self.log.push("probe start");
        if !self.probe_delay.is_zero() {
            std::thread::sleep(self.probe_delay);
        }
        self.log.push("probe done");
        self.probe.clone()
    }

    fn still_focused(&self, _probe: &hyperme_core::traits::Probe) -> hyperme_core::traits::Focus {
        self.log.push("focus check");
        if !self.focus_delay.is_zero() {
            std::thread::sleep(self.focus_delay);
        }
        self.focus
    }
}

/// Voice edits for a test engine (spec 151).
pub struct FakeEdits {
    pub selection: FakeSelection,
    /// What Cmd+C copies, for the copy fallback.
    pub copies: Option<String>,
    /// Every Cmd+C is refused (#1498).
    pub copy_refused: bool,
    /// Every paste fails.
    pub paste_fails: bool,
    /// Every paste only copies (issue 561).
    pub only_copies: bool,
    /// A question handler (spec 27, spec 271), answering every question with this.
    pub questions: Option<FakeQuestions>,
    /// A command handler (spec 27, slice 6), answering every command with this.
    pub commands: Option<FakeCommands>,
    /// A mail thread's answer card is on screen (spec 381 R-23).
    pub in_mail: bool,
    /// The agent's door is open: a question goes to the command handler first (spec 922 R-2a).
    pub door: bool,
}

impl FakeEdits {
    pub fn on(selection: FakeSelection) -> Self {
        FakeEdits {
            selection,
            copies: None,
            copy_refused: false,
            paste_fails: false,
            only_copies: false,
            questions: None,
            commands: None,
            in_mail: false,
            door: false,
        }
    }
}

/// A [`FakeCommands`] that says whether a mail thread's answer card is open (spec 381 R-23), and
/// whether questions come to it first (spec 922 R-2a).
struct MailAware {
    inner: FakeCommands,
    in_mail: bool,
    door: bool,
}

impl hyperme_core::commands::handler::CommandHandler for MailAware {
    fn run(
        &self,
        command: hyperme_core::commands::handler::Command,
    ) -> std::pin::Pin<
        Box<dyn std::future::Future<Output = hyperme_core::commands::handler::Ran> + Send + '_>,
    > {
        self.inner.run(command)
    }

    fn in_mail_thread(&self) -> bool {
        self.in_mail
    }

    fn routes_question(&self, _: &str) -> bool {
        self.door
    }
}

/// A command handler that logs what it is given and answers `ran`; `None` never answers.
pub struct FakeCommands {
    pub log: Log,
    pub ran: Option<hyperme_core::commands::handler::Ran>,
}

impl hyperme_core::commands::handler::CommandHandler for FakeCommands {
    fn run(
        &self,
        command: hyperme_core::commands::handler::Command,
    ) -> std::pin::Pin<
        Box<dyn std::future::Future<Output = hyperme_core::commands::handler::Ran> + Send + '_>,
    > {
        self.log.push(format!(
            "command: {} | words {} | id {:?} | app {:?}{}{}",
            command.text,
            command.words,
            command.dictation,
            command.app,
            command
                .selection
                .map(|s| format!(" | selection {s:?}"))
                .unwrap_or_default(),
            if command.left_out.is_some() {
                " | selection left out"
            } else {
                ""
            }
        ));
        let ran = self.ran.clone();
        Box::pin(async move {
            match ran {
                Some(ran) => ran,
                None => std::future::pending().await,
            }
        })
    }
}

/// A question handler that logs what it is asked and answers `answer`; `None` never answers.
/// `holds` sets the question's kept flag first, as Chat does once its thread holds it (and
/// lets the agent's answer go on). An answer that `takes` time logs "question answered" when it comes.
pub struct FakeQuestions {
    pub log: Log,
    pub answer: Option<hyperme_core::commands::questions::Asked>,
    pub holds: bool,
    pub takes: Duration,
}

impl hyperme_core::commands::questions::QuestionHandler for FakeQuestions {
    fn ask(
        &self,
        question: hyperme_core::commands::questions::Question,
    ) -> std::pin::Pin<
        Box<dyn std::future::Future<Output = hyperme_core::commands::questions::Asked> + Send + '_>,
    > {
        self.log.push(format!(
            "question: {} | id {:?} | selection {:?} | app {:?}{}",
            question.text,
            question.dictation,
            question.selection,
            question.app,
            if question.work_it_out { " | agent" } else { "" }
        ));
        if self.holds {
            match question.work_it_out {
                true => question.kept.set_and_go_on(),
                false => question.kept.set(),
            }
        }
        /// Says when the handler's future is dropped with no answer given.
        struct Dropped<'a>(&'a Log, bool);
        impl Drop for Dropped<'_> {
            fn drop(&mut self) {
                if self.1 {
                    self.0.push("question dropped");
                }
            }
        }
        let answer = self.answer.clone();
        Box::pin(async move {
            let mut dropped = Dropped(&self.log, true);
            if !self.takes.is_zero() {
                sleep(self.takes).await;
                self.log.push("question answered");
            }
            match answer {
                Some(answer) => {
                    dropped.1 = false;
                    answer
                }
                None => std::future::pending().await,
            }
        })
    }
}

pub fn settings() -> Settings {
    Settings::from_config(&hyperme_core::config::Config::default())
}

/// A running engine: send events, read statuses.
pub struct Harness {
    pub events: mpsc::Sender<Event>,
    /// Where a changed dictionary goes (spec 93, R-10a).
    pub dictionary: hyperme_core::dictation::DictionaryUpdates,
    /// Each pasted dictation, as the app's learning hears of it (spec 93, D6).
    pub pasted: mpsc::UnboundedReceiver<hyperme_core::dictation::Pasted>,
    /// The sound as the level meter hears of it, with room for four blocks as in the app (#1485).
    pub sound: mpsc::Receiver<Vec<i16>>,
    pub status: mpsc::UnboundedReceiver<Status>,
    pub log: Log,
    /// Replaces the providers, as Settings does (specs/96-provider-settings, R-8).
    pub switch: watch::Sender<Arc<Providers<FakeSpeech, FakeCleanup>>>,
    /// Every finished trace of this engine (spec 182).
    pub traces: FakeTraces,
}

impl Harness {
    pub fn start(log: &Log, speech: FakeSpeech, cleanup: FakeCleanup, settings: Settings) -> Self {
        Self::start_with(log, speech, cleanup, settings, FakeFocus::textedit())
    }

    pub fn start_with(
        log: &Log,
        speech: FakeSpeech,
        cleanup: FakeCleanup,
        settings: Settings,
        focus: FakeFocus,
    ) -> Self {
        Self::start_full(log, speech, cleanup, settings, focus, FakeHistory::new(log))
    }

    /// An engine whose start sound holds its thread for `blocks` (#441).
    pub fn start_slow_sound(
        log: &Log,
        speech: FakeSpeech,
        cleanup: FakeCleanup,
        settings: Settings,
        blocks: Duration,
    ) -> Self {
        Self::start_edits(
            log,
            speech,
            cleanup,
            settings,
            FakeFocus::textedit(),
            FakeHistory::new(log),
            (FakeTiming::default(), false),
            true,
            None,
            blocks,
        )
    }

    pub fn start_timed(
        log: &Log,
        speech: FakeSpeech,
        cleanup: FakeCleanup,
        settings: Settings,
        timing: FakeTiming,
        timing_on: bool,
    ) -> Self {
        Self::start_parts(
            log,
            speech,
            cleanup,
            settings,
            FakeFocus::textedit(),
            FakeHistory::new(log),
            (timing, timing_on),
            true,
        )
    }

    /// An engine with no subscriber at all: the "before" of spec 182's overhead measure (AC-11).
    pub fn start_untraced(
        log: &Log,
        speech: FakeSpeech,
        cleanup: FakeCleanup,
        settings: Settings,
    ) -> Self {
        Self::start_parts(
            log,
            speech,
            cleanup,
            settings,
            FakeFocus::textedit(),
            FakeHistory::new(log),
            (FakeTiming::default(), false),
            false,
        )
    }

    pub fn start_full(
        log: &Log,
        speech: FakeSpeech,
        cleanup: FakeCleanup,
        settings: Settings,
        focus: FakeFocus,
        history: FakeHistory,
    ) -> Self {
        Self::start_parts(
            log,
            speech,
            cleanup,
            settings,
            focus,
            history,
            (FakeTiming::default(), false),
            true,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn start_parts(
        log: &Log,
        speech: FakeSpeech,
        cleanup: FakeCleanup,
        settings: Settings,
        focus: FakeFocus,
        history: FakeHistory,
        timing: (FakeTiming, bool),
        traced: bool,
    ) -> Self {
        Self::start_edits(
            log,
            speech,
            cleanup,
            settings,
            focus,
            history,
            timing,
            traced,
            None,
            Duration::ZERO,
        )
    }

    /// [`Harness::with_edits`] with its own settings.
    pub fn with_edits_settings(
        log: &Log,
        speech: FakeSpeech,
        cleanup: FakeCleanup,
        settings: Settings,
        edits: FakeEdits,
    ) -> Self {
        Self::start_edits(
            log,
            speech,
            cleanup,
            settings,
            FakeFocus::textedit(),
            FakeHistory::new(log),
            (FakeTiming::default(), false),
            true,
            Some(edits),
            Duration::ZERO,
        )
    }

    /// An engine with voice edits set up as `edits` says (spec 151).
    pub fn with_edits(
        log: &Log,
        speech: FakeSpeech,
        cleanup: FakeCleanup,
        focus: FakeFocus,
        edits: FakeEdits,
    ) -> Self {
        Self::start_edits(
            log,
            speech,
            cleanup,
            settings(),
            focus,
            FakeHistory::new(log),
            (FakeTiming::default(), false),
            true,
            Some(edits),
            Duration::ZERO,
        )
    }

    /// An engine with voice edits and the given history, such as a broken one (spec 27, R-21).
    pub fn with_edits_history(
        log: &Log,
        speech: FakeSpeech,
        cleanup: FakeCleanup,
        edits: FakeEdits,
        history: FakeHistory,
    ) -> Self {
        Self::start_edits(
            log,
            speech,
            cleanup,
            settings(),
            FakeFocus::textedit(),
            history,
            (FakeTiming::default(), false),
            true,
            Some(edits),
            Duration::ZERO,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn start_edits(
        log: &Log,
        speech: FakeSpeech,
        cleanup: FakeCleanup,
        settings: Settings,
        focus: FakeFocus,
        history: FakeHistory,
        (timing, timing_on): (FakeTiming, bool),
        traced: bool,
        edits: Option<FakeEdits>,
        start_blocks: Duration,
    ) -> Self {
        let (events, events_rx) = mpsc::channel(256);
        let (status_tx, status) = mpsc::unbounded_channel();
        let (switch, providers) = watch::channel(Arc::new(Providers { speech, cleanup }));
        let parts = Parts {
            mic: FakeMic { log: log.clone() },
            providers,
            inserter: FakeInserter {
                log: log.clone(),
                copies: edits.as_ref().and_then(|e| e.copies.clone()),
                copy_refused: edits.as_ref().is_some_and(|e| e.copy_refused),
                paste_fails: edits.as_ref().is_some_and(|e| e.paste_fails),
                only_copies: edits.as_ref().is_some_and(|e| e.only_copies),
            },
            focus,
            history,
            sounds: FakeSounds {
                log: log.clone(),
                start_blocks,
            },
        };
        let mut engine = Engine::new(parts, settings, status_tx);
        if let Some(edits) = edits {
            let config = hyperme_core::config::Config::default();
            engine.edits(Some(hyperme_core::dictation::Edits::from_config(
                &config,
                Arc::new(edits.selection),
            )));
            if let Some(commands) = edits.commands {
                engine.commands(Some(
                    hyperme_core::commands::handler::Commands::from_config(
                        &config,
                        Arc::new(MailAware {
                            inner: commands,
                            in_mail: edits.in_mail,
                            door: edits.door,
                        }),
                    ),
                ));
            }
            if let Some(questions) = edits.questions {
                engine.questions(Some(
                    hyperme_core::commands::questions::Questions::from_config(
                        &config,
                        Arc::new(questions),
                    ),
                ));
            }
        }
        let dictionary = engine.dictionary_updates();
        let (pasted_tx, pasted) = mpsc::unbounded_channel();
        engine.tell_pasted(pasted_tx);
        let (sound_tx, sound) = mpsc::channel(4);
        engine.tell_sound(sound_tx);
        // Spec 182: the engine's spans go to a timing sink and a trace collector, as in the app.
        let traces = FakeTraces::default();
        let sinks: Vec<Arc<dyn TraceSink>> = vec![
            Arc::new(TimingSink::new(
                Arc::new(AtomicBool::new(timing_on)),
                timing,
            )),
            Arc::new(traces.clone()),
        ];
        let subscriber = tracing_subscriber::registry().with(TraceLayer::new(sinks));
        // Spawned on the runtime, which proves the engine's future is Send.
        if traced {
            tokio::spawn(engine.run(events_rx).with_subscriber(subscriber));
        } else {
            tokio::spawn(
                engine
                    .run(events_rx)
                    .with_subscriber(tracing::Dispatch::none()),
            );
        }
        Harness {
            events,
            dictionary,
            pasted,
            sound,
            status,
            log: log.clone(),
            switch,
            traces,
        }
    }

    pub async fn send(&self, event: Event) {
        self.events.send(event).await.unwrap();
    }

    /// Sends 20 ms frames of 24 kHz audio (480 samples), each starting with its index.
    pub async fn frames(&self, from: i16, count: i16) {
        for i in from..from + count {
            let mut frame = vec![0i16; 480];
            frame[0] = i;
            self.send(Event::Audio(frame)).await;
        }
    }

    /// Waits for the next status equal to `want`, returning every status seen on the way.
    pub async fn until(&mut self, want: &Status) -> Vec<Status> {
        let mut seen = Vec::new();
        loop {
            let status = tokio::time::timeout(Duration::from_secs(600), self.status.recv())
                .await
                .expect("no status within 600 s")
                .expect("engine stopped");
            let done = &status == want;
            seen.push(status);
            if done {
                return seen;
            }
        }
    }

    /// Lets the engine run until it has nothing left to do.
    pub async fn settle(&self) {
        for _ in 0..50 {
            tokio::task::yield_now().await;
        }
    }
}

pub fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}
