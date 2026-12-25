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
        let on_audio = |format| {
            let mut on_audio = on_audio(format);
            move |data: &[f32], _: &cpal::InputCallbackInfo| on_audio(data)
        };
        build(device, on_audio, on_error)
    }

    fn lid_closed(&self) -> bool {
        crate::power::lid().closed()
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

/// Opens a device as [`InputBackend::open`] does, for a meeting (#1293): each block comes with how
/// long ago the device captured its first frame, if that can be.
#[cfg(target_os = "macos")]
pub(crate) fn open_timed<A>(
    device: &cpal::Device,
    on_audio: impl FnOnce(Format) -> A,
    on_error: OnError,
) -> Result<(CpalStream, Format), String>
where
    A: FnMut(&[f32], Option<Duration>) + Send + 'static,
{
    let on_audio = |format| {
        let mut on_audio = on_audio(format);
        move |data: &[f32], info: &cpal::InputCallbackInfo| {
            // cpal's instants are on the clock of `now`.
            let captured = info.timestamp().capture.as_nanos();
            on_audio(data, ago(now(), captured));
        }
    };
    build(device, on_audio, on_error)
}

/// How long before `now` that was, both in nanoseconds; `None` for a moment still to come.
#[cfg(any(test, target_os = "macos"))]
fn ago(now: u64, captured: u128) -> Option<Duration> {
    let captured = u64::try_from(captured).ok()?;
    now.checked_sub(captured).map(Duration::from_nanos)
}

fn build<A>(
    device: &cpal::Device,
    on_audio: impl FnOnce(Format) -> A,
    on_error: OnError,
) -> Result<(CpalStream, Format), String>
where
    A: FnMut(&[f32], &cpal::InputCallbackInfo) + Send + 'static,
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
        SampleFormat::F32 => input_stream::<f32, A>(device, &config, on_audio, on_error),
        SampleFormat::I16 => input_stream::<i16, A>(device, &config, on_audio, on_error),
        SampleFormat::I32 => input_stream::<i32, A>(device, &config, on_audio, on_error),
        other => return Err(format!("unsupported microphone sample format: {other}")),
    }
    .map_err(|e| format!("could not open the microphone: {e}"))?;
    Ok((CpalStream(stream), format))
}

fn input_stream<T, A>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    mut on_audio: A,
    mut on_error: OnError,
) -> Result<cpal::Stream, cpal::Error>
where
    A: FnMut(&[f32], &cpal::InputCallbackInfo) + Send + 'static,
    T: SizedSample,
    f32: FromSample<T>,
{
    // Room for any block a device gives, so that the audio thread does not allocate.
    let mut block = Vec::with_capacity(8192);
    device.build_input_stream(
        *config,
        move |data: &[T], info: &cpal::InputCallbackInfo| {
            block.clear();
            block.extend(data.iter().map(|&s| f32::from_sample(s)));
            on_audio(&block, info);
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
        let device = device(id.id())?;
        let transport = transport_type(device)?;
        let apple = transport == kAudioDeviceTransportTypeUSB
            && manufacturer(device).is_some_and(|m| m == APPLE);
        Some(from_transport(transport, apple))
    }

    /// The maker Core Audio reports for Apple's own devices. **Unverified** that a Studio
    /// Display's microphone reports it (#723 AC-4): a step for a person in the pull request.
    const APPLE: &str = "Apple Inc.";

    /// `apple`: the device's maker is Apple. An Apple-made USB input is a display's
    /// microphone, as a Studio Display's (#723 AC-4).
    pub(super) fn from_transport(transport: u32, apple: bool) -> InputKind {
        #[allow(non_upper_case_globals)]
        match transport {
            kAudioDeviceTransportTypeUSB if apple => InputKind::Display,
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
    /// Each watcher returns at once (it only asks the policy's one learning job for a pass,
    /// #723 AC-6), so it is called here, with no thread of its own. `unsafe` only because the
    /// listener's type says so: it reads no argument.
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
        live.iter().for_each(|watcher| watcher());
        0
    }

    /// `kAudioObjectPropertyManufacturer`, a CFString the caller releases (AudioHardwareBase.h).
    #[allow(unsafe_code)]
    fn manufacturer(device: AudioObjectID) -> Option<String> {
        use objc2_core_audio::kAudioObjectPropertyManufacturer;
        use objc2_core_foundation::CFRetained;
        let mut name: *const CFString = std::ptr::null();
        let mut size = size_of::<*const CFString>() as u32;
        let address = address(kAudioObjectPropertyManufacturer);
        // SAFETY: the address, size and output buffer are valid for the call, and the buffer
        // holds one CFString pointer, the size given.
        let status = unsafe {
            AudioObjectGetPropertyData(
                device,
                NonNull::from(&address),
                0,
                std::ptr::null(),
                NonNull::from(&mut size),
                NonNull::from(&mut name).cast::<c_void>(),
            )
        };
        let name = NonNull::new(name.cast_mut()).filter(|_| status == 0)?;
        // SAFETY: the property hands over a retained CFString, released on drop.
        let name = unsafe { CFRetained::from_raw(name) };
        Some(name.to_string())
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
            kAudioDeviceTransportTypeUSB,
        };
        use transport::from_transport;
        assert_eq!(
            from_transport(kAudioDeviceTransportTypeBuiltIn, true),
            InputKind::BuiltIn
        );
        assert_eq!(
            from_transport(kAudioDeviceTransportTypeBluetooth, true),
            InputKind::Bluetooth
        );
        assert_eq!(
            from_transport(kAudioDeviceTransportTypeBluetoothLE, false),
            InputKind::Bluetooth
        );
        assert_eq!(
            from_transport(kAudioDeviceTransportTypeAggregate, true),
            InputKind::Other
        );
        // #723 AC-4: an Apple-made USB input is a display's microphone; another maker's is USB.
        assert_eq!(
            from_transport(kAudioDeviceTransportTypeUSB, true),
            InputKind::Display
        );
        assert_eq!(
            from_transport(kAudioDeviceTransportTypeUSB, false),
            InputKind::Usb
        );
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

    /// #1293, AC-14: a moment of capture that is still to come is no moment.
    #[test]
    fn a_capture_still_to_come_has_no_time() {
        assert_eq!(ago(500, 200), Some(Duration::from_nanos(300)));
        assert_eq!(ago(500, 501), None);
        assert_eq!(ago(500, u128::MAX), None);
    }
}
