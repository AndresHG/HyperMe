//! When the user is in a call, for the alerts (specs/1291-alerts, R-60): one other app has used the
//! microphone for a while, on the list of call apps or not, or HyperMe records a meeting. The sensor
//! says who uses it ([`crate::call_sense`]); meetings have a rule of their own.

use std::time::Duration;

use crate::call_sense::{At, Reading};

/// An app that has used the microphone this long is a call.
pub const A_CALL: Duration = Duration::from_secs(30);
/// A call holds a to-do for this long at most.
pub const HELD: Duration = Duration::from_secs(3600);

/// Whether the user is in a call now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Call {
    /// No, or it cannot be read.
    #[default]
    No,
    /// An app uses the microphone, and it is a call if it goes on for this long.
    Soon(Duration),
    /// Yes, and it started this long ago.
    On(Duration),
}

/// The use of the microphone, as last heard from the sensor. All its times are on the sensor's
/// clock.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Calls {
    /// Since when the app that has used it longest does.
    longest: Option<At>,
    /// Since when HyperMe records a meeting (specs/1293-meetings, R-11).
    meeting: Option<At>,
    /// When the call started, kept while the sensor cannot read: an app that still uses the
    /// microphone after that counts from the first reading again.
    start: Option<At>,
}

impl Calls {
    /// Takes the sensor's `reading`, at `now`. True when it says something new of a call: most do
    /// not, since the sensor also tells of sound, and every 2 seconds while a meeting is recorded.
    pub fn hear(&mut self, reading: &Reading, now: At) -> bool {
        let before = *self;
        match reading {
            Reading::Unreadable { .. } => self.longest = None,
            Reading::Apps(apps) => {
                let uses = apps.iter().filter_map(|app| app.microphone);
                let longest = uses.min_by_key(|since| since.at);
                // One app took over from another in the same call, or was there before the sensor
                // could read.
                let lasts = |at: At| now.saturating_sub(at) >= A_CALL;
                let goes_on = self.meeting.is_some()
                    || longest.is_some_and(|since| !since.seen || lasts(since.at));
                self.longest = longest.map(|since| since.at);
                self.start = self.starts(goes_on);
            }
        }
        *self != before
    }

    /// HyperMe records a meeting since then, or none any more: a call at once, since the user said
    /// yes to it. True when that is news. The recorder says it at each change of its own, so the same
    /// again changes nothing, nor the start kept while the sensor cannot read.
    pub fn record(&mut self, since: Option<At>, now: At) -> bool {
        if since == self.meeting {
            return false;
        }
        let before = *self;
        let goes_on = match since {
            Some(_) => self.meeting.is_some() || self.longest.is_some(),
            None => (self.longest).is_some_and(|at| now.saturating_sub(at) >= A_CALL),
        };
        self.meeting = since;
        self.start = self.starts(goes_on);
        *self != before
    }

    /// When the call started: the earliest of who has the microphone now and, if it is the same
    /// call that goes on, of when that did.
    fn starts(&self, goes_on: bool) -> Option<At> {
        let before = self.start.filter(|_| goes_on);
        [self.longest, self.meeting, before]
            .into_iter()
            .flatten()
            .min()
    }

    /// Whether it is a call at `now`.
    pub fn at(&self, now: At) -> Call {
        if let (Some(_), Some(start)) = (self.meeting, self.start) {
            return Call::On(now.saturating_sub(start));
        }
        let (Some(longest), Some(start)) = (self.longest, self.start) else {
            return Call::No;
        };
        let left = A_CALL.saturating_sub(now.saturating_sub(longest));
        if left.is_zero() {
            Call::On(now.saturating_sub(start))
        } else {
            Call::Soon(left)
        }
    }
}
