//! What Hyper must know about the Mac before it moves (specs/1276-hyper-moves, section 5, "What
//! Rust must learn for it"): presence events in, and what to tell the bubble out, only when it
//! changes; and the relay that lets Hyper and the scheduler share one stream of them.

use std::time::Duration;

use tokio::sync::mpsc::UnboundedSender;

use crate::scheduler::{Presence, PresenceEvent};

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

    /// The user dictated or touched Hyper, so all three hold whatever the last event said. The new
    /// answer if it changed.
    pub fn somebody_there(&mut self) -> Option<bool> {
        self.event(PresenceEvent::Unlocked)
    }
}

/// Whether an [`Awake`] that thinks the user away missed the notification that said otherwise
/// (specs/1291-alerts: it would silence every alert). `quiet`: since the last presence event. A
/// fresh one is never doubted: a sleep is told before the displays go dark, and a lock may be told
/// before the Mac's own state says so.
pub fn missed_the_return(quiet: Duration, locked: bool, displays_asleep: bool) -> bool {
    quiet >= Duration::from_secs(10) && !locked && !displays_asleep
}

/// Shows `saw` each presence event and passes it on to `next`, all of them and in order, until they
/// stop. `saw` still gets them when nobody reads `next` (daily tasks off).
pub async fn relay(
    mut presence: impl Presence,
    mut saw: impl FnMut(PresenceEvent) + Send,
    next: UnboundedSender<PresenceEvent>,
) {
    while let Some(event) = presence.next_event().await {
        saw(event);
        let _ = next.send(event);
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

    /// A dictation or a click shows that somebody is there, whatever was missed; it says so once.
    #[test]
    fn a_touch_makes_up_for_anything_lost() {
        for lost in [Locked, DisplaysOff, Asleep] {
            let mut awake = Awake::new();
            awake.event(lost);
            assert_eq!(awake.somebody_there(), Some(true), "{lost:?}");
            assert_eq!(awake.somebody_there(), None, "{lost:?}");
        }
    }

    /// Spec 1291 (review of #1527): a lost return is made up for, and a lock or a sleep that has
    /// just been told stands, whatever the Mac says of itself at that moment.
    #[test]
    fn only_an_old_absence_is_doubted() {
        let missed = |s, locked, dark| missed_the_return(Duration::from_secs(s), locked, dark);
        assert!(missed(10, false, false));
        assert!(!missed(9, false, false));
        assert!(!missed(3_600, true, false));
        assert!(!missed(3_600, false, true));
    }

    struct Events(std::vec::IntoIter<PresenceEvent>);

    impl Presence for Events {
        async fn next_event(&mut self) -> Option<PresenceEvent> {
            self.0.next()
        }
        fn seconds_since_input(&self) -> u64 {
            0
        }
    }

    /// Section 5: the scheduler gets every event it got before Hyper shared them, in order, and Hyper
    /// gets them also when no scheduler reads them.
    #[tokio::test]
    async fn the_relay_passes_every_event_on() {
        let all = vec![
            Launched,
            PowerChanged { low: true },
            Locked,
            DisplaysOff,
            Asleep,
            Woke,
            DisplaysOn,
            Unlocked,
            ClockChanged,
            ZoneChanged,
        ];
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let mut seen = Vec::new();
        relay(Events(all.clone().into_iter()), |e| seen.push(e), tx).await;
        assert_eq!(seen, all);
        let mut passed = Vec::new();
        while let Some(event) = rx.recv().await {
            passed.push(event);
        }
        assert_eq!(passed, all);

        let (tx, _) = tokio::sync::mpsc::unbounded_channel();
        seen.clear();
        relay(Events(all.clone().into_iter()), |e| seen.push(e), tx).await;
        assert_eq!(seen, all);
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
