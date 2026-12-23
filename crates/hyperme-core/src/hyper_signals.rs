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
    /// HyperMe starts in front of someone.
    fn default() -> Self {
        Self {
            mac: true,
            unlocked: true,
            displays: true,
        }
    }
}

impl Awake {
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
            PresenceEvent::Unlocked => *self = Self::default(),
            PresenceEvent::DisplaysOff => self.displays = false,
            PresenceEvent::DisplaysOn => self.displays = true,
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
        let mut awake = Awake::default();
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

    /// Without a lock screen, a sleep ends when both the Mac and the displays are back, in either order.
    #[test]
    fn a_sleep_without_a_lock() {
        for back in [[Woke, DisplaysOn], [DisplaysOn, Woke]] {
            assert_eq!(
                told(&[DisplaysOff, Asleep, back[0], back[1]]),
                [Some(false), None, None, Some(true)]
            );
        }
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
