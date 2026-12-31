//! The two streams on macOS: the microphone through `cpal`, as a dictation's, and a Core Audio
//! process tap of everything but HyperMe (`AudioHardwareTapping.h`, `CATapDescription.h`).
//!
//! The tap is made as the one that was measured (docs/results/2026-12-24-meetings-slice-0.md,
//! 0.3): mono, private, not muting, read through a private device made for it, whose clock is the
//! output's. Measured there: it goes on when the output changes; when macOS refuses it, it gives
//! zeros and no error; while macOS's question waits, starting it takes 90 seconds, after which it
//! says that all is well and gives nothing.
//!
//! **One thing is not as measured**, so those are to be measured again: that device had
//! `kAudioAggregateDeviceTapAutoStartKey`, with which a start waits until some app plays
//! (`AudioHardware.h`). A call that ended before anything played would leave a tap that begins
//! hours later. Without the key it gives zeros from the start.
//!
//! macOS puts its questions to the user when a stream starts, and at no other moment here.

use std::ffi::{CStr, c_char, c_void};
use std::ptr::NonNull;
use std::sync::Arc;
use std::time::Duration;

use block2::RcBlock;
use dispatch2::{DispatchQueue, DispatchRetained};
use hyperme_core::call_sense::At;
use hyperme_core::meeting::Side;
use hyperme_core::meeting_recorder::{MeetingCapture, News};
use objc2::AnyThread;
use objc2::rc::Retained;
use objc2_core_audio::{
    AudioConvertHostTimeToNanos, AudioDeviceCreateIOProcIDWithBlock, AudioDeviceDestroyIOProcID,
    AudioDeviceIOProcID, AudioDeviceStart, AudioDeviceStop, AudioHardwareCreateAggregateDevice,
    AudioHardwareDestroyAggregateDevice, AudioObjectGetPropertyData,
    AudioObjectGetPropertyDataSize, AudioObjectPropertySelector, AudioObjectSetPropertyData,
    CATapDescription, CATapMuteBehavior, kAudioAggregateDeviceIsPrivateKey,
    kAudioAggregateDeviceIsStackedKey, kAudioAggregateDeviceMainSubDeviceKey,
    kAudioAggregateDeviceNameKey, kAudioAggregateDeviceSubDeviceListKey,
    kAudioAggregateDeviceTapListKey, kAudioAggregateDeviceUIDKey,
    kAudioDevicePropertyDeviceIsAlive, kAudioDevicePropertyDeviceIsRunning,
    kAudioDevicePropertyDeviceUID, kAudioDevicePropertyIOProcStreamUsage,
    kAudioDevicePropertyNominalSampleRate, kAudioDevicePropertyStreams,
    kAudioHardwareBadDeviceError, kAudioHardwareBadObjectError, kAudioHardwareNotRunningError,
    kAudioHardwarePropertyDefaultInputDevice, kAudioHardwarePropertyDefaultSystemOutputDevice,
    kAudioHardwarePropertyServiceRestarted, kAudioHardwarePropertyTranslatePIDToProcessObject,
    kAudioObjectPropertyScopeGlobal, kAudioObjectPropertyScopeInput, kAudioObjectUnknown,
    kAudioSubDeviceUIDKey, kAudioSubTapDriftCompensationKey, kAudioSubTapUIDKey,
    kAudioTapPropertyFormat,
};
use objc2_core_audio_types::{
    AudioBuffer, AudioBufferList, AudioStreamBasicDescription, AudioTimeStamp, AudioTimeStampFlags,
    kAudioFormatFlagIsFloat,
};
use objc2_core_foundation::{CFArray, CFBoolean, CFDictionary, CFRetained, CFString, CFType};
use objc2_foundation::{NSArray, NSNumber, NSOperatingSystemVersion, NSProcessInfo};

use super::{Access, Capture, Devices, Dictating, Ear, Feed, Flow, IsOver, NoStream, queue};
use crate::call_sense::macos::{Listener, SYSTEM, address, answer, get, number, text};
use crate::call_sense::{ObjectId, Refusal};
use crate::microphone::{CpalBackend, InputBackend, InputStream, StreamError, open_timed};
use crate::perf_marks::uptime_ns;
use crate::permissions::{MicrophoneAccess, microphone as microphone_access};

/// Whether this Mac can have meetings: before macOS 26 there is no recognizer for them (R-50).
pub fn supported() -> bool {
    let needed = NSOperatingSystemVersion {
        majorVersion: 26,
        minorVersion: 0,
        patchVersion: 0,
    };
    NSProcessInfo::processInfo().isOperatingSystemAtLeastVersion(needed)
}

/// The streams of this Mac; `None` where they are not [`supported`]. It
/// opens nothing and asks for nothing: [`MeetingCapture::open`] does.
pub fn capture(
    dictating: Dictating,
    tell: impl Fn(News) + Send + Sync + 'static,
) -> Option<Box<dyn MeetingCapture + Send>> {
    if supported() {
        Some(Box::new(Capture::new(ThisMac, dictating, tell)))
    } else {
        None
    }
}

#[derive(Debug)]
struct ThisMac;

/// A stream that runs. The parts are dropped in the order written, so what listens goes first.
enum Stream {
    Microphone {
        _changes: Vec<Listener>,
        input: ObjectId,
        stream: <CpalBackend as InputBackend>::Stream,
    },
    SystemSound {
        _changes: Vec<Listener>,
        reading: Reading,
        device: TapDevice,
        _tap: Tap,
    },
}

impl Devices for ThisMac {
    type Stream = Stream;

    fn now(&self) -> At {
        crate::call_sense::macos::now()
    }

    /// Of system sound macOS says nothing: a refused tap gives zeros, as a call where nobody has
    /// spoken yet does.
    fn access(&self, side: Side) -> Access {
        if side == Side::Them {
            return Access::NotKnown;
        }
        match microphone_access() {
            MicrophoneAccess::NotAsked => Access::Asked,
            MicrophoneAccess::Denied | MicrophoneAccess::Restricted => Access::Refused,
            MicrophoneAccess::Granted => Access::Allowed,
        }
    }

    fn start(&self, side: Side, flow: &Flow) -> Result<(Stream, Ear), NoStream> {
        match side {
            Side::Me | Side::Room => microphone(flow),
            Side::Them => system_sound(flow),
        }
    }

    fn close(&self, stream: &mut Stream) -> bool {
        match stream {
            Stream::Microphone { input, stream, .. } => stream.pause().is_ok() || !may_run(*input),
            // With no device to read it through, nothing reads the tap. A tap that is left over
            // hears nothing.
            Stream::SystemSound {
                reading, device, ..
            } => reading.stop() || device.destroy(),
        }
    }

    fn let_go(&self, stream: Stream) -> IsOver {
        let device = match &stream {
            Stream::Microphone { input, .. } => *input,
            Stream::SystemSound { device, .. } => device.id,
        };
        drop(stream);
        is_over_on(device)
    }
}

/// Whether this process may still be reading a device. A dictation on the same microphone counts
/// too, and is over soon.
fn may_run(device: ObjectId) -> bool {
    match number(device, kAudioDevicePropertyDeviceIsRunning) {
        Ok(runs) => runs != 0,
        Err(Refusal::Gone) => false,
        Err(Refusal::Failed(status)) => status != kAudioHardwareBadDeviceError,
    }
}

fn is_over_on(device: ObjectId) -> IsOver {
    IsOver(Box::new(move || !may_run(device)))
}

impl From<Refusal> for NoStream {
    fn from(refusal: Refusal) -> Self {
        NoStream::Failed(format!("Core Audio: {refusal:?}"))
    }
}

fn failed(why: &str) -> NoStream {
    NoStream::Failed(why.into())
}

/// Whether what a stream was opened on is still so. It asks Core Audio.
type Same = Arc<dyn Fn() -> bool + Send + Sync>;

/// Ends the `flow` when one of these changes and it is no longer the same, or when the sound
/// service started again, which leaves every stream of before with nothing.
fn listen(
    to: &[(ObjectId, &'static [AudioObjectPropertySelector])],
    flow: &Flow,
    same: &Same,
) -> Result<Vec<Listener>, Refusal> {
    let queue: DispatchRetained<DispatchQueue> =
        DispatchQueue::new("org.hyperme.meeting-capture", None);
    let listen = |&(object, selectors): &(ObjectId, &'static [AudioObjectPropertySelector])| {
        let (flow, same) = (flow.clone(), Arc::clone(same));
        Listener::add(object, selectors, &queue, move |changed| {
            let restarted = changed
                .iter()
                .any(|a| a.mSelector == kAudioHardwarePropertyServiceRestarted);
            if restarted || !same() {
                flow.end();
            }
        })
    };
    to.iter().map(listen).collect()
}

const DEVICE_CHANGES: &[AudioObjectPropertySelector] = &[
    kAudioDevicePropertyDeviceIsAlive,
    kAudioDevicePropertyNominalSampleRate,
];

/// The rate a device runs at.
fn rate_of(device: ObjectId) -> Result<f64, Refusal> {
    let mut rate = [0_f64];
    // SAFETY: the property is a Float64 (`AudioHardwareBase.h`), and any bytes are one.
    #[allow(unsafe_code)]
    let _size = unsafe { get(device, kAudioDevicePropertyNominalSampleRate, &mut rate) }?;
    Ok(rate[0])
}

/// The system's default input, as the apps that hold the call use, whatever a dictation prefers.
fn microphone(flow: &Flow) -> Result<(Stream, Ear), NoStream> {
    let input = number(SYSTEM, kAudioHardwarePropertyDefaultInputDevice)?;
    if input == kAudioObjectUnknown {
        return Err(failed("there is no microphone"));
    }
    let rate = rate_of(input)?;
    let same: Same = Arc::new(move || {
        number(SYSTEM, kAudioHardwarePropertyDefaultInputDevice) == Ok(input)
            && number(input, kAudioDevicePropertyDeviceIsAlive) == Ok(1)
            && rate_of(input) == Ok(rate)
    });
    let changes = listen(
        &[
            (
                SYSTEM,
                &[
                    kAudioHardwarePropertyDefaultInputDevice,
                    kAudioHardwarePropertyServiceRestarted,
                ],
            ),
            (input, DEVICE_CHANGES),
        ],
        flow,
        &same,
    )?;

    let backend = CpalBackend::default();
    let device = backend
        .default_input()
        .ok_or_else(|| failed("there is no microphone"))?;
    let mut ear = None;
    let on_error = {
        let flow = flow.clone();
        Box::new(move |error: StreamError| {
            if error != StreamError::Passing {
                flow.end();
            }
        })
    };
    let (stream, _) = open_timed(
        &device,
        |format| {
            let (feed, its_ear) = queue(format.rate, flow);
            ear = Some(its_ear);
            let channels = usize::from(format.channels);
            move |data: &[f32], ago: Option<Duration>| {
                let now = crate::call_sense::macos::now();
                let captured = ago.and_then(|ago| now.checked_sub(ago));
                feed.put(now, captured, data, channels);
            }
        },
        on_error,
    )
    .map_err(NoStream::Failed)?;
    let ear = ear.ok_or_else(|| failed("the microphone has no format"))?;
    if let Err(e) = stream.play() {
        drop(stream);
        return Err(if may_run(input) {
            NoStream::StillRuns(e, is_over_on(input))
        } else {
            NoStream::Failed(e)
        });
    }
    // What changed before the listeners were there.
    if !same() {
        flow.end();
    }
    let stream = Stream::Microphone {
        _changes: changes,
        input,
        stream,
    };
    Ok((stream, ear))
}

fn system_sound(flow: &Flow) -> Result<(Stream, Ear), NoStream> {
    // As measured. It only gives the clock: the tap hears what goes to any output.
    let output = number(SYSTEM, kAudioHardwarePropertyDefaultSystemOutputDevice)?;
    // SAFETY: a CFString (`AudioHardwareBase.h`).
    #[allow(unsafe_code)]
    let output_uid = unsafe { text(output, kAudioDevicePropertyDeviceUID) }?
        .ok_or_else(|| failed("there is no output"))?;
    let (tap, tap_uid) = Tap::new()?;
    let mut device = TapDevice::new(&output_uid, &tap_uid)?;
    // All that a device gives has one rate, the tap's sound too.
    let rate = rate_of(device.id)?;
    if !(1.0..=1_000_000.0).contains(&rate) {
        return Err(failed("system sound has no rate"));
    }
    let id = device.id;
    let same: Same = Arc::new(move || {
        number(output, kAudioDevicePropertyDeviceIsAlive) == Ok(1) && rate_of(id) == Ok(rate)
    });
    let changes = listen(
        &[
            (SYSTEM, &[kAudioHardwarePropertyServiceRestarted]),
            (output, DEVICE_CHANGES),
            (id, DEVICE_CHANGES),
        ],
        flow,
        &same,
    )?;
    let (feed, ear) = queue(rate as u32, flow);
    let mut reading = Reading::new(id, input_streams(output)?, feed)?;
    if let Err(e) = reading.start() {
        if reading.stop() || device.destroy() {
            return Err(e.into());
        }
        drop((changes, reading, device, tap));
        return Err(NoStream::StillRuns(format!("{e:?}"), is_over_on(id)));
    }
    if !same() {
        flow.end();
    }
    let stream = Stream::SystemSound {
        _changes: changes,
        reading,
        device,
        _tap: tap,
    };
    Ok((stream, ear))
}

/// Core Audio's number for this process, so that its own sounds are left out.
fn this_process() -> Result<ObjectId, NoStream> {
    let pid = std::process::id();
    let mut address = address(
        kAudioHardwarePropertyTranslatePIDToProcessObject,
        kAudioObjectPropertyScopeGlobal,
    );
    let mut process: ObjectId = kAudioObjectUnknown;
    let mut size = size_of::<ObjectId>() as u32;
    // SAFETY: the address, the sizes and the buffers are valid for the call. The qualifier is a
    // `pid_t`, 32 bits, and the answer an object's number, of the size given.
    #[allow(unsafe_code)]
    answer(unsafe {
        AudioObjectGetPropertyData(
            SYSTEM,
            NonNull::from(&mut address),
            size_of::<u32>() as u32,
            (&raw const pid).cast::<c_void>(),
            NonNull::from(&mut size),
            NonNull::from(&mut process).cast::<c_void>(),
        )
    })?;
    // Rather no sound for now than a recording with our own in it.
    if process == kAudioObjectUnknown {
        return Err(failed("Core Audio does not know this process"));
    }
    Ok(process)
}

type CreateTap = unsafe extern "C-unwind" fn(*const CATapDescription, *mut ObjectId) -> i32;
type DestroyTap = unsafe extern "C-unwind" fn(ObjectId) -> i32;

#[allow(unsafe_code)]
unsafe extern "C" {
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
}

/// Looks a function up while running: one that is linked to and missing stops the app from
/// launching, and these two are only there from macOS 14.2 on.
fn look_up(name: &CStr) -> Result<NonNull<c_void>, NoStream> {
    /// `RTLD_DEFAULT` in `<dlfcn.h>`: all that is loaded.
    const EVERYWHERE: *mut c_void = std::ptr::without_provenance_mut(-2_isize as usize);
    // SAFETY: the name ends in a zero, and the call only reads it.
    #[allow(unsafe_code)]
    let found = unsafe { dlsym(EVERYWHERE, name.as_ptr()) };
    NonNull::new(found).ok_or_else(|| failed("this macOS cannot record system sound"))
}

/// A tap of all the sound but ours. It hears nothing until it is read.
struct Tap {
    id: ObjectId,
    destroy: DestroyTap,
}

impl Tap {
    /// The tap and its UID.
    #[allow(unsafe_code)]
    fn new() -> Result<(Self, String), NoStream> {
        let ours = NSArray::from_retained_slice(&[NSNumber::new_u32(this_process()?)]);
        let create = look_up(c"AudioHardwareCreateProcessTap")?;
        let destroy = look_up(c"AudioHardwareDestroyProcessTap")?;
        // SAFETY: these are their types in `AudioHardwareTapping.h`.
        let (create, destroy) = unsafe {
            (
                std::mem::transmute::<*mut c_void, CreateTap>(create.as_ptr()),
                std::mem::transmute::<*mut c_void, DestroyTap>(destroy.as_ptr()),
            )
        };
        // SAFETY: the array holds the numbers of process objects, as asked.
        let what: Retained<CATapDescription> = unsafe {
            CATapDescription::initMonoGlobalTapButExcludeProcesses(CATapDescription::alloc(), &ours)
        };
        // SAFETY: plain setters and getters of an object that only we hold.
        let uid = unsafe {
            what.setPrivate(true);
            what.setMuteBehavior(CATapMuteBehavior::Unmuted);
            what.UUID().UUIDString().to_string()
        };
        let mut id = kAudioObjectUnknown;
        // SAFETY: the description and the number are valid for the call.
        answer(unsafe { create(&raw const *what, &mut id) })?;
        let tap = Tap { id, destroy };
        tap.gives_floats()?;
        Ok((tap, uid))
    }

    /// What [`Reading`] takes for granted.
    fn gives_floats(&self) -> Result<(), NoStream> {
        let mut format = [AudioStreamBasicDescription {
            mSampleRate: 0.0,
            mFormatID: 0,
            mFormatFlags: 0,
            mBytesPerPacket: 0,
            mFramesPerPacket: 0,
            mBytesPerFrame: 0,
            mChannelsPerFrame: 0,
            mBitsPerChannel: 0,
            mReserved: 0,
        }];
        // SAFETY: the property is this struct (`AudioHardware.h`), all of it numbers.
        #[allow(unsafe_code)]
        let _size = unsafe { get(self.id, kAudioTapPropertyFormat, &mut format) }?;
        let [format] = format;
        if format.mBitsPerChannel == 32 && format.mFormatFlags & kAudioFormatFlagIsFloat != 0 {
            Ok(())
        } else {
            Err(failed("system sound has a format that is not known"))
        }
    }
}

impl Drop for Tap {
    fn drop(&mut self) {
        // SAFETY: made by `Tap::new`, and destroyed once.
        #[allow(unsafe_code)]
        let status = unsafe { (self.destroy)(self.id) };
        is_over("destroying the tap", status);
    }
}

/// What Core Audio says to an end: whether the thing has ended, or was no longer there.
fn is_over(what: &str, status: i32) -> bool {
    if status != 0 {
        tracing::warn!("meeting: {what}: Core Audio says {status}");
    }
    [
        0,
        kAudioHardwareNotRunningError,
        kAudioHardwareBadObjectError,
        kAudioHardwareBadDeviceError,
    ]
    .contains(&status)
}

/// The device a tap is read through. Private: no other app sees it, and it goes with this process.
struct TapDevice {
    id: ObjectId,
    destroyed: bool,
}

impl TapDevice {
    fn new(output_uid: &str, tap_uid: &str) -> Result<Self, NoStream> {
        // It has to be one that no other device has.
        let own_uid = CFString::from_str(&format!("org.hyperme.meeting.{tap_uid}"));
        let name = CFString::from_str("HyperMe meeting");
        let output = CFString::from_str(output_uid);
        let tap = CFString::from_str(tap_uid);
        let (own_uid, name): (&CFType, &CFType) = (&own_uid, &name);
        let (output, tap): (&CFType, &CFType) = (&output, &tap);
        let (yes, no): (&CFType, &CFType) = (CFBoolean::new(true), CFBoolean::new(false));

        let outputs =
            CFArray::from_retained_objects(&[dictionary(&[(kAudioSubDeviceUIDKey, output)])]);
        let taps = CFArray::from_retained_objects(&[dictionary(&[
            (kAudioSubTapUIDKey, tap),
            (kAudioSubTapDriftCompensationKey, yes),
        ])]);
        let (outputs, taps): (&CFType, &CFType) = (&outputs, &taps);
        let device = dictionary(&[
            (kAudioAggregateDeviceNameKey, name),
            (kAudioAggregateDeviceUIDKey, own_uid),
            (kAudioAggregateDeviceMainSubDeviceKey, output),
            (kAudioAggregateDeviceIsPrivateKey, yes),
            (kAudioAggregateDeviceIsStackedKey, no),
            (kAudioAggregateDeviceSubDeviceListKey, outputs),
            (kAudioAggregateDeviceTapListKey, taps),
        ]);
        let device: &CFDictionary = (*device).as_ref();
        let mut id = kAudioObjectUnknown;
        // SAFETY: the keys and values are of the types `AudioHardware.h` gives for them, and the
        // number is valid for the call.
        #[allow(unsafe_code)]
        answer(unsafe { AudioHardwareCreateAggregateDevice(device, NonNull::from(&mut id)) })?;
        Ok(TapDevice {
            id,
            destroyed: false,
        })
    }

    /// Whether it is gone.
    fn destroy(&mut self) -> bool {
        if !self.destroyed {
            // SAFETY: made by `TapDevice::new`, and not destroyed yet.
            #[allow(unsafe_code)]
            let status = unsafe { AudioHardwareDestroyAggregateDevice(self.id) };
            self.destroyed = is_over("destroying the tap's device", status);
        }
        self.destroyed
    }
}

impl Drop for TapDevice {
    fn drop(&mut self) {
        self.destroy();
    }
}

fn dictionary(entries: &[(&CStr, &CFType)]) -> CFRetained<CFDictionary<CFString, CFType>> {
    let keys: Vec<CFRetained<CFString>> = entries
        .iter()
        .map(|(key, _)| CFString::from_str(&key.to_string_lossy()))
        .collect();
    let keys: Vec<&CFString> = keys.iter().map(|key| &**key).collect();
    let values: Vec<&CFType> = entries.iter().map(|&(_, value)| value).collect();
    CFDictionary::from_slices(&keys, &values)
}

/// The tap's device, being read.
struct Reading {
    device: ObjectId,
    reader: AudioDeviceIOProcID,
    /// Not started yet, or no longer running.
    stopped: bool,
}

/// How many streams of sound a device takes in.
fn input_streams(device: ObjectId) -> Result<usize, Refusal> {
    let mut streams = address(kAudioDevicePropertyStreams, kAudioObjectPropertyScopeInput);
    let mut size = 0_u32;
    // SAFETY: the address and the size are valid for the call.
    #[allow(unsafe_code)]
    answer(unsafe {
        AudioObjectGetPropertyDataSize(
            device,
            NonNull::from(&mut streams),
            0,
            std::ptr::null(),
            NonNull::from(&mut size),
        )
    })?;
    Ok(size as usize / size_of::<ObjectId>())
}

impl Reading {
    /// `outputs_own` is how many inputs the output in the device has itself.
    #[allow(unsafe_code)]
    fn new(device: ObjectId, outputs_own: usize, feed: Feed) -> Result<Self, NoStream> {
        let block = RcBlock::new(
            move |_: NonNull<AudioTimeStamp>,
                  input: NonNull<AudioBufferList>,
                  captured: NonNull<AudioTimeStamp>,
                  _: NonNull<AudioBufferList>,
                  _: NonNull<AudioTimeStamp>| {
                // SAFETY: Core Audio gives a list and a time that are valid during the call.
                let (block, captured) = unsafe { (last_buffer(input), captured.as_ref()) };
                let now = crate::call_sense::macos::now();
                let captured = ago(captured).and_then(|ago| now.checked_sub(ago));
                // Also with no samples: it says that the device runs.
                let (data, channels) = block.unwrap_or((&[], 1));
                feed.put(now, captured, data, channels);
            },
        );
        let mut reader: AudioDeviceIOProcID = None;
        // SAFETY: the number is valid for the call. Core Audio keeps a copy of the block until the
        // reader is destroyed, and the block owns all it uses, so that a late call touches nothing
        // freed. With no queue it is called on the audio thread, one call at a time.
        answer(unsafe {
            AudioDeviceCreateIOProcIDWithBlock(
                NonNull::from(&mut reader),
                device,
                None,
                RcBlock::as_ptr(&block),
            )
        })?;
        // From here on dropping it stops and destroys the reader.
        let reading = Reading {
            device,
            reader,
            stopped: true,
        };
        reading.only_the_tap(outputs_own)?;
        Ok(reading)
    }

    /// Comes back when macOS says that it reads, which is no sign that it does: with its question
    /// on the screen that takes up to 90 seconds, and nothing comes then. Blocks may come before
    /// it is back.
    fn start(&mut self) -> Result<(), Refusal> {
        self.stopped = false;
        // SAFETY: the reader is the device's, and is destroyed only when this is dropped.
        #[allow(unsafe_code)]
        answer(unsafe { AudioDeviceStart(self.device, self.reader) })
    }

    /// An output such as a headset has a microphone too, and the device would open it with nobody
    /// counting it; a Bluetooth one answers that with the sound quality of a phone call. The tap
    /// is the last stream. When this cannot be made sure of, nothing is started.
    #[allow(unsafe_code)]
    fn only_the_tap(&self, outputs_own: usize) -> Result<(), NoStream> {
        /// A device that has just been made may list its streams a moment late.
        const LOOKS: usize = 20;
        const BETWEEN: Duration = Duration::from_millis(25);
        let mut count = input_streams(self.device)?;
        for _ in 1..LOOKS {
            if count > outputs_own {
                break;
            }
            std::thread::sleep(BETWEEN);
            count = input_streams(self.device)?;
        }
        if count <= outputs_own {
            return Err(failed("the tap's device does not list the tap"));
        }
        if count == 1 {
            return Ok(());
        }
        // `AudioHardwareIOProcStreamUsage`: the reader's address, how many streams, and for each
        // whether it is on. In 32-bit words, after the address: the count, then the streams.
        let words = 3 + count;
        let mut usage = vec![0_u64; words.div_ceil(2)];
        usage[0] = self.reader.map_or(0, |reader| reader as usize as u64);
        // SAFETY: the same memory, seen as twice as many words of half the size.
        let half = unsafe {
            std::slice::from_raw_parts_mut(usage.as_mut_ptr().cast::<u32>(), usage.len() * 2)
        };
        half[2] = count as u32;
        half[words - 1] = 1;
        let mut address = address(
            kAudioDevicePropertyIOProcStreamUsage,
            kAudioObjectPropertyScopeInput,
        );
        // SAFETY: the address and the buffer are valid for the call, and the buffer holds the
        // struct that the property takes, of the size given.
        answer(unsafe {
            AudioObjectSetPropertyData(
                self.device,
                NonNull::from(&mut address),
                0,
                std::ptr::null(),
                (words * size_of::<u32>()) as u32,
                NonNull::from(usage.as_mut_slice()).cast::<c_void>(),
            )
        })?;
        Ok(())
    }

    /// Whether it no longer runs.
    fn stop(&mut self) -> bool {
        if !self.stopped {
            // SAFETY: the reader is the device's, and is destroyed only when this is dropped.
            #[allow(unsafe_code)]
            let status = unsafe { AudioDeviceStop(self.device, self.reader) };
            self.stopped = is_over("stopping system sound", status);
        }
        self.stopped
    }
}

impl Drop for Reading {
    fn drop(&mut self) {
        self.stop();
        // SAFETY: the reader was made for this device, and is destroyed once. A device that is
        // gone is an error like any other.
        #[allow(unsafe_code)]
        let status = unsafe { AudioDeviceDestroyIOProcID(self.device, self.reader) };
        is_over("ending the reading of system sound", status);
    }
}

/// How long ago that was, if it says so. Its clock stands still while the Mac sleeps, and that of
/// the meeting does not, so only the time between two moments goes from one to the other.
fn ago(time: &AudioTimeStamp) -> Option<Duration> {
    if time.mFlags.0 & AudioTimeStampFlags::HostTimeValid.0 == 0 {
        return None;
    }
    // SAFETY: it takes a number by value and returns another.
    #[allow(unsafe_code)]
    let then = unsafe { AudioConvertHostTimeToNanos(time.mHostTime) };
    Some(Duration::from_nanos(uptime_ns().saturating_sub(then)))
}

/// The samples of the last buffer, which is the tap's (measured), and how many make a frame.
///
/// # Safety
///
/// `list` must be a valid list of buffers of 32-bit floats, for as long as the samples are used.
#[allow(unsafe_code)]
unsafe fn last_buffer<'a>(list: NonNull<AudioBufferList>) -> Option<(&'a [f32], usize)> {
    let list = list.as_ptr();
    // SAFETY: the list has as many buffers as it says, one after another from the first on.
    let buffer: AudioBuffer = unsafe {
        let last = ((*list).mNumberBuffers as usize).checked_sub(1)?;
        *(&raw const (*list).mBuffers)
            .cast::<AudioBuffer>()
            .add(last)
    };
    if buffer.mData.is_null() {
        return None;
    }
    let samples = buffer.mDataByteSize as usize / size_of::<f32>();
    // SAFETY: the buffer has that many bytes, and Core Audio aligns its samples.
    let data = unsafe { std::slice::from_raw_parts(buffer.mData.cast::<f32>(), samples) };
    Some((data, buffer.mNumberChannels as usize))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 6.5, slice 0: with an output that has a microphone too, the tap is the last buffer.
    #[test]
    #[allow(unsafe_code)]
    fn the_last_buffer_is_the_one_read() {
        #[repr(C)]
        struct Two {
            list: AudioBufferList,
            second: AudioBuffer,
        }
        let mut samples = [[0.1_f32; 4], [0.5; 4]];
        let [first, second] = samples.each_mut().map(|s| AudioBuffer {
            mNumberChannels: 2,
            mDataByteSize: size_of_val(s) as u32,
            mData: s.as_mut_ptr().cast::<c_void>(),
        });
        let mut two = Two {
            list: AudioBufferList {
                mNumberBuffers: 2,
                mBuffers: [first],
            },
            second,
        };
        // SAFETY: two buffers one after another, as Core Audio lays them out, alive to the end.
        let last = unsafe { last_buffer(NonNull::from(&mut two).cast::<AudioBufferList>()) };
        assert_eq!(last, Some(([0.5; 4].as_slice(), 2)));
        // A stream that is off has no samples.
        two.second.mData = std::ptr::null_mut();
        // SAFETY: as above.
        let last = unsafe { last_buffer(NonNull::from(&mut two).cast::<AudioBufferList>()) };
        assert_eq!(last, None);
    }
}
