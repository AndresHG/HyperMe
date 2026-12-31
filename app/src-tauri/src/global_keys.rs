//! The one way this app listens to keys pressed in other apps (#841 AC-7, card #842, #845, T-1
//! AC-3): the dictation key, the command key and the quick-sheet shortcut start only through
//! [`listen`], the shortcut is kept from the app in front only through [`hold_back`] (#1493), and
//! a card's Enter and Esc are held only through [`CardTap`]. All need a
//! [`Permit`], made only in this file from this process's verdict, around the platform's own
//! permit, without which the platform's listener does not start; the listener's type is private
//! to this file ([`Listener`]). A test copy
//! started without `HYPERME_DEV_KEYS=1` gets no permit, so it has no way to start a listener or
//! hold a key. No other file of the app names the listener, the permit's check or the tap
//! (`only_this_file_starts_a_listener_or_holds_a_key`).

use std::time::Instant;

use hyperme_core::config::Hotkey;
use hyperme_core::dictation::Event;
use hyperme_core::traits::Error;
use hyperme_platform::card_keys::{CardKeyTap, Held, KeyGate, Sink, macos::MacCardKeyTap};
use hyperme_platform::hotkey::macos::{HeldChord, HotkeyListener};
use hyperme_platform::hotkey::{HeldPress, ListenPermit, Presses};
use tokio::sync::mpsc;

use crate::install::{DEV_KEYS_SWITCH, Kind};

/// Proof that this process may listen to keys pressed in other apps. Its field is private to
/// this file, and the only function that makes one, [`permit_for`], is private and fed only by
/// this process's own verdict ([`permit_now`]), so no caller can claim to be the installed app:
/// the only way to a permit is the one [`listeners`] hands over.
#[derive(Debug)]
pub struct Permit(ListenPermit);

/// The permit of a copy of `kind`, with [`DEV_KEYS_SWITCH`] set to `switch`. A test copy, the dev
/// app (`HyperMe Dev.app`) and a build from `target/` alike, gets none unless started with
/// `HYPERME_DEV_KEYS=1`, so a press meant for the installed app never records, pastes or confirms
/// in a test copy (#841 AC-7, default of card #842; T-1: on 10 December 2026 a build a measuring
/// script started recorded the owner's dictations). The installed app always gets one.
fn permit_for(kind: Kind, switch: Option<&std::ffi::OsStr>) -> Option<Permit> {
    ListenPermit::check(kind == Kind::Installed, switch).map(Permit)
}

/// This process's permit: [`permit_for`] its kind and its environment.
fn permit_now() -> Option<Permit> {
    permit_for(
        crate::install::running_kind(),
        std::env::var_os(DEV_KEYS_SWITCH).as_deref(),
    )
}

/// Whether this process listens to the global keys. The walkthrough's Try it step asks it too
/// (#849 AC-1).
pub fn listens_now() -> bool {
    permit_now().is_some()
}

/// Whether HyperMe cannot tell that the user types elsewhere, so its cards take clicks only
/// ([`card_keys::deaf`]). A copy that listens to no key holds none either ([`KeysSwitch`]), and its
/// card says that itself.
///
/// [`card_keys::deaf`]: hyperme_platform::card_keys::deaf
pub fn deaf() -> bool {
    use hyperme_platform::{card_keys, permissions};
    listens_now() && card_keys::deaf(card_keys::key_downs(), permissions::input_monitoring)
}

/// A listener of keys pressed in other apps, kept for the life of the app. Only [`listen`] makes
/// one, and nothing outside this file can reach the platform's listener inside.
#[derive(Debug)]
pub struct Listener(#[allow(dead_code)] HotkeyListener);

/// Starts listening for `key`, sending its presses to `events`: only with a permit.
pub fn listen(
    permit: &Permit,
    key: &Hotkey,
    events: mpsc::Sender<Event>,
) -> Result<Listener, Error> {
    HotkeyListener::start(&permit.0, key, events).map(Listener)
}

/// Keeps `key` from the app in front (#1493): only with a permit, and beside its listener. Each
/// press macOS reports comes out of the receiver; nothing does where macOS does not hold the key,
/// which is logged, and the key then also reaches the app, as before.
pub fn hold_back(
    permit: &Permit,
    app: &tauri::AppHandle,
    key: &Hotkey,
) -> mpsc::Receiver<HeldPress> {
    let (held, presses) = mpsc::channel(8);
    let Some(chord) = HeldChord::new(&permit.0, key) else {
        tracing::info!(
            "the quick-sheet shortcut also reaches the app in front: macOS cannot hold it"
        );
        return presses;
    };
    // macOS takes it on the main thread only; never waited for.
    let sent = app.run_on_main_thread(move || {
        let pressed = move |press| {
            let _ = held.try_send(press);
        };
        if let Err(error) = chord.register(pressed) {
            tracing::warn!(
                "the quick-sheet shortcut also reaches the app in front: {}",
                error.message
            );
        }
    });
    if let Err(error) = sent {
        tracing::warn!("the quick-sheet shortcut also reaches the app in front: {error}");
    }
    presses
}

/// Runs `act` once for each press of a key both listened to (`heard`, [`listen`]'s events) and held
/// back (`held`, from [`hold_back`]), whichever of the two tells of it (#1493). Ends with both.
///
/// The listener has a thread of its own and tells at once, so its press was made when it arrives
/// here: `act` must not wait for anything. macOS's report comes when the main thread is free, and
/// [`Presses`] matches it however late. With both waiting here the listener's is taken first, as it
/// was told first.
pub async fn each_press(
    mut heard: mpsc::Receiver<Event>,
    mut held: mpsc::Receiver<HeldPress>,
    mut act: impl FnMut(),
) {
    let mut presses = Presses::default();
    loop {
        let first = tokio::select! {
            biased;
            Some(event) = heard.recv() => {
                event == Event::KeyDown && presses.heard(Instant::now())
            }
            Some(press) = held.recv() => presses.held(press),
            else => return,
        };
        if first {
            act();
        }
    }
}

/// The global key listeners `start` makes with this process's permit, or none, without calling
/// it, where this process has no permit.
pub fn listeners<L>(start: impl FnOnce(&Permit) -> Result<L, String>) -> Result<Option<L>, String> {
    match permit_now() {
        Some(permit) => start(&permit).map(Some),
        None => {
            tracing::info!(
                "a test copy listens to no global key; start it with {DEV_KEYS_SWITCH}=1"
            );
            Ok(None)
        }
    }
}

/// A card-key tap that a test copy started without the keys switch never makes (#845, T-1 AC-3):
/// the card's and the sheet's Enter and Esc go through an active event tap at the head of the
/// session, which would take a press meant for the installed app beside it. Refused, the card
/// shows its keys as unavailable and is confirmed by a click, as without Accessibility.
pub struct KeysSwitch<T>(T);

impl<T: CardKeyTap> CardKeyTap for KeysSwitch<T> {
    fn hold(&self, gate: KeyGate, sink: Sink) -> Result<Box<dyn Held>, String> {
        match permit_now() {
            Some(_) => self.0.hold(gate, sink),
            None => Err(format!(
                "a test copy holds no card keys; start it with {DEV_KEYS_SWITCH}=1"
            )),
        }
    }
}

/// The card-key tap this app holds keys through: the event tap, behind the keys switch.
pub type CardTap = KeysSwitch<MacCardKeyTap>;

/// The app's card-key tap.
pub fn card_tap() -> CardTap {
    KeysSwitch(MacCardKeyTap)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::time::Duration;

    /// #1493 AC-1, AC-6, AC-9: the shortcut acts once at a press both tell of, at one only the
    /// listener hears (the registration refused: its end is closed), and at one only macOS tells of
    /// (a password field, or a listener that gets no keys).
    #[tokio::test]
    async fn the_shortcut_acts_once_whoever_tells_of_the_press() {
        for (listener, system) in [(true, true), (true, false), (false, true)] {
            let (heard_tx, heard) = mpsc::channel(8);
            let (held_tx, held) = mpsc::channel(8);
            let at = Instant::now();
            if listener {
                // The event's own time is of no use here, however wrong it is.
                let long_ago = at.checked_sub(Duration::from_secs(5)).unwrap();
                for event in [
                    Event::KeyDown,
                    Event::PressedAt(long_ago),
                    Event::KeyUp,
                    Event::Esc,
                ] {
                    heard_tx.send(event).await.unwrap();
                }
            }
            if system {
                held_tx.send(HeldPress { at, secure: false }).await.unwrap();
            }
            drop((heard_tx, held_tx));
            let mut acted = 0;
            each_press(heard, held, || acted += 1).await;
            assert_eq!(acted, 1, "listener {listener}, system {system}");
        }
    }

    /// #1493 AC-1: one press acts once however late the main thread, and so macOS's report, is.
    /// Measured on 26 December 2026: 406 to 477 ms late behind a thread busy for 400 ms.
    #[tokio::test]
    async fn a_press_the_main_thread_is_late_for_acts_once() {
        for late in [0, 400, 5_000] {
            let (heard_tx, heard) = mpsc::channel(8);
            let (held_tx, held) = mpsc::channel(8);
            heard_tx.send(Event::KeyDown).await.unwrap();
            let at = Instant::now() + Duration::from_millis(late);
            held_tx.send(HeldPress { at, secure: false }).await.unwrap();
            drop((heard_tx, held_tx));
            let mut acted = 0;
            each_press(heard, held, || acted += 1).await;
            assert_eq!(acted, 1, "{late} ms late");
        }
    }

    /// #841 AC-7, #842, T-1: the switch decides for every test copy, the dev app and a build
    /// alike: a permit with `HYPERME_DEV_KEYS=1` and with nothing else. The installed app
    /// always gets one, whatever the environment.
    #[test]
    fn only_the_switch_lets_a_test_copy_listen_to_the_keys() {
        use std::ffi::OsStr;
        for switch in [None, Some(OsStr::new("1")), Some(OsStr::new("0"))] {
            assert!(permit_for(Kind::Installed, switch).is_some(), "{switch:?}");
        }
        for kind in [Kind::DevApp, Kind::TestCopy] {
            for off in [None, Some(OsStr::new("0")), Some(OsStr::new(""))] {
                assert!(permit_for(kind, off).is_none(), "{kind:?} {off:?}");
            }
            assert!(
                permit_for(kind, Some(OsStr::new("1"))).is_some(),
                "{kind:?}"
            );
        }
    }

    /// #841 AC-7, T-1 AC-3: a test copy of either kind (no switch in the test's environment)
    /// starts no listener at all; the installed app starts them.
    #[test]
    fn a_test_copy_starts_no_global_key_listener() {
        use crate::install::forced;
        assert!(std::env::var_os(DEV_KEYS_SWITCH).is_none());
        for kind in [Kind::DevApp, Kind::TestCopy] {
            let _forced = forced::kind(kind);
            assert!(!listens_now(), "{kind:?}");
            let keys: Option<()> =
                listeners(|_| panic!("{kind:?} started a key listener")).unwrap();
            assert!(keys.is_none(), "{kind:?}");
        }
        let _forced = forced::kind(Kind::Installed);
        assert!(listens_now());
        assert_eq!(listeners(|_| Ok(7)), Ok(Some(7)));
    }

    /// A card-key tap that records whether it was asked to hold keys.
    struct CountingTap(AtomicU32);

    struct Holding;
    impl Held for Holding {}

    impl CardKeyTap for CountingTap {
        fn hold(&self, _gate: KeyGate, _sink: Sink) -> Result<Box<dyn Held>, String> {
            self.0.fetch_add(1, Ordering::Relaxed);
            Ok(Box::new(Holding))
        }
    }

    /// #845, T-1 AC-3, the costly case: a test copy, the dev app included, started without
    /// `HYPERME_DEV_KEYS=1` (the test's environment has none) never calls the tap's installer,
    /// so its card takes no Enter or Esc meant for the installed app; the installed app's card
    /// holds its keys as before.
    #[test]
    fn a_test_copy_installs_no_card_key_tap_without_the_switch() {
        use crate::install::forced;
        use hyperme_platform::card_keys::CardKey;
        assert!(std::env::var_os(DEV_KEYS_SWITCH).is_none());
        let sink: Sink = Arc::new(|_| {});
        let gate = || KeyGate::new(&[CardKey::Return, CardKey::Escape], false);
        for kind in [Kind::DevApp, Kind::TestCopy] {
            let _forced = forced::kind(kind);
            let tap = KeysSwitch(CountingTap(Default::default()));
            assert!(tap.hold(gate(), sink.clone()).is_err(), "{kind:?}");
            assert_eq!(tap.0.0.load(Ordering::Relaxed), 0, "{kind:?}");
        }
        let _forced = forced::kind(Kind::Installed);
        let tap = KeysSwitch(CountingTap(Default::default()));
        assert!(tap.hold(gate(), sink).is_ok());
        assert_eq!(tap.0.0.load(Ordering::Relaxed), 1);
    }

    /// T-1 AC-3, the costly case of 10 December 2026, a second net: the platform's listener
    /// already starts only with a permit, and no other file of the app names the listener, the
    /// permit's check, the card-key tap or the held chord (#1493 AC-7), so `wire` cannot start the dictation key, the command
    /// key or the sheet shortcut past the check.
    #[test]
    fn only_this_file_starts_a_listener_or_holds_a_key() {
        let files = crate::install::scratch_home::app_sources();
        for (name, code) in &files {
            if name == "global_keys.rs" {
                continue;
            }
            for word in [
                "HotkeyListener",
                "ListenPermit",
                "MacCardKeyTap",
                "HeldChord",
                "RegisterEventHotKey",
            ] {
                assert!(!code.contains(word), "{name} names `{word}`");
            }
        }
        let (_, here) = files.iter().find(|(n, _)| n == "global_keys.rs").unwrap();
        assert_eq!(here.matches("HotkeyListener::start(").count(), 1);
        assert_eq!(here.matches("ListenPermit::check(").count(), 1);
        assert_eq!(here.matches("HeldChord::new(").count(), 1);
    }

    /// The Rust files under `dir`, `target` folders left out.
    fn rust_files(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                if path
                    .file_name()
                    .is_some_and(|n| n != "target" && n != "node_modules")
                {
                    rust_files(&path, out);
                }
            } else if path.extension().is_some_and(|e| e == "rs") {
                out.push(path);
            }
        }
    }

    /// The platform crate cannot make its permit and listener visible to this crate alone (Rust
    /// has no visibility for one other crate, and the platform cannot know this app's verdict),
    /// so the whole workspace is held instead: outside the platform's hotkey module, its own test
    /// and its hand-run probe, only this file names the platform's permit or listener, so only it
    /// can make one or start one (T-1, the verifier of PR 895). A text scan: a second net.
    #[test]
    fn no_other_crate_makes_a_permit_or_starts_a_listener() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut files = Vec::new();
        rust_files(&root.join("crates"), &mut files);
        rust_files(&root.join("app/src-tauri"), &mut files);
        assert!(files.len() > 100, "{}", files.len());
        let allowed = [
            "crates/hyperme-platform/src/hotkey/mod.rs",
            "crates/hyperme-platform/src/hotkey/macos.rs",
            "crates/hyperme-platform/tests/hotkey.rs",
            "crates/hyperme-platform/examples/hotkey_probe.rs",
            "app/src-tauri/src/global_keys.rs",
        ];
        let mut found = Vec::new();
        for path in files {
            let name = path.strip_prefix(&root).unwrap().display().to_string();
            let code = std::fs::read_to_string(&path).unwrap();
            let code: String = code
                .lines()
                .filter(|l| !l.trim_start().starts_with("//"))
                .collect::<Vec<_>>()
                .join("\n");
            if [
                "ListenPermit",
                "HotkeyListener",
                "HeldChord",
                "RegisterEventHotKey",
            ]
            .iter()
            .any(|w| code.contains(w))
            {
                assert!(
                    allowed.contains(&name.as_str()),
                    "{name} makes a permit or a listener"
                );
                found.push(name);
            }
        }
        found.sort();
        assert!(
            found.contains(&"app/src-tauri/src/global_keys.rs".to_owned()),
            "{found:?}"
        );
    }
}
