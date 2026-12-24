//! Microphone handling (#221): which microphone a dictation uses, and muting the output while
//! the user dictates. Pure code with the platform behind small traits, so the rules are tested
//! without audio hardware.
//!
//! - The user orders preferred microphones by name. Each dictation uses the first one that is
//!   connected; with none connected, or no preference, the system default (AC-1, AC-2, AC-3).
//! - When the microphone in use goes away mid-dictation, capture moves to the next choice that
//!   is not the one that failed (AC-4). A microphone that arrives mid-dictation waits for the
//!   next dictation (AC-5): switching would cut a gap into the recording.
//! - With "Mute audio while dictating" on, the output is muted while recording and given back
//!   as it was (AC-7). The mute waits for the start sound to finish, and is lifted before the
//!   stop sound, so both stay audible.
//! - Each mute and each restore is a span in the dictation's trace (#1075): whether it worked,
//!   and the output's kind and sample rate then. Never the output's name.

use std::sync::{Arc, Mutex, PoisonError, RwLock};
use std::thread;
use std::time::Duration;

use tracing::Span;

use crate::traits::{Error, Microphone};

/// The microphone to use among `available` (names of the connected inputs, in the system's
/// order): the first of `preferred` that is connected and is not `failed`. `None` means the
/// system default. Names compare exactly: they are what the system shows and what Settings saved.
pub fn pick(preferred: &[String], available: &[String], failed: Option<&str>) -> Option<usize> {
    preferred
        .iter()
        .filter(|name| Some(name.as_str()) != failed)
        .find_map(|name| available.iter().position(|a| a == name))
}

/// What the system says about its inputs, for `choose`. Each answer is asked for only when the
/// choice needs it, so a start with no preference and a default that is not Bluetooth reads no
/// device list and asks nothing more than it did before #645.
pub trait Inputs {
    /// The platform's handle to one input.
    type Device;
    /// The names of the connected inputs, in the system's order. Costs a device list.
    fn names(&mut self) -> Vec<String>;
    /// Whether the system's default input is a Bluetooth input, by its transport, never its
    /// name. False when that is not known yet: then the default is used, as before #645.
    fn default_is_bluetooth(&mut self) -> bool;
    /// Whether the lid is closed, or cannot be told (#723 AC-1). A closed lid's microphone may
    /// still be listed but hears nothing, so it is never chosen then.
    fn lid_closed(&mut self) -> bool;
    /// The Mac's own microphone, other than `except` (a microphone that just went away and may
    /// still be listed) and other than one found to hear nothing (#723 AC-2).
    fn built_in(&mut self, except: Option<&str>) -> Option<Self::Device>;
    /// A display's microphone (an Apple-made USB input, as a Studio Display's), on the same
    /// terms as `built_in` (#723 AC-4).
    fn display(&mut self, except: Option<&str>) -> Option<Self::Device>;
}

/// Which input a dictation uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice<D> {
    /// The input at this index of `Inputs::names`: a preference.
    Listed(usize),
    /// A wired microphone of the Mac or its display, in place of a Bluetooth default (#645,
    /// #723 AC-4).
    Redirect(D),
    /// The system default.
    Default,
}

/// The input a dictation uses (#221, #645, #723): the first preference that is connected
/// (`pick`); else, with `built_in_with_bluetooth` on and a Bluetooth default, the Mac's own
/// microphone when the lid is open, else a display's microphone; else the system default. A
/// Bluetooth headset starts its microphone almost a second late and moves its audio to call
/// quality while it is open. With no usable wired microphone the default is used, so a
/// dictation is never silent.
pub fn choose<I: Inputs>(
    preferred: &[String],
    failed: Option<&str>,
    built_in_with_bluetooth: bool,
    inputs: &mut I,
) -> Choice<I::Device> {
    if (!preferred.is_empty() || failed.is_some())
        && let Some(index) = pick(preferred, &inputs.names(), failed)
    {
        return Choice::Listed(index);
    }
    if !built_in_with_bluetooth || !inputs.default_is_bluetooth() {
        return Choice::Default;
    }
    let built_in = if inputs.lid_closed() {
        None
    } else {
        inputs.built_in(failed)
    };
    match built_in.or_else(|| inputs.display(failed)) {
        Some(device) => Choice::Redirect(device),
        None => Choice::Default,
    }
}

/// A switch in Settings shared with the microphone, so a change reaches the next dictation
/// without a restart. Both of the microphone's switches are on by default.
#[derive(Debug, Clone)]
pub struct Switch(Arc<std::sync::atomic::AtomicBool>);

/// "Mute audio while dictating" (#221, AC-7).
pub type MuteSettings = Switch;

/// "With Bluetooth headphones, listen with the Mac's microphone" (#645, AC-6).
pub type BuiltInWithBluetooth = Switch;

impl Default for Switch {
    fn default() -> Self {
        Switch::new(true)
    }
}

impl Switch {
    pub fn new(on: bool) -> Self {
        Switch(Arc::new(on.into()))
    }

    pub fn set(&self, on: bool) {
        self.0.store(on, std::sync::atomic::Ordering::Relaxed);
    }

    pub fn is_on(&self) -> bool {
        self.0.load(std::sync::atomic::Ordering::Relaxed)
    }
}

/// Told when the microphone a dictation records from changes.
type Notify = Arc<dyn Fn() + Send + Sync>;

/// The microphone HyperMe chose in place of a Bluetooth headset and found silent (#723).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Silent {
    /// The Mac's own microphone.
    Mac,
    /// A display's microphone.
    Display,
}

/// Why a dictation did not record from the microphone HyperMe chose, so its closing line says
/// so once (the owner's answer on #832, 10 December 2026): the chosen one gave no sound and the
/// dictation moved to `to`, or (`skipped`) an earlier dictation found it silent and this one went
/// straight to `to`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Moved {
    pub from: Silent,
    /// The microphone that recorded instead, as the system lists it.
    pub to: String,
    pub skipped: bool,
}

/// The name of the microphone the last dictation recorded from, for Settings (#645, AC-6). Kept
/// apart from the settings the microphone reads (#723 AC-6): this is what it reports. A change
/// tells `notify`, so an open Settings page shows it at once (#723 AC-5).
#[derive(Clone, Default)]
pub struct LastUsed {
    name: Arc<RwLock<Option<String>>>,
    notify: Arc<RwLock<Option<Notify>>>,
    /// This dictation's move away from a silent microphone, until its closing line takes it.
    moved: Arc<RwLock<Option<Moved>>>,
}

impl std::fmt::Debug for LastUsed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("LastUsed").field(&self.get()).finish()
    }
}

impl LastUsed {
    pub fn get(&self) -> Option<String> {
        self.name
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Records the microphone a dictation recorded from; tells `notify` only when it changed.
    pub fn set(&self, name: String) {
        {
            let mut held = self.name.write().unwrap_or_else(PoisonError::into_inner);
            if held.as_deref() == Some(name.as_str()) {
                return;
            }
            *held = Some(name);
        }
        let notify = self
            .notify
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        if let Some(notify) = notify {
            notify();
        }
    }

    /// Records that this dictation moved away from a silent microphone (the capture).
    pub fn tell_moved(&self, moved: Moved) {
        *self.moved.write().unwrap_or_else(PoisonError::into_inner) = Some(moved);
    }

    /// This dictation's move, once: the closing line takes it, and a start clears what is left.
    pub fn take_moved(&self) -> Option<Moved> {
        self.moved
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
    }

    /// Who is told of a change from now on (Settings, through the app).
    pub fn on_change(&self, notify: impl Fn() + Send + Sync + 'static) {
        *self.notify.write().unwrap_or_else(PoisonError::into_inner) = Some(Arc::new(notify));
    }
}

/// The user's order of preferred microphones, shared between Settings and the microphone, so a
/// change reaches the next dictation without a restart.
#[derive(Debug, Clone, Default)]
pub struct Preference(Arc<RwLock<Vec<String>>>);

impl Preference {
    pub fn new(names: Vec<String>) -> Self {
        Preference(Arc::new(RwLock::new(names)))
    }

    pub fn get(&self) -> Vec<String> {
        self.0
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub fn set(&self, names: Vec<String>) {
        *self.0.write().unwrap_or_else(PoisonError::into_inner) = names;
    }
}

/// What a trace keeps of the output at a mute or a restore (#1075): its kind and sample rate,
/// never its name ("Someone's AirPods" names a person).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct OutputInfo {
    /// How the output is connected: `built_in`, `bluetooth`, `usb`, `hdmi`, `virtual` and so on.
    pub kind: Option<&'static str>,
    /// Its nominal sample rate. A Bluetooth headset drops to 16 or 24 kHz while its microphone
    /// is in use.
    pub rate_hz: Option<u64>,
}

/// Mutes and unmutes the system's output (macOS: the default output device).
pub trait OutputMute: Send + 'static {
    /// Mutes the output. True when this call muted it; false when it was already muted or
    /// cannot be muted, and then `unmute` must not be called for it.
    fn mute(&mut self) -> bool;
    /// Gives back what the last successful `mute` took. False when a switch could not be set
    /// back.
    fn unmute(&mut self) -> bool;
    /// Whether anything plays on the output the last `mute` took.
    fn playing(&self) -> bool;
    /// The output the last `mute` looked at as it is now, or the default output before any.
    fn info(&self) -> OutputInfo {
        OutputInfo::default()
    }
}

struct MuteState<O> {
    output: O,
    /// Bumped on every start and stop, so a delayed mute from an earlier dictation does nothing.
    generation: u64,
    muted: bool,
    /// The span current at the start (the dictation's), which the mute and restore spans join.
    /// Dropped at the stop, so the dictation's trace never waits for it.
    parent: Option<Span>,
}

/// The mute's span in the dictation's trace (#1075).
fn mute_span(parent: Option<&Span>, applied: bool, info: OutputInfo) {
    let Some(parent) = parent else { return };
    let span = tracing::info_span!(
        parent: parent,
        "output_mute",
        applied,
        output = tracing::field::Empty,
        rate_hz = tracing::field::Empty
    );
    record_info(&span, info);
}

/// The restore's span in the dictation's trace (#1075).
fn restore_span(parent: Option<&Span>, restored: bool, info: OutputInfo) {
    let Some(parent) = parent else { return };
    let span = tracing::info_span!(
        parent: parent,
        "output_restore",
        restored,
        output = tracing::field::Empty,
        rate_hz = tracing::field::Empty
    );
    record_info(&span, info);
}

fn record_info(span: &Span, info: OutputInfo) {
    if let Some(kind) = info.kind {
        span.record("output", kind);
    }
    if let Some(rate) = info.rate_hz {
        span.record("rate_hz", rate);
    }
}

/// Runs a job after a delay. The app uses a short-lived thread; tests run the job by hand, so no
/// test depends on how fast a machine is.
type Timer = Arc<dyn Fn(Duration, Box<dyn FnOnce() + Send>) + Send + Sync>;

fn thread_timer() -> Timer {
    Arc::new(|delay, job| {
        thread::spawn(move || {
            thread::sleep(delay);
            job();
        });
    })
}

/// A microphone that mutes the output while it records (AC-7). The engine sees a plain
/// `Microphone`, so the dictation state machine does not change.
pub struct Muting<M, O: OutputMute> {
    mic: M,
    settings: MuteSettings,
    /// How long the start sound plays; the mute waits for it. Zero mutes at once.
    delay: Duration,
    timer: Timer,
    state: Arc<Mutex<MuteState<O>>>,
}

impl<M, O: OutputMute> std::fmt::Debug for Muting<M, O> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Muting")
            .field("on", &self.settings.is_on())
            .field("delay", &self.delay)
            .finish()
    }
}

impl<M, O: OutputMute> Muting<M, O> {
    pub fn new(mic: M, output: O, settings: MuteSettings, delay: Duration) -> Self {
        Muting {
            mic,
            settings,
            delay,
            timer: thread_timer(),
            state: Arc::new(Mutex::new(MuteState {
                output,
                generation: 0,
                muted: false,
                parent: None,
            })),
        }
    }

    #[cfg(test)]
    fn with_timer(mut self, timer: Timer) -> Self {
        self.timer = timer;
        self
    }

    fn lock(state: &Mutex<MuteState<O>>) -> std::sync::MutexGuard<'_, MuteState<O>> {
        state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn release(&self) {
        let mut state = Self::lock(&self.state);
        state.generation += 1;
        let parent = state.parent.take();
        if state.muted {
            state.muted = false;
            let restored = state.output.unmute();
            restore_span(parent.as_ref(), restored, state.output.info());
        }
    }
}

impl<M: Microphone, O: OutputMute> Microphone for Muting<M, O> {
    fn first_sample_ago(&self) -> Option<Duration> {
        self.mic.first_sample_ago()
    }

    fn input_kind(&self) -> Option<&'static str> {
        self.mic.input_kind()
    }

    fn start(&mut self) -> Result<(), Error> {
        self.mic.start()?;
        let generation = {
            let mut state = Self::lock(&self.state);
            state.generation += 1;
            state.generation
        };
        if !self.settings.is_on() {
            return Ok(());
        }
        // The caller starts the microphone inside the dictation's root (`DictationTrace::in_scope`),
        // so the mute and the restore join that trace; the handle goes at the stop.
        Self::lock(&self.state).parent = Some(Span::current());
        let mute = move |state: &Mutex<MuteState<O>>| {
            let mut state = Self::lock(state);
            if state.generation == generation && !state.muted {
                state.muted = state.output.mute();
                mute_span(state.parent.as_ref(), state.muted, state.output.info());
            }
        };
        if self.delay.is_zero() {
            mute(&self.state);
        } else {
            // Key-down never waits for the start sound.
            let state = Arc::clone(&self.state);
            (self.timer)(self.delay, Box::new(move || mute(&state)));
        }
        Ok(())
    }

    fn stop(&mut self) {
        self.mic.stop();
        self.release();
    }

    /// #1233 AC-6: gives the output back for the sound's length and mutes it again, unless
    /// something is playing on it: that would be heard, and recorded.
    fn hear_sound(&mut self, length: Duration) -> bool {
        let generation = {
            let mut state = Self::lock(&self.state);
            if !state.muted {
                return true;
            }
            if state.output.playing() {
                return false;
            }
            state.muted = false;
            state.output.unmute();
            state.generation
        };
        let state = Arc::clone(&self.state);
        (self.timer)(
            length,
            Box::new(move || {
                let mut state = Self::lock(&state);
                // Not once the dictation has ended.
                if state.generation == generation && !state.muted {
                    state.muted = state.output.mute();
                }
            }),
        );
        true
    }
}

impl<M, O: OutputMute> Drop for Muting<M, O> {
    /// Quitting mid-dictation must not leave the Mac muted.
    fn drop(&mut self) {
        self.release();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::traits::ErrorKind;
    use std::sync::atomic::{AtomicBool, Ordering};

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    /// AC-1: no preference is the system default.
    #[test]
    fn no_preference_uses_the_system_default() {
        assert_eq!(pick(&[], &names(&["MacBook Pro Microphone"]), None), None);
    }

    /// AC-2, AC-3: the first preferred microphone that is connected wins; one that is not
    /// connected is skipped, and with none connected it is the system default.
    #[test]
    fn the_first_connected_preference_wins() {
        let preferred = names(&["Shure MV7", "AirPods Pro", "MacBook Pro Microphone"]);
        let available = names(&["MacBook Pro Microphone", "AirPods Pro"]);
        assert_eq!(pick(&preferred, &available, None), Some(1));
        assert_eq!(pick(&preferred, &names(&["Zoom H1"]), None), None);
    }

    /// AC-4: after the microphone in use fails, the next choice is another one, even while the
    /// failed one is still listed.
    #[test]
    fn a_failed_microphone_is_skipped() {
        let preferred = names(&["Shure MV7", "MacBook Pro Microphone"]);
        let available = names(&["Shure MV7", "MacBook Pro Microphone"]);
        assert_eq!(pick(&preferred, &available, Some("Shure MV7")), Some(1));
    }

    /// A made-up system for `choose`, counting what it was asked.
    #[derive(Default)]
    struct System {
        names: Vec<String>,
        bluetooth_default: bool,
        lid_closed: bool,
        /// The name of the Mac's own microphone, when one is listed.
        built_in: Option<String>,
        /// The name of a display's microphone, when one is listed.
        display: Option<String>,
        lists: u32,
        lid_reads: u32,
    }

    impl System {
        fn listed(&self, name: &Option<String>, except: Option<&str>) -> Option<String> {
            name.clone()
                .filter(|n| Some(n.as_str()) != except && self.names.contains(n))
        }
    }

    impl Inputs for System {
        type Device = String;
        fn names(&mut self) -> Vec<String> {
            self.lists += 1;
            self.names.clone()
        }
        fn default_is_bluetooth(&mut self) -> bool {
            self.bluetooth_default
        }
        fn lid_closed(&mut self) -> bool {
            self.lid_reads += 1;
            self.lid_closed
        }
        fn built_in(&mut self, except: Option<&str>) -> Option<String> {
            self.listed(&self.built_in, except)
        }
        fn display(&mut self, except: Option<&str>) -> Option<String> {
            self.listed(&self.display, except)
        }
    }

    fn redirect(name: &str) -> Choice<String> {
        Choice::Redirect(name.to_string())
    }

    /// A MacBook with AirPods as the system's default input.
    fn macbook_with_airpods() -> System {
        System {
            names: names(&["MacBook Pro Microphone", "AirPods Pro"]),
            bluetooth_default: true,
            built_in: Some("MacBook Pro Microphone".into()),
            ..System::default()
        }
    }

    /// #645 AC-1: with the switch on and no preference, a Bluetooth default gives the Mac's own
    /// microphone. With the switch off it is the default, as before.
    #[test]
    fn a_bluetooth_default_gives_the_built_in_microphone() {
        let mut system = macbook_with_airpods();
        assert_eq!(
            choose(&[], None, true, &mut system),
            redirect("MacBook Pro Microphone")
        );
        assert_eq!(choose(&[], None, false, &mut system), Choice::Default);
    }

    /// #645 AC-3: no usable built-in microphone means the headset, never silence: none listed
    /// (a Mac mini, an iMac or a desktop with only the headset), or the lid closed (clamshell on
    /// an external display), or the built-in one is the microphone that just went away.
    #[test]
    fn without_a_usable_built_in_microphone_the_headset_is_used() {
        let mut desktop = System {
            names: names(&["AirPods Pro"]),
            bluetooth_default: true,
            ..System::default()
        };
        assert_eq!(choose(&[], None, true, &mut desktop), Choice::Default);

        let mut clamshell = System {
            lid_closed: true,
            ..macbook_with_airpods()
        };
        assert_eq!(choose(&[], None, true, &mut clamshell), Choice::Default);

        let mut system = macbook_with_airpods();
        assert_eq!(
            choose(&[], Some("MacBook Pro Microphone"), true, &mut system),
            Choice::Default
        );
    }

    /// #645 AC-4: only a Bluetooth default is redirected. A wired, USB or other default is used
    /// as today, and the choice reads no device list and no lid state for it.
    #[test]
    fn a_default_that_is_not_bluetooth_is_used_as_today() {
        let mut system = System {
            bluetooth_default: false,
            ..macbook_with_airpods()
        };
        assert_eq!(choose(&[], None, true, &mut system), Choice::Default);
        assert_eq!((system.lists, system.lid_reads), (0, 0));
    }

    /// #645 AC-5: the user's own pick wins, Bluetooth or not; the redirect applies only when the
    /// system default would be used, including a preference that is not connected.
    #[test]
    fn the_users_pick_wins_over_the_redirect() {
        let mut system = macbook_with_airpods();
        let preferred = names(&["AirPods Pro"]);
        assert_eq!(
            choose(&preferred, None, true, &mut system),
            Choice::Listed(1)
        );
        let preferred = names(&["Shure MV7"]);
        assert_eq!(
            choose(&preferred, None, true, &mut system),
            redirect("MacBook Pro Microphone")
        );
    }

    /// #645 AC-7: each start asks again, so a headset that connects or drops between dictations
    /// is followed at the next one.
    #[test]
    fn the_choice_follows_a_headset_between_dictations() {
        let mut system = System {
            names: names(&["MacBook Pro Microphone"]),
            built_in: Some("MacBook Pro Microphone".into()),
            ..System::default()
        };
        assert_eq!(choose(&[], None, true, &mut system), Choice::Default);
        system = macbook_with_airpods();
        assert_eq!(
            choose(&[], None, true, &mut system),
            redirect("MacBook Pro Microphone")
        );
        system.names.pop();
        system.bluetooth_default = false;
        assert_eq!(choose(&[], None, true, &mut system), Choice::Default);
    }

    /// #723 AC-4: a display's microphone is a redirect target when the Mac's own one is not
    /// usable (the lid closed, none listed, or the one that just went away), and the Mac's own
    /// one comes first when both are there. With neither, the headset.
    #[test]
    fn a_display_microphone_is_a_redirect_target() {
        let studio = "Studio Display Microphone";
        let with_display = |system: System| System {
            names: [system.names.clone(), names(&[studio])].concat(),
            display: Some(studio.into()),
            ..system
        };
        let mut both = with_display(macbook_with_airpods());
        assert_eq!(
            choose(&[], None, true, &mut both),
            redirect("MacBook Pro Microphone")
        );

        let mut clamshell = with_display(System {
            lid_closed: true,
            ..macbook_with_airpods()
        });
        assert_eq!(choose(&[], None, true, &mut clamshell), redirect(studio));

        let mut desktop = with_display(System {
            names: names(&["AirPods Pro"]),
            bluetooth_default: true,
            ..System::default()
        });
        assert_eq!(choose(&[], None, true, &mut desktop), redirect(studio));
        assert_eq!(
            choose(&[], Some(studio), true, &mut desktop),
            Choice::Default,
            "the display's microphone just went away"
        );

        let mut both = with_display(macbook_with_airpods());
        assert_eq!(
            choose(&[], Some("MacBook Pro Microphone"), true, &mut both),
            redirect(studio)
        );
        assert_eq!(choose(&[], None, false, &mut both), Choice::Default);
    }

    /// #723 AC-5: the report of the microphone last used tells Settings when it changes, and
    /// only then, so an open page follows each dictation without a reload storm.
    #[test]
    fn the_last_used_report_tells_of_a_change_only() {
        let told = Arc::new(std::sync::atomic::AtomicU32::new(0));
        let last = LastUsed::default();
        last.set("built-in".into());
        let counter = told.clone();
        last.on_change(move || {
            counter.fetch_add(1, Ordering::SeqCst);
        });
        last.set("built-in".into());
        assert_eq!(told.load(Ordering::SeqCst), 0, "told without a change");
        last.set("headset".into());
        assert_eq!(told.load(Ordering::SeqCst), 1);
        assert_eq!(last.get().as_deref(), Some("headset"));
        last.set("headset".into());
        assert_eq!(told.load(Ordering::SeqCst), 1);
    }

    #[derive(Default)]
    struct FakeMic {
        fail: bool,
    }

    /// #1224 review 1 and AC-7: the app wraps its microphone in `Muting`, so the first sample's
    /// age and the input's kind must pass through, or every dictation would log none.
    #[test]
    fn muting_passes_the_first_sample_and_the_kind_on() {
        struct Aged;
        impl Microphone for Aged {
            fn start(&mut self) -> Result<(), Error> {
                Ok(())
            }
            fn stop(&mut self) {}
            fn first_sample_ago(&self) -> Option<Duration> {
                Some(Duration::from_millis(21))
            }
            fn input_kind(&self) -> Option<&'static str> {
                Some("usb")
            }
        }
        let mic = Muting::new(
            Aged,
            FakeOutput::default(),
            MuteSettings::new(false),
            Duration::ZERO,
        );
        assert_eq!(mic.first_sample_ago(), Some(Duration::from_millis(21)));
        assert_eq!(mic.input_kind(), Some("usb"));
        // A microphone with no clock of its own (the trait's default) tells no first sample and
        // no kind, never a made-up one (#1230 mutants).
        let plain = Muting::new(
            FakeMic::default(),
            FakeOutput::default(),
            MuteSettings::new(false),
            Duration::ZERO,
        );
        assert_eq!(plain.first_sample_ago(), None);
        assert_eq!(plain.input_kind(), None);
    }

    impl Microphone for FakeMic {
        fn start(&mut self) -> Result<(), Error> {
            if self.fail {
                return Err(Error {
                    kind: ErrorKind::Device,
                    message: "no microphone found".into(),
                });
            }
            Ok(())
        }
        fn stop(&mut self) {}
    }

    /// The output's mute state, shared with the test.
    #[derive(Clone, Default)]
    struct FakeOutput {
        muted: Arc<AtomicBool>,
        /// The unmute cannot set the switch back, as with an output unplugged meanwhile.
        stuck: bool,
        playing: bool,
    }

    impl OutputMute for FakeOutput {
        fn mute(&mut self) -> bool {
            !self.muted.swap(true, Ordering::SeqCst)
        }
        fn unmute(&mut self) -> bool {
            if self.stuck {
                return false;
            }
            self.muted.store(false, Ordering::SeqCst);
            true
        }
        fn playing(&self) -> bool {
            self.playing
        }
        /// A Bluetooth headset at 48 kHz while muted and at 24 kHz after: what the call mode
        /// would look like (#1075).
        fn info(&self) -> OutputInfo {
            let rate = if self.muted.load(Ordering::SeqCst) {
                48_000
            } else {
                24_000
            };
            OutputInfo {
                kind: Some("bluetooth"),
                rate_hz: Some(rate),
            }
        }
    }

    /// The finished traces, as the trace store would get them.
    #[derive(Default)]
    struct Sink(Mutex<Vec<crate::trace::FinishedTrace>>);

    impl crate::trace::TraceSink for Sink {
        fn finished(&self, trace: &crate::trace::FinishedTrace) {
            self.0.lock().unwrap().push(trace.clone());
        }
    }

    /// Runs `dictate` with a dictation trace, as the engine does, and returns that trace.
    fn traced(dictate: impl FnOnce(&crate::trace::DictationTrace)) -> crate::trace::FinishedTrace {
        register_spans();
        let sink = Arc::new(Sink::default());
        let sinks: Vec<Arc<dyn crate::trace::TraceSink>> = vec![sink.clone()];
        tracing::dispatcher::with_default(&crate::trace::subscriber(sinks), || {
            let trace = crate::trace::DictationTrace::dictation();
            dictate(&trace);
        });
        let mut traces = sink.0.lock().unwrap();
        assert_eq!(traces.len(), 1, "one trace for the dictation");
        traces.remove(0)
    }

    /// Registers the mute's two spans with `tracing` before a test reads them (#1241). The
    /// thread that registers a span decides, for the whole process, whether it is recorded. When
    /// that was a test with no subscriber, while another test's trace was open, the answer was
    /// "never" and that trace had no mute. Registered here under a subscriber that wants them,
    /// since without one the level is off and a span is not registered at all.
    fn register_spans() {
        static ONCE: std::sync::Once = std::sync::Once::new();
        ONCE.call_once(|| {
            tracing::dispatcher::with_default(&crate::trace::subscriber(Vec::new()), || {
                mute_span(Some(&Span::none()), false, OutputInfo::default());
                restore_span(Some(&Span::none()), false, OutputInfo::default());
            });
        });
    }

    fn muting(on: bool, delay: Duration) -> (Muting<FakeMic, FakeOutput>, Arc<AtomicBool>) {
        register_spans();
        let output = FakeOutput::default();
        let muted = output.muted.clone();
        let mic = Muting::new(FakeMic::default(), output, MuteSettings::new(on), delay);
        (mic, muted)
    }

    /// AC-7: muted while recording, given back at the stop.
    #[test]
    fn the_output_is_muted_while_recording() {
        let (mut mic, muted) = muting(true, Duration::ZERO);
        mic.start().unwrap();
        assert!(muted.load(Ordering::SeqCst));
        mic.stop();
        assert!(!muted.load(Ordering::SeqCst));
    }

    /// AC-7: an output the user had muted stays muted after the dictation.
    #[test]
    fn an_output_already_muted_stays_muted() {
        let (mut mic, muted) = muting(true, Duration::ZERO);
        muted.store(true, Ordering::SeqCst);
        mic.start().unwrap();
        mic.stop();
        assert!(muted.load(Ordering::SeqCst));
    }

    /// AC-7: off leaves the output alone; a failed start mutes nothing.
    #[test]
    fn off_or_a_failed_start_leaves_the_output_alone() {
        let (mut mic, muted) = muting(false, Duration::ZERO);
        mic.start().unwrap();
        assert!(!muted.load(Ordering::SeqCst));
        let (mut mic, muted) = muting(true, Duration::ZERO);
        mic.mic.fail = true;
        assert!(mic.start().is_err());
        assert!(!muted.load(Ordering::SeqCst));
    }

    /// AC-7: the mute waits for the start sound, and a dictation that ends first (a tap) never
    /// mutes, so a late mute cannot leave the Mac silent.
    #[test]
    fn a_tap_shorter_than_the_delay_never_mutes() {
        // The delayed jobs wait here until the test runs them: no real sleeps (regression: the
        // sleeping version failed on a slow CI runner, PR 254).
        type Jobs = Arc<Mutex<Vec<(Duration, Box<dyn FnOnce() + Send>)>>>;
        let jobs: Jobs = Arc::default();
        let queue = jobs.clone();
        let (mic, muted) = muting(true, Duration::from_millis(250));
        let mut mic = mic.with_timer(Arc::new(move |delay, job| {
            queue.lock().unwrap().push((delay, job));
        }));
        let run_due = || {
            let due: Vec<_> = jobs.lock().unwrap().drain(..).collect();
            for (delay, job) in due {
                assert_eq!(delay, Duration::from_millis(250));
                job();
            }
        };

        mic.start().unwrap();
        assert!(
            !muted.load(Ordering::SeqCst),
            "muted before the start sound ended"
        );
        mic.stop();
        run_due();
        assert!(!muted.load(Ordering::SeqCst), "a late mute after a tap");

        mic.start().unwrap();
        run_due();
        assert!(muted.load(Ordering::SeqCst));
        mic.stop();
        assert!(!muted.load(Ordering::SeqCst));
    }

    /// #1075: the mute and the restore are spans in the dictation's trace, with whether each
    /// worked and the output's kind and rate then; never a name.
    #[test]
    fn the_mute_and_the_restore_are_in_the_trace() {
        let (mut mic, _) = muting(true, Duration::ZERO);
        let trace = traced(|trace| {
            trace.in_scope(|| mic.start()).unwrap();
            mic.stop();
        });
        let mute = trace.span("output_mute").expect("a mute span");
        assert_eq!(mute.bool("applied"), Some(true));
        assert_eq!(mute.name("output"), Some("bluetooth"));
        assert_eq!(mute.u64("rate_hz"), Some(48_000));
        let restore = trace.span("output_restore").expect("a restore span");
        assert_eq!(restore.bool("restored"), Some(true));
        assert_eq!(restore.name("output"), Some("bluetooth"));
        assert_eq!(restore.u64("rate_hz"), Some(24_000));
        assert!(restore.start_us >= mute.start_us);
    }

    /// #1075: a restore that could not set the switch back says so in the trace.
    #[test]
    fn a_failed_restore_says_so() {
        let output = FakeOutput {
            stuck: true,
            ..FakeOutput::default()
        };
        let mut mic = Muting::new(
            FakeMic::default(),
            output,
            MuteSettings::new(true),
            Duration::ZERO,
        );
        let trace = traced(|trace| {
            trace.in_scope(|| mic.start()).unwrap();
            mic.stop();
        });
        assert_eq!(
            trace
                .span("output_restore")
                .and_then(|s| s.bool("restored")),
            Some(false)
        );
    }

    /// #1075: the mute that waits for the start sound still joins the dictation's trace when it
    /// runs while recording, after `start` has returned.
    #[test]
    fn a_delayed_mute_joins_the_trace() {
        type Jobs = Arc<Mutex<Vec<Box<dyn FnOnce() + Send>>>>;
        let jobs: Jobs = Arc::default();
        let queue = jobs.clone();
        let (mic, _) = muting(true, Duration::from_millis(250));
        let mut mic = mic.with_timer(Arc::new(move |_, job| queue.lock().unwrap().push(job)));
        let trace = traced(|trace| {
            trace.in_scope(|| mic.start()).unwrap();
            let due: Vec<_> = jobs.lock().unwrap().drain(..).collect();
            // Run here: the test's subscriber is this thread's; the app's is global (trace.rs).
            for job in due {
                job();
            }
            mic.stop();
        });
        assert_eq!(
            trace.span("output_mute").and_then(|s| s.bool("applied")),
            Some(true)
        );
        assert!(trace.span("output_restore").is_some());
    }

    /// #1075: an output already muted is a mute span that says it did nothing, and no restore.
    #[test]
    fn a_mute_that_did_nothing_says_so_and_restores_nothing() {
        let (mut mic, muted) = muting(true, Duration::ZERO);
        muted.store(true, Ordering::SeqCst);
        let trace = traced(|trace| {
            trace.in_scope(|| mic.start()).unwrap();
            mic.stop();
        });
        assert_eq!(
            trace.span("output_mute").and_then(|s| s.bool("applied")),
            Some(false)
        );
        assert!(trace.span("output_restore").is_none());
    }

    /// #1075: with the setting off, or a tap that ends before the delayed mute, the trace has
    /// neither span, and the delayed job no longer holds the dictation's trace open.
    #[test]
    fn no_mute_no_spans() {
        let (mut mic, _) = muting(false, Duration::ZERO);
        let trace = traced(|trace| {
            trace.in_scope(|| mic.start()).unwrap();
            mic.stop();
        });
        assert!(trace.span("output_mute").is_none());
        assert!(trace.span("output_restore").is_none());

        type Jobs = Arc<Mutex<Vec<Box<dyn FnOnce() + Send>>>>;
        let jobs: Jobs = Arc::default();
        let queue = jobs.clone();
        let (mic, _) = muting(true, Duration::from_millis(250));
        let mut mic = mic.with_timer(Arc::new(move |_, job| queue.lock().unwrap().push(job)));
        let trace = traced(|trace| {
            trace.in_scope(|| mic.start()).unwrap();
            mic.stop();
        });
        assert!(trace.span("output_mute").is_none());
        for job in jobs.lock().unwrap().drain(..) {
            job();
        }
    }

    /// #1233 AC-6: the output is given back for a sound and muted again after it; not when
    /// something is playing on it, and never once the dictation has ended.
    #[test]
    fn a_sound_is_heard_only_when_nothing_else_plays() {
        type Job = Box<dyn FnOnce() + Send>;
        // (something plays, the dictation ends before the sound does)
        for (playing, ends) in [(false, false), (false, true), (true, false)] {
            let output = FakeOutput {
                playing,
                ..FakeOutput::default()
            };
            let muted = output.muted.clone();
            let jobs: Arc<Mutex<Vec<Job>>> = Arc::default();
            let queue = Arc::clone(&jobs);
            let mut mic = Muting::new(
                FakeMic::default(),
                output,
                MuteSettings::new(true),
                Duration::ZERO,
            )
            .with_timer(Arc::new(move |_, job| queue.lock().unwrap().push(job)));
            mic.start().unwrap();
            assert_eq!(mic.hear_sound(Duration::from_millis(1500)), !playing);
            assert_eq!(muted.load(Ordering::SeqCst), playing);
            if ends {
                mic.stop();
            }
            for job in jobs.lock().unwrap().drain(..) {
                job();
            }
            assert_eq!(muted.load(Ordering::SeqCst), !ends);
            mic.stop();
            assert!(!muted.load(Ordering::SeqCst));
        }
        // A microphone that mutes nothing lets every sound be heard.
        assert!(FakeMic::default().hear_sound(Duration::from_millis(1500)));
    }

    /// Quitting mid-dictation gives the sound back.
    #[test]
    fn dropping_mid_dictation_unmutes() {
        let (mut mic, muted) = muting(true, Duration::ZERO);
        mic.start().unwrap();
        drop(mic);
        assert!(!muted.load(Ordering::SeqCst));
    }
}
