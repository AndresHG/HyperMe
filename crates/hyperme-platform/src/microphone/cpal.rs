//! The `cpal` backend: the system's real inputs, streams and threads below the seam
//! (`super::backend`). `cpal` covers macOS (Core Audio), Linux and Windows. What used to be
//! inline in the capture code (finding devices, building a stream per sample format, sorting
//! stream errors) lives here unchanged.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, Sample, SampleFormat, SizedSample};

use super::backend::{
    Clock, Format, Input, InputBackend, InputKind, InputStream, OnAudio, OnError, StreamError,
};

/// A watcher of the inputs (#645), as `watch` was given it.
type Watcher = Arc<dyn Fn() + Send + Sync>;

/// The system's audio input through `cpal`'s default host.
#[derive(Default)]
pub struct CpalBackend {
    /// The kind of each input learnt so far, by its id. Never held across a system call.
    kinds: Mutex<HashMap<cpal::DeviceId, InputKind>>,
    /// What `watch` was given. The system's listener holds only weak references, so dropping
    /// the backend stops its watch.
    watchers: Mutex<Vec<Watcher>>,
}

impl std::fmt::Debug for CpalBackend {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CpalBackend")
            .field("kinds", &self.kinds)
            .finish_non_exhaustive()
    }
}

impl CpalBackend {
    /// Keeps a kind the system gave. A failed lookup keeps nothing, so the next stop asks again
    /// rather than leaving a headset "other" for the rest of the session (reviews of PR 700).
    fn keep(&self, id: cpal::DeviceId, kind: Option<InputKind>) {
        if let Some(kind) = kind {
            self.kinds
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .insert(id, kind);
        }
    }
}

/// A built `cpal` input stream.
pub struct CpalStream(cpal::Stream);

impl std::fmt::Debug for CpalStream {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("CpalStream")
    }
}

impl InputStream for CpalStream {
    fn play(&self) -> Result<(), String> {
        self.0.play().map_err(|e| e.to_string())
    }

    fn pause(&self) -> Result<(), String> {
        self.0.pause().map_err(|e| e.to_string())
    }
}

/// A device's name as the system shows it, which Settings lists and saves.
fn device_name(device: &cpal::Device) -> String {
    device
        .description()
        .map(|d| d.name().to_string())
        .unwrap_or_default()
}

impl InputBackend for CpalBackend {
    type Device = cpal::Device;
    type Id = cpal::DeviceId;
    type Stream = CpalStream;

    fn inputs(&self) -> Vec<Input<cpal::Device>> {
        cpal::default_host()
            .input_devices()
            .map(|devices| {
                devices
                    .map(|device| Input {
                        name: device_name(&device),
                        device,
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    fn default_input(&self) -> Option<cpal::Device> {
        cpal::default_host().default_input_device()
    }

    fn name(&self, device: &cpal::Device) -> String {
        device_name(device)
    }

    fn id(&self, device: &cpal::Device) -> Option<cpal::DeviceId> {
        device.id().ok()
    }

    fn kind(&self, id: &cpal::DeviceId) -> Option<InputKind> {
        self.kinds
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(id)
            .copied()
    }

    fn learn(&self, device: &cpal::Device) {
        let Ok(id) = device.id() else { return };
        // Asked with no lock held; the cache is locked only to store the answer.
        let kind = transport::kind(device, &id);
        self.keep(id, kind);
    }

    fn open<F>(
        &self,
        device: &cpal::Device,
        on_audio: F,
        on_error: OnError,
    ) -> Result<(CpalStream, Format), String>
    where
        F: FnOnce(Format) -> OnAudio,
    {
        let supported = device
            .default_input_config()
            .map_err(|e| format!("could not read the microphone format: {e}"))?;
        let config = supported.config();
        let format = Format {
            rate: supported.sample_rate(),
            channels: config.channels,
        };
        let on_audio = on_audio(format);
        let stream = match supported.sample_format() {
            SampleFormat::F32 => input_stream::<f32>(device, &config, on_audio, on_error),
            SampleFormat::I16 => input_stream::<i16>(device, &config, on_audio, on_error),
            SampleFormat::I32 => input_stream::<i32>(device, &config, on_audio, on_error),
            other => return Err(format!("unsupported microphone sample format: {other}")),
        }
        .map_err(|e| format!("could not open the microphone: {e}"))?;
        Ok((CpalStream(stream), format))
    }

    fn lid_closed(&self) -> bool {
        transport::lid_closed()
    }

    fn watch(&self, changed: Watcher) {
        transport::watch(&changed);
        self.watchers
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(changed);
    }

    fn clock(&self) -> Clock {
        std::sync::Arc::new(now)
    }

    fn spawn(&self, name: &'static str, job: Box<dyn FnOnce() + Send>) -> bool {
        std::thread::Builder::new()
            .name(name.into())
            .spawn(job)
            .is_ok()
    }

    fn sleep(&self, wait: Duration) {
        std::thread::sleep(wait);
    }
}

/// The perf marks' clock (#441): `CLOCK_UPTIME_RAW` on macOS, where the marks are written; 0
/// elsewhere.
fn now() -> u64 {
    #[cfg(target_os = "macos")]
    {
        crate::perf_marks::uptime_ns()
    }
    #[cfg(not(target_os = "macos"))]
    {
        0
    }
}

fn input_stream<T>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    mut on_audio: OnAudio,
    mut on_error: OnError,
) -> Result<cpal::Stream, cpal::Error>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let mut block = Vec::new();
    device.build_input_stream(
        *config,
        move |data: &[T], _: &cpal::InputCallbackInfo| {
            block.clear();
            block.extend(data.iter().map(|&s| f32::from_sample(s)));
            on_audio(&block);
        },
        // The error never carries audio, so it is safe to log.
        move |err| {
            tracing::warn!("microphone: {err}");
            on_error(sort(err.kind()));
        },
        None,
    )
}

/// Whether a stream error means the stream must be rebuilt, and whether its device went away. A
/// glitch (an overrun, which macOS reports when a stream starts) or a followed route change does
/// not need a rebuild.
fn sort(kind: cpal::ErrorKind) -> StreamError {
    match kind {
        cpal::ErrorKind::Xrun
        | cpal::ErrorKind::DeviceChanged
        | cpal::ErrorKind::RealtimeDenied => StreamError::Passing,
        cpal::ErrorKind::DeviceNotAvailable => StreamError::Gone,
        _ => StreamError::Lost,
    }
}

/// Starts Core Audio in this process on a short-lived thread, so the first dictation after
/// launch does not pay for it on key-down: the first default-device query costs about 89 ms
/// cold and 18 µs warm (docs/results/2026-11-27-mic-choice-cost.md, #250). It reads device
/// properties only: no device is opened, so the microphone indicator stays off and macOS asks
/// for no permission.
pub fn warm_up() {
    let _ = std::thread::Builder::new()
        .name("hyperme-audio-warm-up".into())
        .spawn(|| {
            let _ = cpal::default_host()
                .default_input_device()
                .map(|device| device.id());
        });
}

/// The names of the connected microphones, for Settings, and the system default's name.
pub fn microphones() -> (Vec<String>, Option<String>) {
    let host = cpal::default_host();
    let names = host
        .input_devices()
        .map(|devices| devices.map(|d| device_name(&d)).collect())
        .unwrap_or_default();
    (names, host.default_input_device().map(|d| device_name(&d)))
}

/// The kind of an input as the system reports it.
#[cfg(target_os = "macos")]
mod transport {
    use std::ffi::c_void;
    use std::ptr::NonNull;
    use std::sync::{Arc, Mutex, Once, PoisonError, Weak};

    use objc2_core_audio::{
        AudioObjectAddPropertyListener, AudioObjectGetPropertyData, AudioObjectID,
        AudioObjectPropertyAddress, kAudioDevicePropertyTransportType,
        kAudioDeviceTransportTypeBluetooth, kAudioDeviceTransportTypeBluetoothLE,
        kAudioDeviceTransportTypeBuiltIn, kAudioDeviceTransportTypeUSB,
        kAudioDeviceTransportTypeVirtual, kAudioHardwarePropertyDefaultInputDevice,
        kAudioHardwarePropertyDevices, kAudioHardwarePropertyTranslateUIDToDevice,
        kAudioObjectPropertyElementMain, kAudioObjectPropertyScopeGlobal, kAudioObjectSystemObject,
        kAudioObjectUnknown,
    };
    use objc2_core_foundation::CFString;

    use super::InputKind;

    /// On macOS `cpal`'s device id is the device's UID (cpal 0.18,
    /// `host/coreaudio/macos/device.rs`); Core Audio turns it back into a device and gives its
    /// transport type.
    pub fn kind(_: &cpal::Device, id: &cpal::DeviceId) -> Option<InputKind> {
        device(id.id()).and_then(transport_type).map(from_transport)
    }

    pub(super) fn from_transport(transport: u32) -> InputKind {
        #[allow(non_upper_case_globals)]
        match transport {
            kAudioDeviceTransportTypeBuiltIn => InputKind::BuiltIn,
            kAudioDeviceTransportTypeBluetooth | kAudioDeviceTransportTypeBluetoothLE => {
                InputKind::Bluetooth
            }
            kAudioDeviceTransportTypeUSB => InputKind::Usb,
            kAudioDeviceTransportTypeVirtual => InputKind::Virtual,
            _ => InputKind::Other,
        }
    }

    fn address(selector: u32) -> AudioObjectPropertyAddress {
        AudioObjectPropertyAddress {
            mSelector: selector,
            mScope: kAudioObjectPropertyScopeGlobal,
            mElement: kAudioObjectPropertyElementMain,
        }
    }

    /// `kAudioHardwarePropertyTranslateUIDToDevice`: the UID goes in as the qualifier, a
    /// CFString; an unknown UID gives `kAudioObjectUnknown`, not an error (Apple's
    /// AudioHardware.h).
    fn device(uid: &str) -> Option<AudioObjectID> {
        let (status, found) = translate(uid);
        (status == 0 && found != kAudioObjectUnknown).then_some(found)
    }

    /// The lookup's status and answer.
    #[allow(unsafe_code)]
    pub(super) fn translate(uid: &str) -> (i32, AudioObjectID) {
        let uid = CFString::from_str(uid);
        let qualifier: *const CFString = &*uid;
        let mut found: AudioObjectID = kAudioObjectUnknown;
        let mut size = size_of::<AudioObjectID>() as u32;
        let address = address(kAudioHardwarePropertyTranslateUIDToDevice);
        // SAFETY: the address, sizes and buffers are valid for the call; the qualifier is a
        // pointer to a live CFString (`uid` outlives the call) and its size is a pointer's; the
        // output buffer is an AudioObjectID of the size given.
        let status = unsafe {
            AudioObjectGetPropertyData(
                kAudioObjectSystemObject as AudioObjectID,
                NonNull::from(&address),
                size_of::<*const CFString>() as u32,
                NonNull::from(&qualifier).cast::<c_void>().as_ptr(),
                NonNull::from(&mut size),
                NonNull::from(&mut found).cast::<c_void>(),
            )
        };
        (status, found)
    }

    /// Whether the lid is closed: `AppleClamshellState` on `IOPMrootDomain`, which Apple's
    /// public header IOKit/pwr_mgt/IOPM.h documents as a boolean, true when the clamshell is
    /// closed and not present on hardware without one. A Mac without a lid (Mac mini, iMac) is
    /// open. When the root domain cannot be read, or the value is not a boolean, it counts as
    /// closed: the headset is then used, late but never silent (#645, AC-3).
    #[allow(unsafe_code)]
    pub fn lid_closed() -> bool {
        use objc2_core_foundation::{CFBoolean, CFDictionary, CFRetained};
        use objc2_io_kit::{
            IOObjectRelease, IORegistryEntryCreateCFProperty, IOServiceGetMatchingService,
            IOServiceMatching, kAppleClamshellStateKey,
        };
        // SAFETY: the name is a valid C string; the dictionary IOKit returns is ours.
        let Some(matching) = (unsafe { IOServiceMatching(c"IOPMrootDomain".as_ptr()) }) else {
            return true;
        };
        // SAFETY: a mutable dictionary is a dictionary.
        let matching = unsafe { CFRetained::cast_unchecked::<CFDictionary>(matching) };
        // SAFETY: 0 is MACH_PORT_NULL, the default main port (IOKitLib.h); the call consumes
        // the matching dictionary and returns a service we release below.
        let root = unsafe { IOServiceGetMatchingService(0, Some(matching)) };
        if root == 0 {
            return true;
        }
        let key = CFString::from_str(kAppleClamshellStateKey.to_str().unwrap_or_default());
        // SAFETY: `root` is a live registry entry until it is released below; the key is a
        // live CFString; a null allocator is the default one; no options are defined.
        let value = unsafe { IORegistryEntryCreateCFProperty(root, Some(&key), None, 0) };
        IOObjectRelease(root);
        match value {
            None => false,
            Some(value) => value.downcast_ref::<CFBoolean>().is_none_or(|b| b.value()),
        }
    }

    /// Process-wide: one Core Audio listener on the list of devices and on the default input,
    /// registered once and never removed, so its callback never outlives what it reads. It
    /// tells each live watcher on a short-lived thread, off Core Audio's own.
    static WATCHERS: Mutex<Vec<Weak<dyn Fn() + Send + Sync>>> = Mutex::new(Vec::new());
    static LISTENING: Once = Once::new();

    pub fn watch(changed: &Arc<dyn Fn() + Send + Sync>) {
        WATCHERS
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(Arc::downgrade(changed));
        LISTENING.call_once(listen);
    }

    #[allow(unsafe_code)]
    fn listen() {
        for selector in [
            kAudioHardwarePropertyDevices,
            kAudioHardwarePropertyDefaultInputDevice,
        ] {
            let address = address(selector);
            // SAFETY: the address is valid for the call; the listener is a plain function that
            // reads only statics, and its client data is null.
            let status = unsafe {
                AudioObjectAddPropertyListener(
                    kAudioObjectSystemObject as AudioObjectID,
                    NonNull::from(&address),
                    Some(changed),
                    std::ptr::null_mut(),
                )
            };
            if status != 0 {
                tracing::warn!("microphone: no watch of the inputs ({status})");
            }
        }
    }

    /// Core Audio calls this on its own thread when the inputs or the default input change.
    /// `unsafe` only because the listener's type says so: it reads no argument.
    #[allow(unsafe_code)]
    unsafe extern "C-unwind" fn changed(
        _: AudioObjectID,
        _: u32,
        _: NonNull<AudioObjectPropertyAddress>,
        _: *mut c_void,
    ) -> i32 {
        let live: Vec<_> = {
            let mut watchers = WATCHERS.lock().unwrap_or_else(PoisonError::into_inner);
            watchers.retain(|w| w.strong_count() > 0);
            watchers.iter().filter_map(Weak::upgrade).collect()
        };
        if !live.is_empty() {
            let _ = std::thread::Builder::new()
                .name("hyperme-mic-watch".into())
                .spawn(move || live.iter().for_each(|watcher| watcher()));
        }
        0
    }

    /// `kAudioDevicePropertyTransportType`, a UInt32.
    #[allow(unsafe_code)]
    fn transport_type(device: AudioObjectID) -> Option<u32> {
        let mut transport: u32 = 0;
        let mut size = size_of::<u32>() as u32;
        let address = address(kAudioDevicePropertyTransportType);
        // SAFETY: the address, size and output buffer are valid for the call, and the buffer is
        // the size given.
        let status = unsafe {
            AudioObjectGetPropertyData(
                device,
                NonNull::from(&address),
                0,
                std::ptr::null(),
                NonNull::from(&mut size),
                NonNull::from(&mut transport).cast::<c_void>(),
            )
        };
        (status == 0).then_some(transport)
    }
}

/// Elsewhere `cpal` reports the interface in the device's description.
#[cfg(not(target_os = "macos"))]
mod transport {
    use cpal::traits::DeviceTrait;

    use super::InputKind;

    /// No lid is known here (#645 is Mac first): the built-in input counts as usable.
    pub fn lid_closed() -> bool {
        false
    }

    /// No watch here yet: an input's kind is learnt at launch and after a dictation.
    pub fn watch(_: &std::sync::Arc<dyn Fn() + Send + Sync>) {}

    pub fn kind(device: &cpal::Device, _: &cpal::DeviceId) -> Option<InputKind> {
        use cpal::InterfaceType;
        let interface = device.description().ok()?.interface_type();
        Some(match interface {
            InterfaceType::BuiltIn => InputKind::BuiltIn,
            InterfaceType::Bluetooth => InputKind::Bluetooth,
            InterfaceType::Usb => InputKind::Usb,
            InterfaceType::Virtual => InputKind::Virtual,
            _ => InputKind::Other,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A glitch must not force a rebuild on the next start, which would cost the latency that
    /// play and pause save; a lost device must, and one that went away moves to the next choice.
    #[test]
    fn only_lasting_stream_errors_force_a_rebuild() {
        assert_eq!(sort(cpal::ErrorKind::Xrun), StreamError::Passing);
        assert_eq!(sort(cpal::ErrorKind::DeviceChanged), StreamError::Passing);
        assert_eq!(sort(cpal::ErrorKind::DeviceNotAvailable), StreamError::Gone);
        assert_eq!(sort(cpal::ErrorKind::StreamInvalidated), StreamError::Lost);
    }

    /// #250: launch never waits for Core Audio to start; the warm-up runs on its own thread.
    #[test]
    fn warming_up_returns_at_once() {
        let started = std::time::Instant::now();
        warm_up();
        assert!(started.elapsed() < Duration::from_millis(20));
    }

    /// Spec 671 AC-2, reviews of PR 700: a lookup that failed is not kept, so the input is asked
    /// about again; one that answered is kept.
    #[test]
    fn a_failed_lookup_is_asked_again() {
        let backend = CpalBackend::default();
        let id = cpal::DeviceId::new(cpal::default_host().id(), "hyperme-test");
        backend.keep(id.clone(), None);
        assert_eq!(backend.kind(&id), None);
        backend.keep(id.clone(), Some(InputKind::Bluetooth));
        assert_eq!(backend.kind(&id), Some(InputKind::Bluetooth));
    }

    /// Spec 671 R-11: the kind is read from Core Audio's transport type, never from a name; both
    /// Bluetooth transports are Bluetooth.
    #[cfg(target_os = "macos")]
    #[test]
    fn transport_types_map_to_kinds() {
        use objc2_core_audio::{
            kAudioDeviceTransportTypeAggregate, kAudioDeviceTransportTypeBluetooth,
            kAudioDeviceTransportTypeBluetoothLE, kAudioDeviceTransportTypeBuiltIn,
        };
        assert_eq!(
            transport::from_transport(kAudioDeviceTransportTypeBuiltIn),
            InputKind::BuiltIn
        );
        assert_eq!(
            transport::from_transport(kAudioDeviceTransportTypeBluetooth),
            InputKind::Bluetooth
        );
        assert_eq!(
            transport::from_transport(kAudioDeviceTransportTypeBluetoothLE),
            InputKind::Bluetooth
        );
        assert_eq!(
            transport::from_transport(kAudioDeviceTransportTypeAggregate),
            InputKind::Other
        );
    }

    /// #645 AC-3: the lid's state is what `ioreg` shows for `AppleClamshellState` on the root
    /// domain; a Mac without a lid (no such property) is open. Reads the registry only.
    #[cfg(target_os = "macos")]
    #[test]
    fn the_lid_state_matches_ioreg() {
        let out = std::process::Command::new("ioreg")
            .args(["-r", "-k", "AppleClamshellState", "-d", "1"])
            .output()
            .expect("ioreg runs");
        let out = String::from_utf8_lossy(&out.stdout);
        let closed = out
            .lines()
            .any(|l| l.contains("\"AppleClamshellState\" = Yes"));
        assert_eq!(transport::lid_closed(), closed, "{out}");
    }

    /// The UID lookup's call shape is right: Core Audio answers it, and a UID that names no
    /// device finds none. No device is opened or asked about.
    #[cfg(target_os = "macos")]
    #[test]
    fn an_unknown_uid_finds_no_device() {
        use objc2_core_audio::kAudioObjectUnknown;
        assert_eq!(
            transport::translate("hyperme-no-such-device"),
            (0, kAudioObjectUnknown)
        );
    }
}
