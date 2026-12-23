//! Mutes the Mac's sound while the user dictates (#221, AC-7), through Core Audio's public
//! mute property on the default output device. Nothing is paused, so nothing can start playing
//! by mistake, and it works for every app. The device and channels muted are remembered, so the
//! unmute gives back exactly what was taken, even if the default output changed meanwhile.
//! For the dictation's trace it also reads the output's kind and sample rate (#1075), never its
//! name.

use std::ffi::c_void;
use std::ptr::NonNull;

use hyperme_core::microphones::{OutputInfo, OutputMute};
use objc2_core_audio::{
    AudioObjectGetPropertyData, AudioObjectHasProperty, AudioObjectID,
    AudioObjectIsPropertySettable, AudioObjectPropertyAddress, AudioObjectSetPropertyData,
    kAudioDevicePropertyDeviceIsRunningSomewhere, kAudioDevicePropertyMute,
    kAudioDevicePropertyNominalSampleRate, kAudioDevicePropertyTransportType,
    kAudioDeviceTransportTypeAggregate, kAudioDeviceTransportTypeAirPlay,
    kAudioDeviceTransportTypeBluetooth, kAudioDeviceTransportTypeBluetoothLE,
    kAudioDeviceTransportTypeBuiltIn, kAudioDeviceTransportTypeDisplayPort,
    kAudioDeviceTransportTypeHDMI, kAudioDeviceTransportTypeThunderbolt,
    kAudioDeviceTransportTypeUSB, kAudioDeviceTransportTypeVirtual,
    kAudioHardwarePropertyDefaultOutputDevice, kAudioObjectPropertyElementMain,
    kAudioObjectPropertyScopeGlobal, kAudioObjectPropertyScopeOutput, kAudioObjectSystemObject,
};

/// Devices without a mute on the main element may have one on each channel. Channels past two
/// are rare on an output a person listens to.
const CHANNELS: [u32; 2] = [1, 2];

/// The default output's mute, given back after each dictation.
#[derive(Debug, Default)]
pub struct SystemOutputMute {
    /// The device and elements the last `mute` switched on.
    taken: Option<(AudioObjectID, Vec<u32>)>,
    /// The device the last `mute` looked at, for [`OutputMute::info`].
    looked_at: Option<AudioObjectID>,
}

/// The name a trace keeps for a Core Audio transport type (#1075).
fn kind_name(transport: u32) -> &'static str {
    #[allow(non_upper_case_globals)]
    match transport {
        kAudioDeviceTransportTypeBuiltIn => "built_in",
        kAudioDeviceTransportTypeBluetooth | kAudioDeviceTransportTypeBluetoothLE => "bluetooth",
        kAudioDeviceTransportTypeUSB => "usb",
        kAudioDeviceTransportTypeHDMI => "hdmi",
        kAudioDeviceTransportTypeDisplayPort => "displayport",
        kAudioDeviceTransportTypeThunderbolt => "thunderbolt",
        kAudioDeviceTransportTypeAirPlay => "airplay",
        kAudioDeviceTransportTypeVirtual => "virtual",
        kAudioDeviceTransportTypeAggregate => "aggregate",
        _ => "other",
    }
}

/// A global property of `device` read as `T`, or `None` when the read fails.
#[allow(unsafe_code)]
fn global<T: Default>(device: AudioObjectID, selector: u32) -> Option<T> {
    let mut address = address(
        selector,
        kAudioObjectPropertyScopeGlobal,
        kAudioObjectPropertyElementMain,
    );
    let mut value = T::default();
    let mut size = size_of::<T>() as u32;
    // SAFETY: the address, size and output buffer are valid for the call, and the buffer is
    // the size given.
    let status = unsafe {
        AudioObjectGetPropertyData(
            device,
            NonNull::from(&mut address),
            0,
            std::ptr::null(),
            NonNull::from(&mut size),
            NonNull::from(&mut value).cast::<c_void>(),
        )
    };
    (status == 0 && size == size_of::<T>() as u32).then_some(value)
}

fn info_of(device: AudioObjectID) -> OutputInfo {
    OutputInfo {
        kind: global::<u32>(device, kAudioDevicePropertyTransportType).map(kind_name),
        rate_hz: global::<f64>(device, kAudioDevicePropertyNominalSampleRate)
            .filter(|r| r.is_finite() && *r > 0.0)
            .map(|r| r.round() as u64),
    }
}

fn address(selector: u32, scope: u32, element: u32) -> AudioObjectPropertyAddress {
    AudioObjectPropertyAddress {
        mSelector: selector,
        mScope: scope,
        mElement: element,
    }
}

#[allow(unsafe_code)]
fn default_output() -> Option<AudioObjectID> {
    let mut address = address(
        kAudioHardwarePropertyDefaultOutputDevice,
        kAudioObjectPropertyScopeGlobal,
        kAudioObjectPropertyElementMain,
    );
    let mut device: AudioObjectID = 0;
    let mut size = size_of::<AudioObjectID>() as u32;
    // SAFETY: the address, size and output buffer are valid for the call, and the buffer is
    // the size given.
    let status = unsafe {
        AudioObjectGetPropertyData(
            kAudioObjectSystemObject as AudioObjectID,
            NonNull::from(&mut address),
            0,
            std::ptr::null(),
            NonNull::from(&mut size),
            NonNull::from(&mut device).cast::<c_void>(),
        )
    };
    (status == 0 && device != 0).then_some(device)
}

/// The mute switch of `device` on `element`, if it has one that can be set.
#[allow(unsafe_code)]
fn settable(device: AudioObjectID, element: u32) -> bool {
    let mut address = address(
        kAudioDevicePropertyMute,
        kAudioObjectPropertyScopeOutput,
        element,
    );
    // SAFETY: the address is valid for the calls and the out flag is a valid u8.
    unsafe {
        if !AudioObjectHasProperty(device, NonNull::from(&mut address)) {
            return false;
        }
        let mut can: u8 = 0;
        AudioObjectIsPropertySettable(device, NonNull::from(&mut address), NonNull::from(&mut can))
            == 0
            && can != 0
    }
}

#[allow(unsafe_code)]
fn muted(device: AudioObjectID, element: u32) -> Option<bool> {
    let mut address = address(
        kAudioDevicePropertyMute,
        kAudioObjectPropertyScopeOutput,
        element,
    );
    let mut value: u32 = 0;
    let mut size = size_of::<u32>() as u32;
    // SAFETY: as in `default_output`.
    let status = unsafe {
        AudioObjectGetPropertyData(
            device,
            NonNull::from(&mut address),
            0,
            std::ptr::null(),
            NonNull::from(&mut size),
            NonNull::from(&mut value).cast::<c_void>(),
        )
    };
    (status == 0).then_some(value != 0)
}

#[allow(unsafe_code)]
fn set_muted(device: AudioObjectID, element: u32, on: bool) -> bool {
    let mut address = address(
        kAudioDevicePropertyMute,
        kAudioObjectPropertyScopeOutput,
        element,
    );
    let mut value = u32::from(on);
    // SAFETY: the address and the u32 value are valid for the call and the size is the value's.
    let status = unsafe {
        AudioObjectSetPropertyData(
            device,
            NonNull::from(&mut address),
            0,
            std::ptr::null(),
            size_of::<u32>() as u32,
            NonNull::from(&mut value).cast::<c_void>(),
        )
    };
    status == 0
}

impl OutputMute for SystemOutputMute {
    fn mute(&mut self) -> bool {
        self.looked_at = default_output();
        let Some(device) = self.looked_at else {
            return false;
        };
        // Only the switches that are off now: one the user had on stays theirs.
        let elements = if settable(device, kAudioObjectPropertyElementMain) {
            vec![kAudioObjectPropertyElementMain]
        } else {
            CHANNELS
                .into_iter()
                .filter(|&e| settable(device, e))
                .collect()
        };
        let taken: Vec<u32> = elements
            .into_iter()
            .filter(|&e| muted(device, e) == Some(false))
            .filter(|&e| set_muted(device, e, true))
            .collect();
        if taken.is_empty() {
            // Already muted, or a device without a mute switch (some HDMI and USB outputs).
            return false;
        }
        self.taken = Some((device, taken));
        true
    }

    fn unmute(&mut self) -> bool {
        let Some((device, elements)) = self.taken.take() else {
            return true;
        };
        // A device unplugged meanwhile fails here; the trace says so (#1075). Every switch is
        // tried, even after one fails.
        let failed = elements
            .into_iter()
            .filter(|&element| !set_muted(device, element, false))
            .count();
        failed == 0
    }

    /// Any app that keeps the output running counts as playing, a paused video's player for a
    /// while too, and so does HyperMe's own microphone on a device that is both (some USB
    /// headsets): then the sound is not played, which is the safe side (#1233 AC-6).
    fn playing(&self) -> bool {
        self.taken.as_ref().is_some_and(|(device, _)| {
            global::<u32>(*device, kAudioDevicePropertyDeviceIsRunningSomewhere) != Some(0)
        })
    }

    fn info(&self) -> OutputInfo {
        self.looked_at
            .or_else(default_output)
            .map(info_of)
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// #1075: the trace names how the output is connected, from Core Audio's transport type.
    #[test]
    fn transport_types_have_short_names() {
        assert_eq!(kind_name(kAudioDeviceTransportTypeBluetooth), "bluetooth");
        assert_eq!(kind_name(kAudioDeviceTransportTypeBluetoothLE), "bluetooth");
        assert_eq!(kind_name(kAudioDeviceTransportTypeBuiltIn), "built_in");
        assert_eq!(kind_name(kAudioDeviceTransportTypeVirtual), "virtual");
        assert_eq!(kind_name(0), "other");
    }

    /// #1233 AC-6: with nothing muted there is nothing to give back for the sound, and an output
    /// that cannot be read (a headset unplugged meanwhile) counts as playing, so it stays muted.
    #[test]
    fn an_output_that_cannot_be_read_counts_as_playing() {
        let mut output = SystemOutputMute::default();
        assert!(!output.playing());
        output.taken = Some((AudioObjectID::MAX, vec![]));
        assert!(output.playing());
    }
}
