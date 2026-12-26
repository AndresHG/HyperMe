//! Which apps use the microphone and which play sound, and since when (specs/1293-meetings,
//! R-10, R-11). One sensor for meetings and for alerts (spec 1291, R-60), each with its own rule
//! on top. It only says what macOS says: it opens no stream, keeps nothing and hears nothing.
//!
//! The platform reads every process ([`ProcessUse`]) and [`Senses`] turns the readings into one
//! line for each app. "Plays sound" means that its sound output is running, not that anything is
//! heard.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::watch;

/// A moment, counted from a fixed start by a clock that goes on while the Mac sleeps. The wall
/// clock can step back, so it is not used here.
pub type At = Duration;

/// The apps whose use of the microphone is a call (R-10), by bundle id.
const CALL_APPS: &[&str] = &[
    "us.zoom.xos",
    "com.microsoft.teams2",
    "com.tinyspeck.slackmacgap",
    "com.apple.FaceTime",
    "net.whatsapp.WhatsApp",
    "com.apple.Safari",
    "com.google.Chrome",
    "com.brave.Browser",
    "com.microsoft.edgemac",
    "org.mozilla.firefox",
    "company.thebrowser.Browser",
];

/// Processes that use the microphone for their app, as measured
/// (docs/results/2026-12-24-meetings-slice-0.md, 0.2, and 2026-12-26-meet-in-brave.md; Firefox uses
/// its own id). A helper that nobody has measured stays an app apart: it is never guessed from its
/// name.
const HELPERS: &[(&str, &str)] = &[
    ("com.google.Chrome.helper", "com.google.Chrome"),
    ("com.brave.Browser.helper", "com.brave.Browser"),
];

/// What the platform read for one process.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessUse {
    pub pid: u32,
    pub bundle_id: Option<String>,
    /// HyperMe itself, an installed or a test copy, or a helper of it. The platform decides.
    pub ours: bool,
    pub microphone: bool,
    pub sound: bool,
}

/// Why the platform read the processes again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cause {
    /// macOS said that something changed in this process.
    Notice { pid: u32 },
    /// The list of processes changed.
    ListChanged,
    /// The reading every 2 seconds while a meeting is open.
    Check,
}

/// An app: its bundle id, or its process when it has none.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AppKey {
    Bundle(String),
    Process(u32),
}

impl AppKey {
    /// Whether it is on the list of call apps (R-10).
    pub fn is_call_app(&self) -> bool {
        matches!(self, AppKey::Bundle(id) if CALL_APPS.contains(&id.as_str()))
    }

    fn of(process: &ProcessUse) -> Self {
        match &process.bundle_id {
            None => AppKey::Process(process.pid),
            Some(id) => AppKey::Bundle(
                HELPERS
                    .iter()
                    .find(|(helper, _)| helper == id)
                    .map_or_else(|| id.clone(), |(_, app)| (*app).to_owned()),
            ),
        }
    }
}

/// When a use started.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Since {
    pub at: At,
    /// False when it was already so at the first reading, or at the first one after a time when
    /// nothing could be read: then `at` is that reading and the true start is older.
    pub seen: bool,
}

/// One app that uses the microphone or plays sound, all its processes together.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppUse {
    pub app: AppKey,
    pub microphone: Option<Since>,
    pub sound: Option<Since>,
    /// The last reading that saw it use the microphone.
    pub microphone_last_seen: Option<At>,
    /// Only in the reading that finds the microphone let go: the latest moment up to which it may
    /// have been in use. That is the reading itself when the app's own process sent the notice,
    /// and else the last reading that saw it in use.
    pub released: Option<At>,
}

/// What the sensor knows now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reading {
    /// macOS could not say. Never shown as "nobody".
    Unreadable { since: At },
    /// The apps in use, in the order of their keys.
    Apps(Vec<AppUse>),
}

impl Reading {
    /// The line of one app, if the sensor can read and has one.
    pub fn app(&self, key: &AppKey) -> Option<&AppUse> {
        match self {
            Reading::Unreadable { .. } => None,
            Reading::Apps(apps) => apps.iter().find(|a| &a.app == key),
        }
    }
}

/// Turns the platform's readings into a [`Reading`].
#[derive(Debug)]
pub struct Senses {
    reading: Reading,
    /// The processes that used the microphone at the last reading.
    holders: BTreeMap<u32, AppKey>,
}

impl Senses {
    /// Nothing has been read yet, so it cannot tell.
    pub fn new(now: At) -> Self {
        Senses {
            reading: Reading::Unreadable { since: now },
            holders: BTreeMap::new(),
        }
    }

    pub fn reading(&self) -> &Reading {
        &self.reading
    }

    /// Takes a new reading; `None` when macOS could not say. True when something started or
    /// stopped, or when it can or cannot read any more.
    pub fn read(&mut self, now: At, cause: Cause, processes: Option<&[ProcessUse]>) -> bool {
        let Some(processes) = processes else {
            let could = matches!(self.reading, Reading::Apps(_));
            if could {
                self.reading = Reading::Unreadable { since: now };
                self.holders.clear();
            }
            return could;
        };

        let mut in_use: BTreeMap<AppKey, (bool, bool)> = BTreeMap::new();
        let mut holders = BTreeMap::new();
        for process in processes.iter().filter(|p| !p.ours) {
            let app = AppKey::of(process);
            if process.microphone {
                holders.insert(process.pid, app.clone());
            }
            if process.microphone || process.sound {
                let (microphone, sound) = in_use.entry(app).or_default();
                *microphone |= process.microphone;
                *sound |= process.sound;
            }
        }

        let before = match &self.reading {
            Reading::Apps(apps) => Some(apps.as_slice()),
            Reading::Unreadable { .. } => None,
        };
        let old = |app: &AppKey| before.and_then(|apps| apps.iter().find(|a| &a.app == app));
        let since = |on: bool, was: Option<Since>| {
            on.then(|| {
                was.unwrap_or(Since {
                    at: now,
                    seen: before.is_some(),
                })
            })
        };
        // An app that has just let go keeps its line for this reading, to say when.
        for held in before.unwrap_or_default() {
            if held.microphone.is_some() {
                in_use.entry(held.app.clone()).or_default();
            }
        }
        let apps: Vec<AppUse> = in_use
            .into_iter()
            .map(|(app, (microphone, sound))| {
                let was = old(&app);
                let last_seen = was.and_then(|w| w.microphone_last_seen);
                let let_go = !microphone && was.is_some_and(|w| w.microphone.is_some());
                let own_notice = matches!(cause, Cause::Notice { pid }
                    if self.holders.get(&pid) == Some(&app));
                AppUse {
                    microphone: since(microphone, was.and_then(|w| w.microphone)),
                    sound: since(sound, was.and_then(|w| w.sound)),
                    microphone_last_seen: if microphone { Some(now) } else { last_seen },
                    released: if !let_go {
                        None
                    } else if own_notice {
                        Some(now)
                    } else {
                        last_seen
                    },
                    app,
                }
            })
            .collect();

        let uses = |apps: &[AppUse]| {
            apps.iter()
                .filter(|a| a.microphone.is_some() || a.sound.is_some())
                .map(|a| (a.app.clone(), a.microphone, a.sound))
                .collect::<Vec<_>>()
        };
        let changed = before.is_none_or(|before| uses(before) != uses(&apps));
        self.reading = Reading::Apps(apps);
        self.holders = holders;
        changed
    }
}

/// The platform's sensor. It works from macOS's own notices, with no timer, and starts with its
/// first reader.
pub trait CallSense: Send + Sync {
    /// The reading now and every one that changes it.
    fn subscribe(&self) -> watch::Receiver<Arc<Reading>>;

    /// While the answer is kept, the state is read every 2 seconds too, and each of those
    /// readings is sent, changed or not: a notice that never comes must not leave a recording on.
    fn check_often(&self) -> Box<dyn Send + Sync>;
}

#[cfg(test)]
mod tests;
