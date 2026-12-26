//! "Transcribe?" by itself (specs/1293-meetings, R-46, R-47): which calls there are, and which of them
//! still needs its card. Plain rules for [`crate::meeting`], with no card and no clock.
//!
//! **The costly failure is a card that keeps coming back.** So a call is asked about once, and one
//! that lets go of the microphone for a moment, as a page that opens or a mute may do, is the same
//! call. Nothing here can start a recording.

use std::collections::BTreeMap;
use std::time::Duration;

use crate::call_sense::{AppKey, AppUse, At, Reading};
use crate::config::Meetings;
use crate::meeting::{ANOTHER_CALL, SOUND_GAP, TEN_MINUTES};

/// An app that neither uses the microphone nor plays sound for this long is out of the call. Meet's
/// page was silent for 5 s between a hang-up and joining again (#1588).
pub const CALL_OVER: Duration = Duration::from_secs(10);
/// How long a card waits for its place, and how often it tries (R-47).
pub const WAITS: Duration = Duration::from_secs(120);
pub const TRIES: Duration = Duration::from_secs(1);

/// An app whose calls bring the card by themselves.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AskIn {
    id: &'static str,
    /// As the card and Settings call it.
    pub name: &'static str,
    /// Its key under `[meetings]`: false once the user said not to ask there.
    pub setting: &'static str,
}

/// Only those measured with a real call. The other call apps close a meeting (R-12) and can be
/// recorded with Start meeting.
pub const ASK_IN: [AskIn; 2] = [
    AskIn {
        id: "com.google.Chrome",
        name: "Chrome",
        setting: "ask_in_chrome",
    },
    AskIn {
        id: "com.brave.Browser",
        name: "Brave",
        setting: "ask_in_brave",
    },
];

impl AskIn {
    pub fn of(app: &AppKey) -> Option<&'static AskIn> {
        ASK_IN
            .iter()
            .find(|ask| matches!(app, AppKey::Bundle(id) if id == ask.id))
    }

    /// Whether the user wants to be asked about its calls.
    pub fn is_on(&self, config: &Meetings) -> bool {
        match self.setting {
            "ask_in_brave" => config.ask_in_brave,
            _ => config.ask_in_chrome,
        }
    }

    /// The third choice of its card.
    pub fn stop(&self) -> String {
        format!("Don't ask in {}", self.name)
    }
}

/// For how long a listed app has had its microphone and its sound on together.
#[derive(Debug)]
pub(crate) struct Run {
    pub first: At,
    /// Both are on.
    pub on: bool,
    /// When they stopped being so.
    pub off_at: At,
}

impl Run {
    pub fn new(from: At) -> Self {
        Run {
            first: from,
            on: true,
            off_at: from,
        }
    }

    /// The listed apps with both on, and since when.
    pub fn calls(apps: &[AppUse]) -> BTreeMap<&AppKey, At> {
        apps.iter()
            .filter(|a| a.app.is_call_app())
            .filter_map(|a| Some((&a.app, a.microphone?.at.max(a.sound?.at))))
            .collect()
    }

    /// `from`: since when both are on now, if they are. A short gap does not start it again.
    pub fn follow(&mut self, from: Option<At>, now: At) {
        match from {
            Some(from) if !self.on => {
                if from > self.off_at + SOUND_GAP {
                    self.first = from;
                }
                self.on = true;
            }
            None if self.on => {
                self.on = false;
                self.off_at = now;
            }
            _ => {}
        }
    }
}

#[derive(Debug)]
struct Call {
    run: Run,
    /// It needs no card: it had one, it is recorded, or its app is not one of [`ASK_IN`].
    asked: bool,
    /// Since when its app is not seen to use the microphone.
    free: Option<At>,
    /// Since when it plays no sound either.
    quiet: Option<At>,
    /// When its card was first refused its place, and when it tries again.
    waits: Option<(At, At)>,
}

impl Call {
    fn is_over(&self, now: At) -> bool {
        self.quiet.is_some_and(|since| now >= since + CALL_OVER)
            // The sound may be another page's, and a mute may let go of the microphone.
            || self.free.is_some_and(|since| now >= since + TEN_MINUTES)
    }
}

/// The calls in the listed apps.
#[derive(Debug, Default)]
pub(crate) struct Calls(BTreeMap<AppKey, Call>);

impl Calls {
    pub fn sense(&mut self, reading: &Reading, now: At) {
        let Reading::Apps(apps) = reading else {
            for call in self.0.values_mut() {
                call.free.get_or_insert(now);
            }
            return;
        };
        let mut on = Run::calls(apps);
        self.0.retain(|app, call| {
            let line = apps.iter().find(|a| a.app == *app);
            let microphone = line.is_some_and(|a| a.microphone.is_some());
            let sound = line.is_some_and(|a| a.sound.is_some());
            // Whatever comes back first, the sound or the microphone, is another call.
            if call.is_over(now) {
                return false;
            }
            call.free = (!microphone).then(|| call.free.unwrap_or(now));
            call.quiet = (!microphone && !sound).then(|| call.quiet.unwrap_or(now));
            call.run.follow(on.remove(app), now);
            true
        });
        for (app, from) in on {
            let call = Call {
                run: Run::new(from),
                asked: AskIn::of(app).is_none(),
                free: None,
                quiet: None,
                waits: None,
            };
            self.0.insert(app.clone(), call);
        }
    }

    /// The first call to ask about, and when.
    pub fn due(&self) -> Option<(At, &AppKey)> {
        let due = |call: &Call| {
            let tries = call.waits.map_or(At::ZERO, |(_, again)| again);
            (call.run.first + ANOTHER_CALL).max(tries)
        };
        let open = self.0.iter().filter(|(_, c)| c.run.on && !c.asked);
        open.map(|(app, call)| (due(call), app)).min()
    }

    pub fn asked(&mut self, app: &AppKey) {
        if let Some(call) = self.0.get_mut(app) {
            call.asked = true;
        }
    }

    pub fn all_asked(&mut self) {
        for call in self.0.values_mut() {
            call.asked = true;
        }
    }

    /// The recording it was in closed by itself: it is a new call, in any listed app.
    pub fn ask_again(&mut self, app: &AppKey) {
        if let Some(call) = self.0.get_mut(app) {
            call.asked = false;
            call.waits = None;
        }
    }

    /// Its card found no place. It tries again, for [`WAITS`] in all.
    pub fn not_now(&mut self, app: &AppKey, now: At) {
        if let Some(call) = self.0.get_mut(app) {
            let (first, _) = call.waits.unwrap_or((now, now));
            call.waits = Some((first, now + TRIES));
            call.asked = now >= first + WAITS;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;
    use crate::config::{Config, DEFAULT_CONFIG};

    /// AC-28 (R-46): "not for this app" turns off that app alone, by the key it is saved under, which
    /// the file may have.
    #[test]
    fn each_app_has_its_own_switch() {
        for ask in &ASK_IN {
            assert_eq!(AskIn::of(&AppKey::Bundle(ask.id.into())), Some(ask));
            assert!(AppKey::Bundle(ask.id.into()).is_call_app(), "{}", ask.id);
            assert!(ask.is_on(&Config::default().meetings));
            let text = format!("{DEFAULT_CONFIG}\n[meetings]\n{} = false\n", ask.setting);
            let config = Config::parse(&text, Path::new("config.toml")).unwrap();
            let off: Vec<_> = ASK_IN
                .iter()
                .filter(|other| !other.is_on(&config.meetings))
                .collect();
            assert_eq!(off, [ask]);
        }
    }
}
