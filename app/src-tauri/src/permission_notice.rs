//! Issue 692: when a permission the dictation key needs is missing, Hyper says which one instead
//! of a key that does nothing. After an update that changes the app's signer, macOS keeps the old
//! entries and the new copy is not allowed; the walkthrough's Input Monitoring check could still
//! say yes, because an event tap can be created while no key ever reaches it.
//!
//! At launch, when setup is done, the permissions are read once. With everything granted that is
//! all: nothing runs afterwards and nothing touches the key-down path. With something missing,
//! one alert card names it and opens Settings → Setup check; the reading is repeated every few
//! seconds until it is back, then the card leaves and the watch ends. The checks only read
//! (`hyperme_platform::permissions`); macOS's prompts are never shown from here.

use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

use hyperme_platform::permission_names::{self, Writing};

use crate::pill::AlertView;

/// What the card's button opens: Settings → Setup check, which has an Allow and an Open button
/// for each permission, the hint about an older copy and Reopen HyperMe.
pub const SETUP_LINK: &str = "hyperme://settings/setup";

/// The key of the card when it rises on its own (`pill::OwnCard::alert`).
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub const CARD_KEY: &str = "permissions";

/// How often the permissions are read again while one is missing.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub const RECHECK: std::time::Duration = std::time::Duration::from_secs(2);

/// A permission dictation needs, in the order the card names them: without Input Monitoring the
/// key never arrives, without Accessibility nothing is pasted, without the microphone nothing is
/// heard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Permission {
    InputMonitoring,
    Accessibility,
    Microphone,
}

impl Permission {
    const ALL: [Permission; 3] = [
        Permission::InputMonitoring,
        Permission::Accessibility,
        Permission::Microphone,
    ];

    fn bit(self) -> u8 {
        match self {
            Permission::InputMonitoring => 1,
            Permission::Accessibility => 2,
            Permission::Microphone => 4,
        }
    }

    /// Its name in `permissions.log`, the same in every macOS.
    pub fn name(self) -> &'static str {
        match self {
            Permission::InputMonitoring => "Input Monitoring",
            Permission::Accessibility => "Accessibility",
            Permission::Microphone => "Microphone",
        }
    }

    /// Its name in System Settings, as the walkthrough and Setup check write it (#1550).
    fn shown(self, writing: &Writing) -> &'static str {
        match self {
            Permission::Accessibility => writing.name,
            other => other.name(),
        }
    }
}

/// One reading of the permissions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reading {
    pub accessibility: bool,
    pub input_monitoring: bool,
    /// macOS said denied or restricted. Never asked yet is not missing: macOS asks at the first
    /// dictation.
    pub microphone_blocked: bool,
}

/// The permissions that are missing, as a set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Missing(u8);

impl Missing {
    pub fn of(reading: Reading) -> Self {
        let mut bits = 0;
        if !reading.input_monitoring {
            bits |= Permission::InputMonitoring.bit();
        }
        if !reading.accessibility {
            bits |= Permission::Accessibility.bit();
        }
        if reading.microphone_blocked {
            bits |= Permission::Microphone.bit();
        }
        Missing(bits)
    }

    pub fn none(self) -> bool {
        self.0 == 0
    }

    pub fn has(self, permission: Permission) -> bool {
        self.0 & permission.bit() != 0
    }

    pub fn list(self) -> Vec<Permission> {
        Permission::ALL
            .into_iter()
            .filter(|p| self.has(*p))
            .collect()
    }
}

/// The card for what is missing; `None` when nothing is.
pub fn card(missing: Missing) -> Option<AlertView> {
    card_with(missing, permission_names::writing())
}

/// An alert without copy has one line of detail (`pill::Card::size`), about 46 characters: a long
/// name is said alone, with how many more there are. Setup check has them all.
fn card_with(missing: Missing, writing: &Writing) -> Option<AlertView> {
    let long = writing.name.chars().count() > 20;
    let list = missing.list();
    let (title, detail) = match list.as_slice() {
        [] => return None,
        [one] => (
            match one {
                Permission::InputMonitoring => "Hyper can't hear the dictation key",
                Permission::Accessibility => "Hyper can't paste your words",
                Permission::Microphone => "Hyper can't hear you",
            }
            .to_owned(),
            match one {
                Permission::Microphone => "Microphone access is off for HyperMe.".to_owned(),
                Permission::Accessibility if long => format!("{} is off.", writing.name),
                other => format!("{} is off for HyperMe.", other.shown(writing)),
            },
        ),
        several if long && missing.has(Permission::Accessibility) => (
            format!("HyperMe needs {} permissions", several.len()),
            format!("{} and {} more", writing.name, several.len() - 1),
        ),
        several => (
            format!("HyperMe needs {} permissions", several.len()),
            several
                .iter()
                .map(|p| p.shown(writing))
                .collect::<Vec<_>>()
                .join(", "),
        ),
    };
    Some(AlertView {
        title,
        detail,
        action: "Fix".to_owned(),
        link: Some(SETUP_LINK.to_owned()),
        copy: None,
        later: None,
    })
}

/// The card when a meeting cannot start because the microphone is off for HyperMe (spec 1293, 6.5):
/// the same words, with a button that opens `page`, that of the microphone in System Settings.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn meeting_card(page: &str) -> Option<AlertView> {
    let card = card(Missing(Permission::Microphone.bit()))?;
    Some(AlertView {
        action: "Open System Settings".to_owned(),
        link: Some(page.to_owned()),
        ..card
    })
}

/// What is missing now, for Setup check and the check after a dictation. Empty unless the watch
/// found something at launch, so a Mac with every permission pays one atomic read.
static MISSING: AtomicU8 = AtomicU8::new(0);

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn missing_now() -> Missing {
    Missing(MISSING.load(Ordering::Relaxed))
}

fn set_missing(missing: Missing) {
    MISSING.store(missing.0, Ordering::Relaxed);
}

/// Whether the watch runs at launch: not when the walkthrough opened (it shows the same
/// permissions), nor in a test copy, whose card would rise on the owner's screen (AC-8).
pub fn should_watch(walkthrough_opened: bool, test_copy: bool) -> bool {
    !walkthrough_opened && !test_copy
}

/// The line `permissions.log` gets at every launch (T-8 AC-4): what was missing and how HyperMe
/// showed it, `launch missing=<names or none> shown=<walkthrough, notice or none>`. The update
/// test reads it after an update, where a missing permission must never be a silent key (#692).
/// Names only, no user data.
pub fn launch_line(missing: Missing, walkthrough_opened: bool, watching: bool) -> String {
    let names = missing.list();
    let missing = if names.is_empty() {
        "none".to_owned()
    } else {
        names.iter().map(|p| p.name()).collect::<Vec<_>>().join(",")
    };
    let shown = if names.is_empty() {
        "none"
    } else if walkthrough_opened {
        "walkthrough"
    } else if watching {
        "notice"
    } else {
        "none"
    };
    format!("launch missing={missing} shown={shown}")
}

/// Where the readings come from: the real checks, or a fake in the tests.
pub trait Permissions {
    fn read(&mut self) -> Reading;
}

/// What the watch shows: the card on Hyper, or a fake in the tests.
pub trait Notice {
    /// The card rises (at launch) or, when `update`, replaces the one still on screen.
    fn show(&mut self, card: AlertView, update: bool);
    /// Everything is back: the card leaves if it is still on screen.
    fn clear(&mut self);
}

/// The watch: one reading; nothing more when everything is granted. Otherwise the card, and a new
/// reading after each `wait` until nothing is missing, when the card leaves and the watch ends.
pub fn watch(permissions: &mut impl Permissions, notice: &mut impl Notice, mut wait: impl FnMut()) {
    let mut missing = Missing::of(permissions.read());
    if missing.none() {
        return;
    }
    set_missing(missing);
    if let Some(card) = card(missing) {
        notice.show(card, false);
    }
    loop {
        wait();
        let now = Missing::of(permissions.read());
        if now == missing {
            continue;
        }
        missing = now;
        set_missing(missing);
        match card(missing) {
            Some(card) => notice.show(card, true),
            None => {
                notice.clear();
                return;
            }
        }
    }
}

/// Set when a dictation ended while Accessibility was known missing; taken at Idle.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
static DUE: AtomicBool = AtomicBool::new(false);

/// A dictation ended (pasted or copied): one atomic read, after the dictation, never on the
/// key-down path.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn dictation_ended() {
    if missing_now().has(Permission::Accessibility) {
        DUE.store(true, Ordering::Relaxed);
    }
}

/// At Idle after that dictation (AC-6): the card again when Accessibility is still missing,
/// since the paste could not happen. Once per dictation.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn take_due() -> Option<AlertView> {
    if DUE.swap(false, Ordering::Relaxed) {
        again_after_dictation(missing_now())
    } else {
        None
    }
}

fn again_after_dictation(missing: Missing) -> Option<AlertView> {
    if missing.has(Permission::Accessibility) {
        card(missing)
    } else {
        None
    }
}

#[cfg(target_os = "macos")]
pub mod mac {
    //! The real checks and the card on Hyper.

    use std::sync::atomic::Ordering;

    use hyperme_platform::hotkey::macos::KeyProbe;
    use hyperme_platform::permissions as checks;
    use tauri::AppHandle;

    use super::{AlertView, CARD_KEY, Notice, Permissions, RECHECK, Reading};
    use crate::pill::{Card, OwnCard};

    /// The real checks. Input Monitoring at launch is macOS's own answer (the preflight): the
    /// lag it has after a grant only happens inside a process that was running at the time. Later
    /// readings also count a key that reached HyperMe, since the preflight may stay no after a
    /// grant until HyperMe restarts.
    #[derive(Default)]
    struct Real {
        probe: Option<KeyProbe>,
    }

    impl Permissions for Real {
        fn read(&mut self) -> Reading {
            let preflight = checks::input_monitoring();
            // Only while Input Monitoring is missing: a listen-only tap that notes the first key
            // that reaches HyperMe, then ends. The dictation key's own tap is untouched. Started
            // once: creating a tap may bring up macOS's prompt where it never asked, so one that
            // could not be created is not tried again (review of PR 762); the card then waits for
            // the reopen it asks for.
            if !preflight && self.probe.is_none() {
                self.probe = Some(hyperme_platform::hotkey::macos::watch_for_a_key());
            }
            let key_seen = self
                .probe
                .as_ref()
                .is_some_and(|p| p.seen.load(Ordering::Relaxed));
            Reading {
                accessibility: checks::accessibility(),
                input_monitoring: preflight || key_seen,
                microphone_blocked: matches!(
                    checks::microphone(),
                    checks::MicrophoneAccess::Denied | checks::MicrophoneAccess::Restricted
                ),
            }
        }
    }

    struct OnHyper(AppHandle);

    impl Notice for OnHyper {
        fn show(&mut self, card: AlertView, update: bool) {
            if update {
                crate::runtime::replace_own_card(&self.0, CARD_KEY, Card::Alert(card));
            } else {
                rise(&self.0, card);
            }
        }

        fn clear(&mut self) {
            crate::runtime::withdraw_own_card(&self.0, CARD_KEY);
        }
    }

    /// The card for a meeting when macOS says that the microphone is off for HyperMe; `None` when it
    /// is on or was never asked for. Only reads.
    pub fn microphone_off() -> Option<AlertView> {
        let off = matches!(
            checks::microphone(),
            checks::MicrophoneAccess::Denied | checks::MicrophoneAccess::Restricted
        );
        super::meeting_card(checks::settings_url("microphone").filter(|_| off)?)
    }

    /// Whether to watch at launch, for this process's test-copy verdict.
    pub(super) fn should_watch_now(walkthrough_opened: bool) -> bool {
        super::should_watch(walkthrough_opened, crate::install::running_test_copy())
    }

    /// The card rises on its own (spec 391, R-30), held while the sheet is open.
    pub fn rise(app: &AppHandle, card: AlertView) {
        crate::runtime::rise_on_its_own(app, Card::Alert(card), OwnCard::alert(CARD_KEY));
    }

    /// At launch, after the walkthrough decided: nothing when it opened (it shows the same
    /// permissions, and a test copy never opens it unless asked) or in a test copy (AC-8).
    pub fn start(app: &AppHandle, walkthrough_opened: bool) {
        // T-8 AC-4: one line at launch, from macOS's own answers (no prompt, no tap).
        let at_launch = Reading {
            accessibility: checks::accessibility(),
            input_monitoring: checks::input_monitoring(),
            microphone_blocked: matches!(
                checks::microphone(),
                checks::MicrophoneAccess::Denied | checks::MicrophoneAccess::Restricted
            ),
        };
        crate::walkthrough::append_permissions(
            &crate::runtime::log_folder(app),
            &super::launch_line(
                super::Missing::of(at_launch),
                walkthrough_opened,
                should_watch_now(walkthrough_opened),
            ),
        );
        if !should_watch_now(walkthrough_opened) {
            return;
        }
        let app = app.clone();
        let _ = std::thread::Builder::new()
            .name("hyperme-permissions".to_owned())
            .spawn(move || {
                super::watch(&mut Real::default(), &mut OnHyper(app), || {
                    std::thread::sleep(RECHECK);
                });
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Spec 1293 AC-36 (6.5): a meeting without the microphone says what is off and opens its page.
    #[test]
    fn a_meeting_says_that_the_microphone_is_off() {
        let card = super::meeting_card("x-apple.systempreferences:mic").unwrap();
        assert_eq!(card.detail, "Microphone access is off for HyperMe.");
        assert_eq!(card.action, "Open System Settings");
        assert_eq!(card.link.as_deref(), Some("x-apple.systempreferences:mic"));
    }

    /// #788 AC-6: at launch the notice follows the process's test-copy verdict: a test copy never
    /// watches, the installed app does when the walkthrough did not open.
    #[cfg(target_os = "macos")]
    #[test]
    fn the_notice_at_launch_follows_the_test_copy_verdict() {
        {
            let _forced = crate::install::forced::test_copy(true);
            assert!(!mac::should_watch_now(false));
        }
        // #847, T-1 AC-2: the dev app never watches either.
        {
            let _forced = crate::install::forced::kind(crate::install::Kind::DevApp);
            assert!(!mac::should_watch_now(false));
        }
        let _forced = crate::install::forced::test_copy(false);
        assert!(mac::should_watch_now(false));
        assert!(!mac::should_watch_now(true));
    }

    /// T-8 AC-4: the launch line names what is missing and how it was shown; a missing
    /// permission shown by nothing reads `shown=none`, which the update test turns red.
    #[test]
    fn the_launch_line_names_the_missing_and_how_it_was_shown() {
        let missing = Missing::of(Reading {
            accessibility: false,
            input_monitoring: false,
            microphone_blocked: false,
        });
        assert_eq!(
            launch_line(missing, true, false),
            "launch missing=Input Monitoring,Accessibility shown=walkthrough"
        );
        assert_eq!(
            launch_line(missing, false, true),
            "launch missing=Input Monitoring,Accessibility shown=notice"
        );
        assert_eq!(
            launch_line(missing, false, false),
            "launch missing=Input Monitoring,Accessibility shown=none"
        );
        assert_eq!(
            launch_line(Missing::of(granted()), false, true),
            "launch missing=none shown=none"
        );
    }

    fn granted() -> Reading {
        Reading {
            accessibility: true,
            input_monitoring: true,
            microphone_blocked: false,
        }
    }

    /// Readings given in turn; the last repeats. Counts how often it was read.
    struct Fake {
        readings: Vec<Reading>,
        reads: usize,
    }

    impl Fake {
        fn new(readings: Vec<Reading>) -> Self {
            Fake { readings, reads: 0 }
        }
    }

    impl Permissions for Fake {
        fn read(&mut self) -> Reading {
            let reading = self.readings[self.reads.min(self.readings.len() - 1)];
            self.reads += 1;
            reading
        }
    }

    #[derive(Default)]
    struct Shown {
        shows: Vec<(AlertView, bool)>,
        clears: usize,
    }

    impl Notice for Shown {
        fn show(&mut self, card: AlertView, update: bool) {
            self.shows.push((card, update));
        }
        fn clear(&mut self) {
            self.clears += 1;
        }
    }

    /// Runs the watch with at most `waits` waits; a watch still going after that panics.
    fn run(readings: Vec<Reading>, waits: usize) -> (Fake, Shown) {
        let mut fake = Fake::new(readings);
        let mut shown = Shown::default();
        let mut left = waits;
        watch(&mut fake, &mut shown, || {
            assert!(left > 0, "the watch did not end");
            left -= 1;
        });
        (fake, shown)
    }

    /// AC-1: Input Monitoring alone: one card naming it, whose button opens Setup check.
    #[test]
    fn input_monitoring_alone_names_it() {
        let missing = Missing::of(Reading {
            input_monitoring: false,
            ..granted()
        });
        let card = card(missing).unwrap();
        assert_eq!(card.title, "Hyper can't hear the dictation key");
        assert_eq!(card.detail, "Input Monitoring is off for HyperMe.");
        assert_eq!(card.action, "Fix");
        assert_eq!(card.link.as_deref(), Some(SETUP_LINK));
        assert!(card.copy.is_none());
    }

    /// AC-1: Accessibility alone.
    #[test]
    fn accessibility_alone_names_it() {
        let missing = Missing::of(Reading {
            accessibility: false,
            ..granted()
        });
        let card = card_with(missing, permission_names::writing_on((26, 0))).unwrap();
        assert_eq!(card.title, "Hyper can't paste your words");
        assert_eq!(card.detail, "Accessibility is off for HyperMe.");
    }

    /// AC-1: a denied or restricted microphone counts; never asked does not.
    #[test]
    fn a_blocked_microphone_is_named() {
        let card = card(Missing::of(Reading {
            microphone_blocked: true,
            ..granted()
        }))
        .unwrap();
        assert_eq!(card.title, "Hyper can't hear you");
        assert_eq!(card.detail, "Microphone access is off for HyperMe.");
    }

    /// AC-2: several missing: one card naming each, Input Monitoring first.
    #[test]
    fn several_missing_make_one_card() {
        let before = permission_names::writing_on((26, 0));
        let all = Missing::of(Reading {
            accessibility: false,
            input_monitoring: false,
            microphone_blocked: true,
        });
        let three = card_with(all, before).unwrap();
        assert_eq!(three.title, "HyperMe needs 3 permissions");
        assert_eq!(three.detail, "Input Monitoring, Accessibility, Microphone");
        let two = Missing::of(Reading {
            accessibility: false,
            input_monitoring: false,
            microphone_blocked: false,
        });
        let two = card_with(two, before).unwrap();
        assert_eq!(two.title, "HyperMe needs 2 permissions");
        assert_eq!(two.detail, "Input Monitoring, Accessibility");
    }

    /// AC-2: the watch shows one card for several missing, not one per permission.
    #[test]
    fn the_watch_shows_one_card_for_several() {
        let none = Reading {
            accessibility: false,
            input_monitoring: false,
            microphone_blocked: true,
        };
        let (_, shown) = run(vec![none, granted()], 1);
        assert_eq!(shown.shows.len(), 1);
    }

    /// AC-8: no watch, so no card, in a test copy or when the walkthrough opened.
    #[test]
    fn no_watch_in_a_test_copy_or_with_the_walkthrough() {
        assert!(should_watch(false, false));
        assert!(!should_watch(false, true));
        assert!(!should_watch(true, false));
    }

    /// Every card fits the alert's one line of detail and its title line (about 46 characters
    /// at the callout size, `pill::text_lines`).
    #[test]
    fn every_card_fits_its_lines() {
        for version in [(27, 2), (27, 3)] {
            for bits in 1..8u8 {
                let writing = permission_names::writing_on(version);
                let card = card_with(Missing(bits), writing).unwrap();
                assert_eq!(crate::pill::text_lines(&card.detail), 1, "{}", card.detail);
                assert!(card.title.chars().count() <= 36, "{}", card.title);
                // #1550: the name this macOS uses.
                assert_eq!(
                    card.detail.contains(writing.name),
                    Missing(bits).has(Permission::Accessibility),
                    "{}",
                    card.detail
                );
            }
        }
    }

    /// AC-3: everything granted: one reading, no card, no wait, nothing left running.
    #[test]
    fn all_granted_shows_nothing_and_stops() {
        let (fake, shown) = run(vec![granted()], 0);
        assert_eq!(fake.reads, 1);
        assert!(shown.shows.is_empty());
        assert_eq!(shown.clears, 0);
    }

    /// AC-4: granted while running: the card leaves and the watch ends; the reading in between,
    /// with nothing changed, shows nothing new.
    #[test]
    fn a_grant_while_running_clears_the_card() {
        let off = Reading {
            input_monitoring: false,
            ..granted()
        };
        let (fake, shown) = run(vec![off, off, granted()], 2);
        assert_eq!(fake.reads, 3);
        assert_eq!(shown.shows.len(), 1);
        assert!(!shown.shows[0].1, "the first card rises, not an update");
        assert_eq!(shown.clears, 1);
    }

    /// AC-4: one of two granted: the card on screen is updated to the one still missing, not a
    /// second card.
    #[test]
    fn one_of_two_granted_updates_the_card() {
        let both = Reading {
            accessibility: false,
            input_monitoring: false,
            microphone_blocked: false,
        };
        let one = Reading {
            input_monitoring: false,
            ..granted()
        };
        let (_, shown) = run(vec![both, one, granted()], 2);
        assert_eq!(shown.shows.len(), 2);
        assert!(shown.shows[1].1, "an update of the card on screen");
        assert_eq!(shown.shows[1].0.title, "Hyper can't hear the dictation key");
        assert_eq!(shown.clears, 1);
    }

    /// AC-6: after a dictation the card comes back only when Accessibility is known missing.
    #[test]
    fn after_a_dictation_only_a_missing_accessibility_brings_the_card_back() {
        let only = |reading| again_after_dictation(Missing::of(reading));
        assert!(only(granted()).is_none());
        assert!(
            only(Reading {
                input_monitoring: false,
                ..granted()
            })
            .is_none()
        );
        assert_eq!(
            only(Reading {
                accessibility: false,
                ..granted()
            })
            .unwrap()
            .title,
            "Hyper can't paste your words"
        );
    }
}
