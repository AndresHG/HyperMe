//! Whether power is low for the scheduler (specs/92-daily-tasks, R-33a, #117): "While the Mac
//! runs on battery under 20% or in Low Power Mode, the scheduler shall skip 'every n minutes'
//! jobs". The rule and its change detection are plain code over a [`PowerSource`], so tests run
//! on a fake; the macOS source reads IOKit's power sources (`IOPowerSources.h`), and
//! `presence.rs` reads it only when IOKit or the system says something changed, never on a
//! timer.

use hyperme_core::scheduler::PresenceEvent;

/// Under this charge, on battery, power is low (R-33a).
pub const LOW_BATTERY_PERCENT: u8 = 20;

/// The internal battery's state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Battery {
    /// Charge, 0 to 100.
    pub percent: u8,
    /// The Mac draws from the battery, not from a charger.
    pub on_battery: bool,
}

/// What the platform knows about power.
pub trait PowerSource {
    fn low_power_mode(&self) -> bool;
    /// `None` on a Mac with no battery, or when the system cannot tell.
    fn battery(&self) -> Option<Battery>;
}

/// R-33a: Low Power Mode, or on battery under 20%.
pub fn is_low(source: &impl PowerSource) -> bool {
    source.low_power_mode()
        || source
            .battery()
            .is_some_and(|b| b.on_battery && b.percent < LOW_BATTERY_PERCENT)
}

/// Turns power readings into `PowerChanged` events, one per change. IOKit notifies on every
/// percent while discharging; only a change of the answer reaches the scheduler.
#[derive(Debug)]
pub struct PowerWatch<S> {
    source: S,
    /// What the scheduler last heard. It starts with power not low.
    low: bool,
}

impl<S: PowerSource> PowerWatch<S> {
    pub fn new(source: S) -> Self {
        PowerWatch { source, low: false }
    }

    /// Reads the source; the event if the answer changed since the last one.
    pub fn check(&mut self) -> Option<PresenceEvent> {
        let low = is_low(&self.source);
        if low == self.low {
            return None;
        }
        self.low = low;
        Some(PresenceEvent::PowerChanged { low })
    }

    pub fn source_mut(&mut self) -> &mut S {
        &mut self.source
    }
}

/// The Mac's power: Low Power Mode from `NSProcessInfo`, the battery from IOKit.
#[cfg(target_os = "macos")]
#[derive(Debug, Clone, Copy, Default)]
pub struct MacPower;

#[cfg(target_os = "macos")]
impl PowerSource for MacPower {
    fn low_power_mode(&self) -> bool {
        objc2_foundation::NSProcessInfo::processInfo().isLowPowerModeEnabled()
    }

    fn battery(&self) -> Option<Battery> {
        mac::internal_battery()
    }
}

#[cfg(target_os = "macos")]
mod mac {
    use objc2_core_foundation::{CFArray, CFBoolean, CFDictionary, CFNumber, CFString, CFType};
    use objc2_io_kit::{
        IOPSCopyPowerSourcesInfo, IOPSCopyPowerSourcesList, IOPSGetPowerSourceDescription,
        kIOPSACPowerValue, kIOPSCurrentCapacityKey, kIOPSInternalBatteryType, kIOPSIsPresentKey,
        kIOPSMaxCapacityKey, kIOPSPowerSourceStateKey, kIOPSTypeKey,
    };

    use super::Battery;

    /// The first internal battery that is present, from the snapshot `IOPSCopyPowerSourcesInfo`
    /// returns. Keys and values are IOPSKeys.h's; the charge is current over max capacity.
    pub(super) fn internal_battery() -> Option<Battery> {
        let info = IOPSCopyPowerSourcesInfo()?;
        // SAFETY: `info` is the snapshot the list and descriptions are read from.
        #[allow(unsafe_code)]
        let list = unsafe { IOPSCopyPowerSourcesList(Some(&info)) }?;
        // SAFETY: the list holds power source handles, which are CF objects.
        #[allow(unsafe_code)]
        let list: &CFArray<CFType> = unsafe { list.cast_unchecked() };
        (0..list.len()).find_map(|i| {
            let source = list.get(i)?;
            // SAFETY: `source` is a member of the list read from this same snapshot.
            #[allow(unsafe_code)]
            let description = unsafe { IOPSGetPowerSourceDescription(Some(&info), Some(&source)) }?;
            read_battery(&description)
        })
    }

    fn read_battery(description: &CFDictionary) -> Option<Battery> {
        let get = |key: &std::ffi::CStr| -> Option<objc2_core_foundation::CFRetained<CFType>> {
            let key = CFString::from_str(key.to_str().ok()?);
            // SAFETY: power source descriptions have CFString keys and CFType values.
            #[allow(unsafe_code)]
            let dict: &CFDictionary<CFString, CFType> = unsafe { description.cast_unchecked() };
            dict.get(&key)
        };
        let text = |key| get(key)?.downcast::<CFString>().ok().map(|s| s.to_string());
        let number = |key| get(key)?.downcast::<CFNumber>().ok()?.as_i64();

        if text(kIOPSTypeKey)?.as_str() != kIOPSInternalBatteryType.to_str().ok()? {
            return None;
        }
        let present = get(kIOPSIsPresentKey)
            .and_then(|v| v.downcast::<CFBoolean>().ok())
            .is_none_or(|b| b.as_bool());
        if !present {
            return None;
        }
        let current = number(kIOPSCurrentCapacityKey)?;
        let max = number(kIOPSMaxCapacityKey)?.max(1);
        let percent = (current.clamp(0, max) * 100 / max) as u8;
        let on_battery =
            text(kIOPSPowerSourceStateKey)?.as_str() != kIOPSACPowerValue.to_str().ok()?;
        Some(Battery {
            percent,
            on_battery,
        })
    }
}
