//! Core Audio's process objects (`AudioHardware.h`, macOS 14.2 and later; before that the list
//! cannot be read, and the sensor says so).
//!
//! What was measured (docs/results/2026-12-24-meetings-slice-0.md, 0.2): the notice named for the
//! microphone never comes by itself. The ones about a process's devices (`pdv#`) and about its
//! running at all (`pir?`) do, so those are listened to and the microphone is read again.

use std::ffi::c_void;
use std::ptr::NonNull;
use std::time::Duration;

use block2::RcBlock;
use dispatch2::{DispatchQueue, DispatchRetained};
use hyperme_core::call_sense::At;
use objc2_core_audio::{
    AudioObjectAddPropertyListenerBlock, AudioObjectGetPropertyData,
    AudioObjectGetPropertyDataSize, AudioObjectPropertyAddress, AudioObjectPropertySelector,
    AudioObjectRemovePropertyListenerBlock, kAudioHardwareBadObjectError,
    kAudioHardwareBadPropertySizeError, kAudioHardwarePropertyProcessObjectList,
    kAudioHardwarePropertyServiceRestarted, kAudioObjectPropertyElementMain,
    kAudioObjectPropertyScopeGlobal, kAudioObjectPropertyScopeWildcard, kAudioObjectSystemObject,
    kAudioProcessPropertyBundleID, kAudioProcessPropertyDevices, kAudioProcessPropertyIsRunning,
    kAudioProcessPropertyIsRunningInput, kAudioProcessPropertyIsRunningOutput,
    kAudioProcessPropertyPID,
};
use objc2_core_foundation::{CFRetained, CFString};

use super::{AudioProcesses, Notice, ObjectId, ProcessSense, Refusal, Tell, Use, Who};

pub(crate) const SYSTEM: ObjectId = kAudioObjectSystemObject as ObjectId;

/// HyperMe's bundle id (`app/src-tauri/tauri.conf.json`).
const OURS: &str = "org.hyperme.HyperMe";

/// `CLOCK_MONOTONIC_RAW` in `<time.h>`: it goes on while the Mac sleeps, unlike `Instant`.
const CLOCK_MONOTONIC_RAW: u32 = 4;

#[allow(unsafe_code)]
unsafe extern "C" {
    fn clock_gettime_nsec_np(clock_id: u32) -> u64;
}

/// The sensor of this Mac.
pub type MacCallSense = ProcessSense<MacProcesses>;

impl MacCallSense {
    pub fn of_this_mac() -> Self {
        ProcessSense::over(MacProcesses {
            queue: DispatchQueue::new("org.hyperme.call-sense", None),
        })
    }
}

/// The moment now, on the clock of the sensor's readings.
pub fn now() -> At {
    // SAFETY: it takes a clock's number by value and returns a plain integer (macOS 10.12 on).
    #[allow(unsafe_code)]
    Duration::from_nanos(unsafe { clock_gettime_nsec_np(CLOCK_MONOTONIC_RAW) })
}

#[derive(Debug)]
pub struct MacProcesses {
    /// Where the notices arrive, so that Core Audio's own thread and the app's main one do no
    /// work for us.
    queue: DispatchRetained<DispatchQueue>,
}

pub(crate) fn address(
    selector: AudioObjectPropertySelector,
    scope: u32,
) -> AudioObjectPropertyAddress {
    AudioObjectPropertyAddress {
        mSelector: selector,
        mScope: scope,
        mElement: kAudioObjectPropertyElementMain,
    }
}

pub(crate) fn answer(status: i32) -> Result<(), Refusal> {
    match status {
        0 => Ok(()),
        s if s == kAudioHardwareBadObjectError => Err(Refusal::Gone),
        s => Err(Refusal::Failed(s)),
    }
}

/// Reads a property into `into` and says how many bytes came.
///
/// # Safety
///
/// `T` must be what the property holds, and valid for any bytes the property gives.
#[allow(unsafe_code)]
pub(crate) unsafe fn get<T>(
    object: ObjectId,
    selector: AudioObjectPropertySelector,
    into: &mut [T],
) -> Result<usize, Refusal> {
    let mut address = address(selector, kAudioObjectPropertyScopeGlobal);
    let mut size = size_of_val(into) as u32;
    // SAFETY: the address, the size and the buffer are valid for the call, and the buffer is of
    // the size given.
    answer(unsafe {
        AudioObjectGetPropertyData(
            object,
            NonNull::from(&mut address),
            0,
            std::ptr::null(),
            NonNull::from(&mut size),
            NonNull::from(into).cast::<c_void>(),
        )
    })?;
    Ok(size as usize)
}

/// A property that is one 32-bit number.
pub(crate) fn number(
    object: ObjectId,
    selector: AudioObjectPropertySelector,
) -> Result<u32, Refusal> {
    let mut value = [0_u32];
    // SAFETY: a number may hold any bytes. Of a property that is longer or shorter, only the size
    // is looked at.
    #[allow(unsafe_code)]
    let size = unsafe { get(object, selector, &mut value) }?;
    if size == size_of::<u32>() {
        Ok(value[0])
    } else {
        Err(Refusal::Failed(kAudioHardwareBadPropertySizeError))
    }
}

/// A property that is a text; `None` when it is empty.
///
/// # Safety
///
/// The property must hold a CFString.
#[allow(unsafe_code)]
pub(crate) unsafe fn text(
    object: ObjectId,
    selector: AudioObjectPropertySelector,
) -> Result<Option<String>, Refusal> {
    let mut text: [*mut CFString; 1] = [std::ptr::null_mut()];
    // SAFETY: the CFString is ours to release (`AudioHardware.h`).
    let text = unsafe {
        get(object, selector, &mut text)?;
        NonNull::new(text[0]).map(|text| CFRetained::from_raw(text))
    };
    Ok(text.map(|t| t.to_string()).filter(|t| !t.is_empty()))
}

/// Whether it is this process, or another copy of HyperMe that runs from its bundle.
fn is_ours(pid: u32, bundle_id: Option<&str>) -> bool {
    pid == std::process::id()
        || bundle_id
            .and_then(|id| id.strip_prefix(OURS))
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
}

impl AudioProcesses for MacProcesses {
    type Listener = Listener;

    fn now(&self) -> At {
        now()
    }

    fn list(&self) -> Result<Vec<ObjectId>, Refusal> {
        let mut address = address(
            kAudioHardwarePropertyProcessObjectList,
            kAudioObjectPropertyScopeGlobal,
        );
        let mut size = 0_u32;
        // SAFETY: the address and the size are valid for the call.
        #[allow(unsafe_code)]
        answer(unsafe {
            AudioObjectGetPropertyDataSize(
                SYSTEM,
                NonNull::from(&mut address),
                0,
                std::ptr::null(),
                NonNull::from(&mut size),
            )
        })?;
        let mut ids = vec![0; size as usize / size_of::<ObjectId>()];
        if ids.is_empty() {
            return Ok(ids);
        }
        // SAFETY: the property is an array of object numbers.
        #[allow(unsafe_code)]
        let size = unsafe { get(SYSTEM, kAudioHardwarePropertyProcessObjectList, &mut ids) }?;
        // Shorter if a process ended in between.
        ids.truncate(size / size_of::<ObjectId>());
        Ok(ids)
    }

    fn who(&self, process: ObjectId) -> Result<Who, Refusal> {
        let pid = number(process, kAudioProcessPropertyPID)?;
        // SAFETY: a CFString (`AudioHardware.h`).
        #[allow(unsafe_code)]
        let bundle_id = unsafe { text(process, kAudioProcessPropertyBundleID) }?;
        Ok(Who {
            pid,
            ours: is_ours(pid, bundle_id.as_deref()),
            bundle_id,
        })
    }

    fn uses(&self, process: ObjectId) -> Result<Use, Refusal> {
        Ok(Use {
            microphone: number(process, kAudioProcessPropertyIsRunningInput)? != 0,
            sound: number(process, kAudioProcessPropertyIsRunningOutput)? != 0,
        })
    }

    fn listen_to_list(&self, tell: Tell) -> Result<Listener, Refusal> {
        Listener::add(
            SYSTEM,
            &[
                kAudioHardwarePropertyProcessObjectList,
                kAudioHardwarePropertyServiceRestarted,
            ],
            &self.queue,
            move |changed| {
                let restarted = changed
                    .iter()
                    .any(|a| a.mSelector == kAudioHardwarePropertyServiceRestarted);
                tell(if restarted {
                    Notice::Restarted
                } else {
                    Notice::List
                });
            },
        )
    }

    fn listen_to(&self, process: ObjectId, tell: Tell) -> Result<Listener, Refusal> {
        Listener::add(
            process,
            &[kAudioProcessPropertyDevices, kAudioProcessPropertyIsRunning],
            &self.queue,
            move |_| tell(Notice::Process(process)),
        )
    }
}

type Block = RcBlock<dyn Fn(u32, NonNull<AudioObjectPropertyAddress>)>;

/// Some properties of one object, listened to until this is dropped.
///
/// Core Audio and the queue each keep the block alive while they may call it, and the block owns
/// all it uses. So one that comes late, during or after the removal, touches nothing freed.
pub struct Listener {
    object: ObjectId,
    selectors: &'static [AudioObjectPropertySelector],
    queue: DispatchRetained<DispatchQueue>,
    block: Block,
}

// SAFETY: the queue may be used from any thread, a block's count is atomic, and all the block
// holds is what `add` was given to call, which is `Send` and `Sync`.
#[allow(unsafe_code)]
unsafe impl Send for Listener {}

impl std::fmt::Debug for Listener {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Listener")
            .field("object", &self.object)
            .finish_non_exhaustive()
    }
}

impl Listener {
    /// `changed` is called on `queue` with the properties that changed.
    pub(crate) fn add(
        object: ObjectId,
        selectors: &'static [AudioObjectPropertySelector],
        queue: &DispatchRetained<DispatchQueue>,
        changed: impl Fn(&[AudioObjectPropertyAddress]) + Send + Sync + 'static,
    ) -> Result<Self, Refusal> {
        let block: Block = RcBlock::new(
            move |count: u32, addresses: NonNull<AudioObjectPropertyAddress>| {
                // SAFETY: Core Audio gives `count` addresses, valid during the call.
                #[allow(unsafe_code)]
                let addresses =
                    unsafe { std::slice::from_raw_parts(addresses.as_ptr(), count as usize) };
                changed(addresses);
            },
        );
        // Made first, so that if the second property is refused the first is let go.
        let listener = Listener {
            object,
            selectors,
            queue: queue.clone(),
            block,
        };
        for &selector in selectors {
            let mut address = listener.address(selector);
            // SAFETY: the address is valid for the call; the block takes what Core Audio gives
            // and may run on any thread.
            #[allow(unsafe_code)]
            answer(unsafe {
                AudioObjectAddPropertyListenerBlock(
                    object,
                    NonNull::from(&mut address),
                    Some(&listener.queue),
                    RcBlock::as_ptr(&listener.block),
                )
            })?;
        }
        Ok(listener)
    }

    /// Any scope: a process has one list of devices for its microphone and one for its sound.
    fn address(&self, selector: AudioObjectPropertySelector) -> AudioObjectPropertyAddress {
        address(selector, kAudioObjectPropertyScopeWildcard)
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        for &selector in self.selectors {
            let mut address = self.address(selector);
            // SAFETY: the same address, queue and block as when it was added. For a process that
            // has gone Core Audio answers with an error, and there is nothing to do.
            #[allow(unsafe_code)]
            let _ = unsafe {
                AudioObjectRemovePropertyListenerBlock(
                    self.object,
                    NonNull::from(&mut address),
                    Some(&self.queue),
                    RcBlock::as_ptr(&self.block),
                )
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use hyperme_core::call_sense::{CallSense, Reading};

    use super::*;

    /// AC-10, R-10: this process and every copy of HyperMe with a bundle are ours, and an app
    /// whose id only begins alike is not.
    #[test]
    fn every_copy_of_hyperme_is_ours() {
        assert!(is_ours(std::process::id(), None));
        assert!(is_ours(0, Some("org.hyperme.HyperMe")));
        assert!(is_ours(0, Some("org.hyperme.HyperMe.helper")));
        assert!(!is_ours(0, Some("org.hyperme.HyperMeeting")));
        assert!(!is_ours(0, None));
    }

    /// AC-10, by hand: reads this Mac's processes, with no stream and no permission. It prints
    /// counts and times, never a name.
    #[tokio::test]
    #[ignore = "reads the real processes of the Mac it runs on"]
    async fn this_mac_can_be_read() {
        let mac = MacProcesses {
            queue: DispatchQueue::new("org.hyperme.call-sense.test", None),
        };
        let ids = mac.list().expect("the list");
        let whos: Vec<_> = ids.iter().map(|&id| mac.who(id)).collect();
        let uses: Vec<_> = ids.iter().map(|&id| mac.uses(id)).collect();
        let refusals: Vec<Refusal> = whos
            .iter()
            .filter_map(|w| w.as_ref().err())
            .chain(uses.iter().filter_map(|u| u.as_ref().err()))
            .copied()
            .collect();
        println!(
            "{} processes, {} with no bundle id, {} ours; refused: {refusals:?}",
            ids.len(),
            whos.iter()
                .flatten()
                .filter(|w| w.bundle_id.is_none())
                .count(),
            whos.iter().flatten().filter(|w| w.ours).count(),
        );
        assert!(
            whos.iter()
                .flatten()
                .any(|w| w.pid == std::process::id() && w.ours),
            "we are on the list ourselves"
        );
        assert_eq!(mac.uses(ObjectId::MAX), Err(Refusal::Gone));

        let start = std::time::Instant::now();
        for _ in 0..100 {
            for id in mac.list().expect("the list") {
                let _ = mac.uses(id);
            }
        }
        println!("one reading: {:?}", start.elapsed() / 100);

        let sense = MacCallSense::of_this_mac();
        let start = std::time::Instant::now();
        let mut readings = sense.subscribe();
        let first = readings.wait_for(|r| matches!(**r, Reading::Apps(_)));
        tokio::time::timeout(Duration::from_secs(5), first)
            .await
            .expect("a first reading")
            .expect("the sensor runs");
        println!("first reading after {:?}", start.elapsed());
        drop(sense);
        let end = async { while readings.changed().await.is_ok() {} };
        tokio::time::timeout(Duration::from_secs(5), end)
            .await
            .expect("it ends");
        assert!(matches!(**readings.borrow(), Reading::Unreadable { .. }));
    }
}
