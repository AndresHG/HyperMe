//! What Hyper must know about the Mac before it moves (specs/1276-hyper-moves, section 5, "What
//! Rust must learn for it"). Pure: presence events in, and what to tell the bubble out, only when
//! it changes.

use crate::scheduler::PresenceEvent;

/// Whether anybody could see Hyper: the Mac is awake, unlocked and its displays are on (R-4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Awake {
    mac: bool,
    unlocked: bool,
    displays: bool,
}

impl Default for Awake {
    fn default() -> Self {
        Self::new()
    }
}

impl Awake {
    /// Somebody is at the Mac: all three hold.
    pub const fn new() -> Self {
        Self {
            mac: true,
            unlocked: true,
            displays: true,
        }
    }

    pub fn on(self) -> bool {
        self.mac && self.unlocked && self.displays
    }

    /// Takes an event. The new answer if it changed.
    pub fn event(&mut self, event: PresenceEvent) -> Option<bool> {
        let was = self.on();
        match event {
            PresenceEvent::Asleep => self.mac = false,
            PresenceEvent::Woke => self.mac = true,
            PresenceEvent::Locked => self.unlocked = false,
            // Someone is at the Mac, so all three hold: a wake that never came cannot leave Hyper
            // still for good.
            PresenceEvent::Unlocked => *self = Self::new(),
            PresenceEvent::DisplaysOff => self.displays = false,
            // A lit display is an awake Mac, for the same reason. Not the other way round: a Mac can
            // wake with its displays dark.
            PresenceEvent::DisplaysOn => {
                self.mac = true;
                self.displays = true;
            }
            PresenceEvent::Launched
            | PresenceEvent::ClockChanged
            | PresenceEvent::ZoneChanged
            | PresenceEvent::PowerChanged { .. } => {}
        }
        (self.on() != was).then(|| self.on())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use PresenceEvent::*;

    /// What each event tells the bubble.
    fn told(events: &[PresenceEvent]) -> Vec<Option<bool>> {
        let mut awake = Awake::new();
        events.iter().map(|e| awake.event(*e)).collect()
    }

    /// AC-12: a lock stops Hyper and an unlock starts it again.
    #[test]
    fn a_lock_and_an_unlock() {
        assert_eq!(
            told(&[Launched, Locked, Unlocked]),
            [None, Some(false), Some(true)]
        );
    }

    /// AC-12: a wake while the screen is still locked is not awake, and neither are its displays.
    #[test]
    fn a_wake_while_locked_is_not_awake() {
        assert_eq!(
            told(&[Locked, DisplaysOff, Asleep, Woke, DisplaysOn, Unlocked]),
            [Some(false), None, None, None, None, Some(true)]
        );
    }

    /// AC-12: the displays go off and on with the Mac awake and unlocked.
    #[test]
    fn the_displays_alone() {
        assert_eq!(told(&[DisplaysOff, DisplaysOn]), [Some(false), Some(true)]);
    }

    /// Without a lock screen, a sleep ends when the displays are back, also when the wake comes late or
    /// never; a wake with the displays dark is not enough.
    #[test]
    fn a_sleep_without_a_lock() {
        assert_eq!(
            told(&[DisplaysOff, Asleep, Woke, DisplaysOn]),
            [Some(false), None, None, Some(true)]
        );
        assert_eq!(
            told(&[DisplaysOff, Asleep, DisplaysOn, Woke]),
            [Some(false), None, Some(true), None]
        );
    }

    /// An unlock says it all, also when the wake before it never came.
    #[test]
    fn an_unlock_makes_up_for_a_lost_wake() {
        assert_eq!(
            told(&[Asleep, DisplaysOff, Locked, Unlocked]),
            [Some(false), None, None, Some(true)]
        );
    }
}
