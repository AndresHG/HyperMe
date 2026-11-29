//! #117: the battery half of R-33a, proved by AC-19 (`specs/92-daily-tasks/spec.md`): "While the Mac runs on
//! battery under 20% or in Low Power Mode, the scheduler shall skip 'every n minutes' jobs". The
//! rule and the change detection run on a fake power source, so no test needs a battery.

use hyperme_core::scheduler::PresenceEvent;
use hyperme_platform::power::{Battery, PowerSource, PowerWatch, is_low};

#[derive(Debug, Clone, Copy, Default)]
struct Fake {
    low_power_mode: bool,
    battery: Option<Battery>,
}

impl PowerSource for Fake {
    fn low_power_mode(&self) -> bool {
        self.low_power_mode
    }

    fn battery(&self) -> Option<Battery> {
        self.battery
    }
}

fn on_battery(percent: u8) -> Fake {
    Fake {
        low_power_mode: false,
        battery: Some(Battery {
            percent,
            on_battery: true,
        }),
    }
}

/// AC-19 (R-33a): on battery under 20% counts as low power.
#[test]
fn on_battery_under_twenty_percent_is_low() {
    assert!(is_low(&on_battery(19)));
    assert!(is_low(&on_battery(0)));
}

/// AC-19 (R-33a): "under 20%", so 20% itself is not low.
#[test]
fn twenty_percent_and_above_is_not_low() {
    assert!(!is_low(&on_battery(20)));
    assert!(!is_low(&on_battery(100)));
}

/// AC-19 (R-33a): "runs on battery". Plugged in at 5% the Mac is charging, so jobs run.
#[test]
fn a_low_battery_on_the_charger_is_not_low() {
    let plugged = Fake {
        low_power_mode: false,
        battery: Some(Battery {
            percent: 5,
            on_battery: false,
        }),
    };
    assert!(!is_low(&plugged));
}

/// AC-19 (R-33a): Low Power Mode alone is low, with or without a battery.
#[test]
fn low_power_mode_is_low() {
    let mut desktop = Fake {
        low_power_mode: true,
        battery: None,
    };
    assert!(is_low(&desktop));
    desktop.low_power_mode = false;
    assert!(!is_low(&desktop), "a Mac with no battery is never low");
}

/// AC-19: the scheduler starts with power not low, so a launch at 15% sends one event and a launch
/// at 80% sends none.
#[test]
fn the_watch_reports_low_power_at_launch() {
    assert_eq!(
        PowerWatch::new(on_battery(15)).check(),
        Some(PresenceEvent::PowerChanged { low: true })
    );
    assert_eq!(PowerWatch::new(on_battery(80)).check(), None);
}

/// AC-19: IOKit's notification fires on every percent while discharging; the watch sends an event
/// only when the answer changes, so the scheduler is not woken for nothing (R-33).
#[test]
fn the_watch_sends_only_changes() {
    let mut watch = PowerWatch::new(on_battery(22));
    assert_eq!(watch.check(), None);
    watch.source_mut().battery = on_battery(21).battery;
    assert_eq!(watch.check(), None);
    watch.source_mut().battery = on_battery(19).battery;
    assert_eq!(
        watch.check(),
        Some(PresenceEvent::PowerChanged { low: true })
    );
    watch.source_mut().battery = on_battery(18).battery;
    assert_eq!(watch.check(), None);
    watch.source_mut().battery = Some(Battery {
        percent: 18,
        on_battery: false,
    });
    assert_eq!(
        watch.check(),
        Some(PresenceEvent::PowerChanged { low: false })
    );
}
