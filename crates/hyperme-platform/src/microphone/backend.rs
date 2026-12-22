//! The seam between the capture policy (`super`) and the system's audio input (spec 671, R-11,
//! design.md 2.2). The policy decides which input, when a stream starts, what is reused and what
//! is kept; a backend finds inputs, opens and starts streams, and owns the threads, waits and
//! clock the policy uses, so a test can run all of it on a clock it moves (`super::replay`).

use std::sync::Arc;
use std::time::Duration;

/// One input the system offers, with the name Settings shows and a preference names. `device` is
/// the backend's own handle: the policy passes it back and never looks inside.
#[derive(Debug, Clone)]
pub struct Input<D> {
    pub name: String,
    pub device: D,
}

/// An input's own format, read when its stream is opened: the pipeline is built from it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Format {
    pub rate: u32,
    pub channels: u16,
}

/// Why a stream's error callback fired.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StreamError {
    /// A glitch (an overrun, a followed route change): logged, and the stream goes on.
    Passing,
    /// The stream is dead but the device is still there: open it again.
    Lost,
    /// The device went away: move to the next choice.
    Gone,
}

/// How an input is connected. Never read from a device's name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InputKind {
    BuiltIn,
    /// A display's microphone: an Apple-made USB input, as a Studio Display's (#723 AC-4).
    Display,
    Bluetooth,
    Usb,
    Virtual,
    Other,
}

impl InputKind {
    /// The word a trace keeps (spec 671 AC-18). A display's microphone is a USB input.
    pub fn trace_name(self) -> &'static str {
        match self {
            InputKind::BuiltIn => "built_in",
            InputKind::Bluetooth => "bluetooth",
            InputKind::Display | InputKind::Usb => "usb",
            InputKind::Virtual => "virtual",
            InputKind::Other => "other",
        }
    }
}

/// Gets a stream's interleaved f32 samples, on the audio thread.
pub type OnAudio = Box<dyn FnMut(&[f32]) + Send>;
/// Gets a stream's errors, sorted.
pub type OnError = Box<dyn FnMut(StreamError) + Send>;

/// The clock of the perf marks and the first-buffer times, shared with the audio callback.
pub type Clock = Arc<dyn Fn() -> u64 + Send + Sync>;

/// What the capture policy needs from the system's audio input.
pub trait InputBackend: Send + Sync + 'static {
    type Device: Clone + Send + 'static;
    /// Tells one device from another; read once when a stream is built, as before the seam.
    type Id: PartialEq + Clone + Send + 'static;
    type Stream: InputStream;

    /// Every input, with its name. Costs a device list (2 to 8 ms on a Mac).
    fn inputs(&self) -> Vec<Input<Self::Device>>;
    /// The system's default input, without its name.
    fn default_input(&self) -> Option<Self::Device>;
    /// The name of `device`, as Settings shows it.
    fn name(&self, device: &Self::Device) -> String;
    /// The id of `device`, or `None` when the system cannot give one.
    fn id(&self, device: &Self::Device) -> Option<Self::Id>;
    /// The kind of the device with `id`, from the backend's cache. Never asks the system: `None`
    /// until `learn` has run for it.
    fn kind(&self, id: &Self::Id) -> Option<InputKind>;
    /// Asks the system for the kind of `device` and keeps it. Called off key-down only, holding
    /// no lock of the policy's.
    fn learn(&self, device: &Self::Device);
    /// Opens `device` paused, in its own format. `on_audio` is made from that format, before
    /// the stream, and gets interleaved f32 samples in it on the audio thread; `on_error` gets
    /// the stream's errors, sorted.
    fn open<F>(
        &self,
        device: &Self::Device,
        on_audio: F,
        on_error: OnError,
    ) -> Result<(Self::Stream, Format), String>
    where
        F: FnOnce(Format) -> OnAudio;

    /// Whether the lid is closed (#645): a closed lid's microphone may still be listed but hears
    /// nothing. False on a Mac without a lid; true where the system cannot say (#723 AC-1).
    fn lid_closed(&self) -> bool;
    /// Calls `changed` whenever the system's inputs or its default input change, with no
    /// polling, for as long as the backend lives (#645, AC-7). It may be called on the system's
    /// own notification thread, so `changed` must return at once and leave any work to a job
    /// (#723 AC-6).
    fn watch(&self, changed: Arc<dyn Fn() + Send + Sync>);

    /// The clock of the perf marks.
    fn clock(&self) -> Clock;
    /// Runs a short job off the caller's thread. Returns whether it was started.
    fn spawn(&self, name: &'static str, job: Box<dyn FnOnce() + Send>) -> bool;
    /// Waits between rescue tries.
    fn sleep(&self, wait: Duration);
}

/// A stream the policy starts on each dictation and pauses between them.
pub trait InputStream: Send + 'static {
    fn play(&self) -> Result<(), String>;
    fn pause(&self) -> Result<(), String>;
}
