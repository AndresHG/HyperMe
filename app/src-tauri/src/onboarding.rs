//! The first-launch walkthrough (spec R-27, docs/UX.md "Onboarding"): five short screens in one
//! window, each tested before Next lights up. This file holds the rules, pure and tested; the
//! window and its checks are in `walkthrough.rs` and `app/web/src/onboarding/`.

use serde::Deserialize;

/// The screens, in order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum Step {
    Welcome,
    Microphone,
    /// Accessibility to paste, and Input Monitoring to see the hotkey.
    Permissions,
    Keys,
    Try,
}

#[cfg(test)]
const STEPS: [Step; 5] = [
    Step::Welcome,
    Step::Microphone,
    Step::Permissions,
    Step::Keys,
    Step::Try,
];

/// What has been tested so far. Each flag is set only by a real test, never by the user saying
/// so (R-27: "test each before saying it is ready").
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, specta::Type)]
pub struct Checks {
    /// A live level above silence came from the microphone.
    pub microphone: bool,
    pub accessibility: bool,
    pub input_monitoring: bool,
    /// The speech key passed Test.
    pub speech_key: bool,
    /// The cleanup key passed Test.
    pub cleanup_key: bool,
    /// A dictation was pasted in the Try it box.
    pub tried: bool,
}

/// Whether Next (or Done, on the last screen) may light up.
pub fn can_continue(step: Step, checks: &Checks) -> bool {
    match step {
        Step::Welcome => true,
        Step::Microphone => checks.microphone,
        Step::Permissions => checks.accessibility && checks.input_monitoring,
        Step::Keys => checks.speech_key && checks.cleanup_key,
        Step::Try => checks.tried,
    }
}

/// [`can_continue`] for a copy that listens to the dictation key or not. A copy that does not
/// (a test copy without `HYPERME_DEV_KEYS=1`, #842, T-1) can never paste a dictation in the Try it
/// box, so Done is ready there without one; its page says why (#849 AC-1, card #850). Every
/// other screen, and every copy that listens, is exactly [`can_continue`].
pub fn can_continue_for(step: Step, checks: &Checks, listens_to_keys: bool) -> bool {
    can_continue(step, checks) || (step == Step::Try && !listens_to_keys)
}

/// The screen after `step`, if any.
#[cfg(test)]
fn next(step: Step) -> Option<Step> {
    let index = STEPS.iter().position(|s| *s == step)?;
    STEPS.get(index + 1).copied()
}

/// What HyperMe knows at launch without asking anything: the permissions and whether each key is
/// stored. The walkthrough opens when any is missing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AtLaunch {
    pub accessibility: bool,
    pub input_monitoring: bool,
    pub speech_key_saved: bool,
    pub cleanup_key_saved: bool,
}

pub fn should_open(at_launch: &AtLaunch) -> bool {
    !(at_launch.accessibility
        && at_launch.input_monitoring
        && at_launch.speech_key_saved
        && at_launch.cleanup_key_saved)
}

/// The screen the walkthrough opens on when HyperMe starts or is opened again, or `None` to keep
/// it closed. `resume` is the screen it was on when HyperMe quit before Done: by "Relaunch
/// HyperMe", by macOS's "Quit & Reopen" after a permission is granted, or by anything else. A
/// test copy opens it only when asked (`HYPERME_WALKTHROUGH`).
pub fn launch_step(
    resume: Option<Step>,
    needed: bool,
    test_copy: bool,
    asked: bool,
) -> Option<Step> {
    if test_copy && !asked {
        return None;
    }
    resume.or(needed.then_some(Step::Welcome))
}

/// What HyperMe shows when it is opened again while it runs: a Dock click, `open`, a
/// double-click in Finder (#1028).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub enum Reopen {
    /// The walkthrough on this screen, while setup is unfinished.
    Walkthrough(Step),
    /// Home brought to the front as the user left it: its page, an open correction or sheet.
    HomeAsLeft,
    /// Home opened at its home page, when it was closed.
    Home,
}

/// `step` is [`launch_step`]'s answer for a reopen; `home_open` whether Home's window exists.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn reopen(step: Option<Step>, home_open: bool) -> Reopen {
    match step {
        Some(step) => Reopen::Walkthrough(step),
        None if home_open => Reopen::HomeAsLeft,
        None => Reopen::Home,
    }
}

impl Step {
    /// The screen's name in the page and in the resume file.
    pub fn name(self) -> &'static str {
        match self {
            Step::Welcome => "welcome",
            Step::Microphone => "microphone",
            Step::Permissions => "permissions",
            Step::Keys => "keys",
            Step::Try => "try",
        }
    }

    pub fn from_name(name: &str) -> Option<Step> {
        [
            Step::Welcome,
            Step::Microphone,
            Step::Permissions,
            Step::Keys,
            Step::Try,
        ]
        .into_iter()
        .find(|s| s.name() == name.trim())
    }
}

/// The app bundle to reopen for "Relaunch HyperMe": `/Users/me/Applications/HyperMe.app` for
/// `/Users/me/Applications/HyperMe.app/Contents/MacOS/hyperme`. `None` for a bare binary, which
/// macOS ties to its terminal: then the terminal itself has to be quit and reopened.
pub fn bundle_of(executable: &std::path::Path) -> Option<std::path::PathBuf> {
    let text = executable.to_str()?;
    let end = text.find(".app/Contents/MacOS/")?;
    Some(std::path::PathBuf::from(&text[..end + ".app".len()]))
}

/// A level from the meter counts as the microphone working above this (0 to 1, on the meter's
/// dB scale: about -38 dBFS, quiet speech).
#[cfg(target_os = "macos")]
pub const HEARD_LEVEL: f32 = 0.25;

#[cfg(test)]
mod tests {
    use super::*;

    fn all() -> Checks {
        Checks {
            microphone: true,
            accessibility: true,
            input_monitoring: true,
            speech_key: true,
            cleanup_key: true,
            tried: true,
        }
    }

    /// R-27: no screen after Welcome lets the user go on until its test has passed.
    #[test]
    fn each_screen_waits_for_its_test() {
        let none = Checks::default();
        assert!(can_continue(Step::Welcome, &none));
        for step in [Step::Microphone, Step::Permissions, Step::Keys, Step::Try] {
            assert!(
                !can_continue(step, &none),
                "{step:?} continued with nothing tested"
            );
            assert!(
                can_continue(step, &all()),
                "{step:?} blocked with everything tested"
            );
        }
    }

    /// Half a screen's tests are not enough.
    #[test]
    fn every_check_on_a_screen_is_needed() {
        let mut checks = all();
        checks.input_monitoring = false;
        assert!(!can_continue(Step::Permissions, &checks));
        let mut checks = all();
        checks.cleanup_key = false;
        assert!(!can_continue(Step::Keys, &checks));
        let mut checks = all();
        checks.accessibility = false;
        assert!(!can_continue(Step::Permissions, &checks));
    }

    /// After "Relaunch HyperMe", the walkthrough comes back on the screen it was on.
    #[test]
    fn steps_round_trip_through_their_names() {
        for step in STEPS {
            assert_eq!(Step::from_name(step.name()), Some(step));
        }
        assert_eq!(Step::from_name(" permissions\n"), Some(Step::Permissions));
        assert_eq!(Step::from_name("done"), None);
    }

    #[test]
    fn relaunch_reopens_the_bundle_not_the_binary() {
        use std::path::Path;
        assert_eq!(
            bundle_of(Path::new(
                "/Users/me/Applications/HyperMe.app/Contents/MacOS/hyperme"
            )),
            Some(Path::new("/Users/me/Applications/HyperMe.app").to_path_buf())
        );
        assert_eq!(
            bundle_of(Path::new("/Users/me/Github/hyperme/target/release/hyperme")),
            None
        );
    }

    #[test]
    fn five_screens_in_order() {
        assert_eq!(STEPS.len(), 5);
        assert_eq!(next(Step::Welcome), Some(Step::Microphone));
        assert_eq!(next(Step::Keys), Some(Step::Try));
        assert_eq!(next(Step::Try), None);
    }

    /// Quit before Done, for any reason, the walkthrough comes back on the screen it was on,
    /// not on Welcome.
    #[test]
    fn comes_back_on_the_screen_it_was_on() {
        assert_eq!(
            launch_step(Some(Step::Permissions), true, false, false),
            Some(Step::Permissions)
        );
        // Everything granted and saved, but Try it not done yet.
        assert_eq!(
            launch_step(Some(Step::Try), false, false, false),
            Some(Step::Try)
        );
        assert_eq!(launch_step(None, true, false, false), Some(Step::Welcome));
        assert_eq!(launch_step(None, false, false, false), None);
    }

    /// #1028: opened again (a Dock click), HyperMe shows the walkthrough while setup is
    /// unfinished; otherwise an open Home as the user left it, and a closed Home at its home page.
    #[test]
    fn a_reopen_keeps_an_open_home_as_it_was_left() {
        assert_eq!(reopen(None, true), Reopen::HomeAsLeft);
        assert_eq!(reopen(None, false), Reopen::Home);
        assert_eq!(
            reopen(Some(Step::Keys), true),
            Reopen::Walkthrough(Step::Keys)
        );
        assert_eq!(
            reopen(Some(Step::Welcome), false),
            Reopen::Walkthrough(Step::Welcome)
        );
    }

    /// A test copy started from a build folder never opens the walkthrough on the user's
    /// screen unless asked.
    #[test]
    fn a_test_copy_opens_it_only_when_asked() {
        assert_eq!(launch_step(None, true, true, false), None);
        assert_eq!(launch_step(Some(Step::Keys), true, true, false), None);
        assert_eq!(launch_step(None, true, true, true), Some(Step::Welcome));
    }

    /// The walkthrough opens on a fresh install and whenever something it sets up is missing,
    /// and stays away once everything is in place.
    #[test]
    fn opens_only_when_something_is_missing() {
        let ready = AtLaunch {
            accessibility: true,
            input_monitoring: true,
            speech_key_saved: true,
            cleanup_key_saved: true,
        };
        assert!(!should_open(&ready));
        assert!(should_open(&AtLaunch {
            speech_key_saved: false,
            ..ready
        }));
        assert!(should_open(&AtLaunch {
            accessibility: false,
            ..ready
        }));
        assert!(should_open(&AtLaunch {
            input_monitoring: false,
            cleanup_key_saved: false,
            ..ready
        }));
    }

    /// #849 AC-1: a copy that does not listen to the dictation key finishes Try it without a
    /// dictation; every other screen still waits for its own test. A copy that listens is
    /// exactly as before: Done only after a paste.
    #[test]
    fn a_copy_that_hears_no_key_finishes_try_it_without_a_dictation() {
        let none = Checks::default();
        assert!(can_continue_for(Step::Try, &none, false));
        assert!(!can_continue_for(Step::Try, &none, true));
        let tried = Checks {
            tried: true,
            ..Checks::default()
        };
        assert!(can_continue_for(Step::Try, &tried, true));
        for step in [Step::Microphone, Step::Permissions, Step::Keys] {
            assert!(!can_continue_for(step, &none, false), "{step:?}");
            assert_eq!(
                can_continue_for(step, &all(), false),
                can_continue(step, &all()),
                "{step:?}"
            );
        }
    }
}
