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

/// The lid's state (#645, #723 AC-1). A closed lid's microphone hears nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lid {
    /// No lid on this hardware (Mac mini, iMac), or no lid read on this system.
    None,
    Open,
    Closed,
    /// The system could not say: counted as closed, so the headset is used, late but never
    /// silent.
    Unknown,
}

impl Lid {
    /// Whether the Mac's own microphone may hear nothing: closed or unknown.
    pub fn closed(self) -> bool {
        matches!(self, Lid::Closed | Lid::Unknown)
    }
}

/// What the registry holds for `AppleClamshellState` on `IOPMrootDomain`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LidProperty {
    /// Not in the root domain's properties: no lid, as Apple's IOKit/pwr_mgt/IOPM.h says.
    Absent,
    Boolean(bool),
    /// Present, but empty or not a boolean.
    Other,
    /// The root domain or its properties could not be read.
    Unreadable,
}

/// The lid's state from what the registry holds (#723 AC-1): only a property that is really
/// absent means no lid; one that is present but empty is unknown, not "no lid".
pub fn lid_from(property: LidProperty) -> Lid {
    match property {
        LidProperty::Absent => Lid::None,
        LidProperty::Boolean(true) => Lid::Closed,
        LidProperty::Boolean(false) => Lid::Open,
        LidProperty::Other | LidProperty::Unreadable => Lid::Unknown,
    }
}

/// The lid's state now: one IOKit registry read (about 12 µs on an M-series Mac, #645), and a
/// second only when the property is not found, to tell "absent" from a failed read.
#[cfg(target_os = "macos")]
pub fn lid() -> Lid {
    lid_from(mac::clamshell())
}

/// No lid read here yet (#645 is Mac first): the built-in input counts as usable.
#[cfg(not(target_os = "macos"))]
pub fn lid() -> Lid {
    Lid::None
}

/// Keeps the Mac from going to sleep by itself while it lives. The user can still close the lid or
/// lock it. `pmset -g assertions` lists it. On other systems it does nothing yet.
///
/// IOKit's assertion, and not the activity of `NSProcessInfo` that Hyper's animations use: this is
/// a number, which any thread may let go, and the meetings' recorder's thread holds one.
#[derive(Debug)]
pub struct KeepAwake {
    #[cfg(target_os = "macos")]
    assertion: Option<u32>,
}

impl KeepAwake {
    /// For a deep task (spec 507, R-36): the screen may still turn off. `reason` is what the system
    /// shows for it. A Mac that says no only may sleep.
    #[cfg(target_os = "macos")]
    pub fn hold(reason: &'static str) -> KeepAwake {
        KeepAwake {
            assertion: mac::keep_awake("PreventUserIdleSystemSleep", reason),
        }
    }

    #[cfg(not(target_os = "macos"))]
    pub fn hold(_reason: &'static str) -> KeepAwake {
        KeepAwake {}
    }

    /// For a meeting (spec 1293, R-17): the screen stays on too. `None` when macOS refuses it.
    #[cfg(target_os = "macos")]
    pub fn take() -> Option<Self> {
        // `kIOPMAssertPreventUserIdleDisplaySleep` of IOPMLib.h, which the bindings leave out.
        let kind = "PreventUserIdleDisplaySleep";
        let assertion = mac::keep_awake(kind, "HyperMe is recording a meeting");
        if assertion.is_none() {
            tracing::warn!("macOS did not let HyperMe keep the Mac awake");
        }
        assertion.map(|id| KeepAwake {
            assertion: Some(id),
        })
    }
}

#[cfg(target_os = "macos")]
impl Drop for KeepAwake {
    fn drop(&mut self) {
        if let Some(id) = self.assertion.take() {
            objc2_io_kit::IOPMAssertionRelease(id);
        }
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

    use super::{Battery, LidProperty};

    /// Asks for the assertion `kind`, such as that the Mac not sleep by itself. The number to let go of
    /// it with; `None` when macOS refuses.
    #[allow(unsafe_code)]
    pub(super) fn keep_awake(kind: &str, why: &str) -> Option<u32> {
        use objc2_io_kit::{IOPMAssertionCreateWithName, kIOPMAssertionLevelOn};
        let kind = CFString::from_str(kind);
        let mut id = 0;
        // SAFETY: both strings live until the call returns, and `id` is a valid place to write to.
        let status = unsafe {
            IOPMAssertionCreateWithName(
                Some(&kind),
                kIOPMAssertionLevelOn,
                Some(&CFString::from_str(why)),
                &mut id,
            )
        };
        (status == 0).then_some(id)
    }

    /// `AppleClamshellState` on `IOPMrootDomain`, which Apple's public header
    /// IOKit/pwr_mgt/IOPM.h documents as a boolean, true when the clamshell is closed and not
    /// present on hardware without one. `IORegistryEntryCreateCFProperty` gives nothing both
    /// when the key is absent and when the read fails, so on nothing the whole property table
    /// is read to tell the two apart (#723 AC-1).
    #[allow(unsafe_code)]
    pub(super) fn clamshell() -> LidProperty {
        use objc2_core_foundation::{CFMutableDictionary, CFRetained};
        use objc2_io_kit::{
            IOObjectRelease, IORegistryEntryCreateCFProperties, IORegistryEntryCreateCFProperty,
            IOServiceGetMatchingService, IOServiceMatching, kAppleClamshellStateKey,
        };
        // SAFETY: the name is a valid C string; the dictionary IOKit returns is ours.
        let Some(matching) = (unsafe { IOServiceMatching(c"IOPMrootDomain".as_ptr()) }) else {
            return LidProperty::Unreadable;
        };
        // SAFETY: a mutable dictionary is a dictionary.
        let matching = unsafe { CFRetained::cast_unchecked::<CFDictionary>(matching) };
        // SAFETY: 0 is MACH_PORT_NULL, the default main port (IOKitLib.h); the call consumes
        // the matching dictionary and returns a service we release below.
        let root = unsafe { IOServiceGetMatchingService(0, Some(matching)) };
        if root == 0 {
            return LidProperty::Unreadable;
        }
        let Ok(name) = kAppleClamshellStateKey.to_str() else {
            IOObjectRelease(root);
            return LidProperty::Unreadable;
        };
        let key = CFString::from_str(name);
        // SAFETY: `root` is a live registry entry until it is released below; the key is a
        // live CFString; a null allocator is the default one; no options are defined.
        let value = unsafe { IORegistryEntryCreateCFProperty(root, Some(&key), None, 0) };
        let property = match value {
            Some(value) => match value.downcast_ref::<CFBoolean>() {
                Some(b) => LidProperty::Boolean(b.as_bool()),
                None => LidProperty::Other,
            },
            None => {
                let mut table: *mut CFMutableDictionary = std::ptr::null_mut();
                // SAFETY: `root` is live; `table` is a valid out pointer, and a non-null table
                // is ours to release, which `CFRetained::from_raw` does on drop.
                let status =
                    unsafe { IORegistryEntryCreateCFProperties(root, &mut table, None, 0) };
                match std::ptr::NonNull::new(table) {
                    Some(table) if status == 0 => {
                        // SAFETY: a non-null table from a create call is retained once.
                        let table = unsafe { CFRetained::from_raw(table) };
                        // SAFETY: registry property tables have CFString keys.
                        let table: &CFDictionary<CFString, CFType> =
                            unsafe { table.cast_unchecked() };
                        if table.contains_key(&key) {
                            LidProperty::Other
                        } else {
                            LidProperty::Absent
                        }
                    }
                    _ => LidProperty::Unreadable,
                }
            }
        };
        IOObjectRelease(root);
        property
    }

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

#[cfg(test)]
mod lid_tests {
    use super::*;

    /// #723 AC-1: only an absent property means no lid. Present but empty, not a boolean, or a
    /// registry that cannot be read is unknown, and unknown counts as closed (the headset, late
    /// but never silent); true and false are the lid itself.
    #[test]
    fn an_empty_lid_property_is_unknown_not_no_lid() {
        assert_eq!(lid_from(LidProperty::Absent), Lid::None);
        assert_eq!(lid_from(LidProperty::Boolean(true)), Lid::Closed);
        assert_eq!(lid_from(LidProperty::Boolean(false)), Lid::Open);
        assert_eq!(lid_from(LidProperty::Other), Lid::Unknown);
        assert_eq!(lid_from(LidProperty::Unreadable), Lid::Unknown);
        let closed: Vec<bool> = [Lid::None, Lid::Open, Lid::Closed, Lid::Unknown]
            .map(Lid::closed)
            .to_vec();
        assert_eq!(closed, vec![false, false, true, true]);
    }

    /// #645 AC-3: the lid's state is what `ioreg` shows for `AppleClamshellState` on the root
    /// domain; a Mac without a lid (no such property) has none. Reads the registry only.
    #[cfg(target_os = "macos")]
    #[test]
    fn the_lid_state_matches_ioreg() {
        let out = std::process::Command::new("ioreg")
            .args(["-r", "-k", "AppleClamshellState", "-d", "1"])
            .output()
            .expect("ioreg runs");
        let out = String::from_utf8_lossy(&out.stdout);
        let expected = if out.contains("\"AppleClamshellState\" = Yes") {
            Lid::Closed
        } else if out.contains("\"AppleClamshellState\" = No") {
            Lid::Open
        } else {
            Lid::None
        };
        assert_eq!(lid(), expected, "{out}");
    }
}
