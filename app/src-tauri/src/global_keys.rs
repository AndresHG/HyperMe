//! The one way this app listens to keys pressed in other apps (#841 AC-7, card #842, #845, T-1
//! AC-3): the dictation key, the command key and the quick-sheet shortcut start only through
//! [`listen`], and a card's Enter and Esc are held only through [`CardTap`]. Both need a
//! [`Permit`], which only [`Permit::check`] makes, so a test copy started without
//! `HYPERME_DEV_KEYS=1` has no way to start a listener or hold a key. No other file of the app
//! names the listener or the tap (`only_this_file_starts_a_listener_or_holds_a_key`).

use hyperme_core::config::Hotkey;
use hyperme_core::dictation::Event;
use hyperme_core::traits::Error;
use hyperme_platform::card_keys::{CardKeyTap, Held, KeyGate, Sink, macos::MacCardKeyTap};
use hyperme_platform::hotkey::macos::HotkeyListener;
use tokio::sync::mpsc;

use crate::install::Kind;

use crate::install::DEV_KEYS_SWITCH;

/// Proof that this process may listen to keys pressed in other apps. Its field is private, so it
/// is made only by [`Permit::check`].
#[derive(Debug)]
pub struct Permit(());

impl Permit {
    /// The permit of a copy of `kind`, with [`DEV_KEYS_SWITCH`] set to `switch`. A test copy, the
    /// dev app (`HyperMe Dev.app`) and a build from `target/` alike, gets none unless started
    /// with `HYPERME_DEV_KEYS=1`, so a press meant for the installed app never records, pastes or
    /// confirms in a test copy (#841 AC-7, default of card #842; T-1: on 10 December 2026 a build
    /// a measuring script started recorded the owner's dictations). The installed app always
    /// gets one.
    fn check(kind: Kind, switch: Option<&std::ffi::OsStr>) -> Option<Permit> {
        (kind == Kind::Installed || switch == Some(std::ffi::OsStr::new("1"))).then_some(Permit(()))
    }

    /// This process's permit: [`Permit::check`] for its kind and its environment.
    pub fn now() -> Option<Permit> {
        Permit::check(
            crate::install::running_kind(),
            std::env::var_os(DEV_KEYS_SWITCH).as_deref(),
        )
    }
}

/// Whether this process listens to the global keys. The walkthrough's Try it step asks it too
/// (#849 AC-1).
pub fn listens_now() -> bool {
    Permit::now().is_some()
}

/// Starts listening for `key`, sending its presses to `events`: only with a permit.
pub fn listen(
    _permit: &Permit,
    key: &Hotkey,
    events: mpsc::Sender<Event>,
) -> Result<HotkeyListener, Error> {
    HotkeyListener::start(key, events)
}

/// The global key listeners `start` makes with this process's permit, or none, without calling
/// it, where this process has no permit.
pub fn listeners<L>(start: impl FnOnce(&Permit) -> Result<L, String>) -> Result<Option<L>, String> {
    match Permit::now() {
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
        match Permit::now() {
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

    /// #841 AC-7, #842, T-1: the switch decides for every test copy, the dev app and a build
    /// alike: a permit with `HYPERME_DEV_KEYS=1` and with nothing else. The installed app
    /// always gets one, whatever the environment.
    #[test]
    fn only_the_switch_lets_a_test_copy_listen_to_the_keys() {
        use std::ffi::OsStr;
        for switch in [None, Some(OsStr::new("1")), Some(OsStr::new("0"))] {
            assert!(
                Permit::check(Kind::Installed, switch).is_some(),
                "{switch:?}"
            );
        }
        for kind in [Kind::DevApp, Kind::TestCopy] {
            for off in [None, Some(OsStr::new("0")), Some(OsStr::new(""))] {
                assert!(Permit::check(kind, off).is_none(), "{kind:?} {off:?}");
            }
            assert!(
                Permit::check(kind, Some(OsStr::new("1"))).is_some(),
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

    /// T-1 AC-3, the costly case of 10 December 2026: no other file of the app starts a key
    /// listener or makes the card-key tap, so every listener and every held key goes through a
    /// [`Permit`]: `wire` cannot start the dictation key, the command key or the sheet shortcut
    /// past the check.
    #[test]
    fn only_this_file_starts_a_listener_or_holds_a_key() {
        let files = crate::install::scratch_home::app_sources();
        for (name, code) in &files {
            if name == "global_keys.rs" {
                continue;
            }
            for word in ["HotkeyListener::start", "MacCardKeyTap"] {
                assert!(!code.contains(word), "{name} names `{word}`");
            }
        }
        let (_, here) = files.iter().find(|(n, _)| n == "global_keys.rs").unwrap();
        assert_eq!(here.matches("HotkeyListener::start(").count(), 1);
        assert_eq!(here.matches("Permit(())").count(), 2, "the type and check");
    }
}
