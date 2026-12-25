//! The "Check for updates…" line in the menu (docs/RELEASING.md). Pure, so every state and what a
//! click does is tested without a window or a network; `updater.rs` runs the checks with Tauri's
//! updater plugin on macOS.
//!
//! HyperMe checks only when the user clicks, and installs only when they click again: nothing
//! leaves the Mac on its own, and nothing is replaced behind their back.
//!
//! While a meeting is open an update neither replaces the app nor restarts it (spec 1293, R-17):
//! each of those two steps begins as [`State::Waiting`], and [`goes_on`] says when it is done.

use hyperme_core::meeting;
use hyperme_core::meeting_recorder::Shown;

/// Where the update stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum State {
    /// Nothing checked yet, or the last check is over.
    Idle,
    Checking,
    UpToDate,
    /// A signed update to this version is ready to download.
    Available(String),
    /// Downloading, with the share done when the size is known.
    Downloading(Option<u8>),
    /// The user pressed Install, and this step waits for a meeting to close (spec 1293, R-17).
    /// Until [`Next::Install`] is done the app on disk is as it was.
    Waiting(Next),
    /// Downloaded and verified; HyperMe restarts into it.
    Installing,
    /// Installed, but the restart into it was cancelled (#375, AC-8): it applies on the next
    /// start.
    Installed,
    /// The check or the install failed; the reason is short and never holds a key.
    Failed(String),
    /// A test copy: it never checks for, downloads or installs an update, so it can never
    /// replace a bundle or restart into one beside the installed app (#750).
    TestCopy,
}

/// What is left of an install that was pressed, once it is downloaded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Next {
    /// Replace the app on disk.
    Install,
    /// Restart into the one that was installed.
    Restart,
}

/// One line of the menu: its text and whether a click does anything.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub text: String,
    pub enabled: bool,
}

/// What a click on the line asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Check,
    Install,
    Nothing,
}

/// The menu line for a state.
pub fn line(state: &State) -> Line {
    let (text, enabled) = match state {
        State::Idle => ("Check for updates…".to_owned(), true),
        State::Checking => ("Checking for updates…".to_owned(), false),
        State::UpToDate => (
            format!("HyperMe {} is up to date", env!("CARGO_PKG_VERSION")),
            true,
        ),
        State::Available(version) => (format!("Install HyperMe {version} and restart"), true),
        State::Downloading(Some(percent)) => (format!("Downloading update… {percent}%"), false),
        State::Downloading(None) => ("Downloading update…".to_owned(), false),
        // Proposed (#1489): the words are the owner's to choose.
        State::Waiting(_) => ("The update waits until the meeting ends".to_owned(), false),
        State::Installing => ("Installing update…".to_owned(), false),
        State::Installed => (
            "Update installed: it applies on the next start".to_owned(),
            false,
        ),
        State::Failed(why) => (format!("Update failed: {why}. Try again"), true),
        State::TestCopy => ("Updates are off in a test copy".to_owned(), false),
    };
    Line { text, enabled }
}

/// What a click does in a state. A click on "up to date" or a failure checks again.
pub fn on_click(state: &State) -> Action {
    match state {
        State::Idle | State::UpToDate | State::Failed(_) => Action::Check,
        State::Available(_) => Action::Install,
        State::Checking
        | State::Downloading(_)
        | State::Waiting(_)
        | State::Installing
        | State::Installed
        | State::TestCopy => Action::Nothing,
    }
}

/// Whether a meeting is open for an update (R-17), given what the recorder shows. "Transcribe?"
/// counts: a yes to it starts the recording, and it goes by itself when nobody answers.
pub fn meeting_open(shown: Option<&Shown>) -> bool {
    shown.is_some_and(|shown| shown.recording || shown.state == meeting::State::Asked)
}

/// The step to do now. `None` while a meeting is open, and when nothing waits: only a press on
/// Install makes something wait.
pub fn goes_on(state: &State, meeting_open: bool) -> Option<Next> {
    match state {
        State::Waiting(next) if !meeting_open => Some(*next),
        _ => None,
    }
}

/// Where the update stands from the moment this step is done, so no other call does it again.
pub fn doing(next: Next) -> State {
    match next {
        Next::Install => State::Installing,
        Next::Restart => State::Installed,
    }
}

/// Where it stands when HyperMe quits, which also closes the meeting: nothing waits any more, so
/// the quit neither replaces the app nor becomes a restart. `None` when nothing waited.
pub fn on_quit(state: &State) -> Option<State> {
    match state {
        State::Waiting(Next::Install) => Some(State::Idle),
        State::Waiting(Next::Restart) => Some(State::Installed),
        _ => None,
    }
}

/// The share downloaded so far, from the bytes so far and the total when the server sent one.
pub fn percent(done: u64, total: Option<u64>) -> Option<u8> {
    let total = total.filter(|t| *t > 0)?;
    let share = u128::from(done.min(total)) * 100 / u128::from(total);
    Some(u8::try_from(share).unwrap_or(100))
}

/// A short reason for the menu, from the updater's error text: the first line, at most 60
/// characters, so a long error never widens the menu.
pub fn short_reason(error: &str) -> String {
    let first = error.lines().next().unwrap_or("").trim();
    if first.is_empty() {
        return "unknown error".to_owned();
    }
    let mut chars = first.chars();
    let short: String = chars.by_ref().take(60).collect();
    if chars.next().is_some() {
        format!("{short}…")
    } else {
        short
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// AC-1: the menu offers a check, and a click on it checks.
    #[test]
    fn idle_offers_a_check() {
        let line = line(&State::Idle);
        assert_eq!(line.text, "Check for updates…");
        assert!(line.enabled);
        assert_eq!(on_click(&State::Idle), Action::Check);
    }

    /// AC-2: while checking, downloading or installing, the line is disabled and a click does
    /// nothing, so one click never starts two downloads.
    #[test]
    fn busy_states_ignore_clicks() {
        for state in [
            State::Checking,
            State::Downloading(Some(40)),
            State::Downloading(None),
            State::Installing,
        ] {
            assert!(!line(&state).enabled, "{state:?}");
            assert_eq!(on_click(&state), Action::Nothing, "{state:?}");
        }
        assert_eq!(
            line(&State::Downloading(Some(40))).text,
            "Downloading update… 40%"
        );
    }

    /// AC-3: an update is installed only after a second click that names the version.
    #[test]
    fn an_update_waits_for_a_click() {
        let state = State::Available("0.2.0".into());
        assert_eq!(line(&state).text, "Install HyperMe 0.2.0 and restart");
        assert_eq!(on_click(&state), Action::Install);
    }

    /// AC-4: "up to date" names the running version; a failure says why; both check again.
    #[test]
    fn up_to_date_and_failure_check_again() {
        let up = line(&State::UpToDate);
        assert!(up.text.contains(env!("CARGO_PKG_VERSION")));
        assert_eq!(on_click(&State::UpToDate), Action::Check);
        let failed = State::Failed("no network".into());
        assert_eq!(line(&failed).text, "Update failed: no network. Try again");
        assert_eq!(on_click(&failed), Action::Check);
    }

    /// #375, AC-8 (owner, 7 December 2026: "if you cancel, the update waits for the next quit"):
    /// an installed update whose restart was cancelled says so, and a click never installs or
    /// asks again.
    #[test]
    fn an_installed_update_waits_for_the_next_start() {
        let line = line(&State::Installed);
        assert_eq!(line.text, "Update installed: it applies on the next start");
        assert!(!line.enabled);
        assert_eq!(on_click(&State::Installed), Action::Nothing);
    }

    fn shown(state: meeting::State, recording: bool) -> Shown {
        Shown {
            state,
            recording,
            meeting: None,
            card: None,
        }
    }

    /// Spec 1293 AC-8 (R-17): a meeting is open from its card until its last stream closes, so
    /// also while it is closing. With Meetings off nothing is shown, and none is.
    #[test]
    fn a_meeting_is_open_from_its_card_to_its_last_stream() {
        use meeting::{State, Why};
        for (state, recording, open) in [
            (State::Idle, false, false),
            (State::Asked, false, true),
            (State::Recording, true, true),
            (State::Closing, true, true),
            (State::Closed(Why::Stopped), true, true),
            (State::Closed(Why::Stopped), false, false),
        ] {
            let shown = shown(state, recording);
            assert_eq!(meeting_open(Some(&shown)), open, "{shown:?}");
        }
        assert!(!meeting_open(None));
    }

    /// Spec 1293 AC-8 (R-17): neither step is done while a meeting is open, however many come one
    /// after another; each is done once when none is, and with none it does not wait at all.
    #[test]
    fn an_update_waits_for_every_meeting() {
        for (next, done) in [
            (Next::Install, State::Installing),
            (Next::Restart, State::Installed),
        ] {
            let waiting = State::Waiting(next);
            // Two meetings: the second one's card is up when the first closes.
            for _ in 0..2 {
                assert_eq!(goes_on(&waiting, true), None);
            }
            assert_eq!(goes_on(&waiting, false), Some(next));
            assert_eq!(doing(next), done);
            assert_eq!(goes_on(&done, false), None, "not twice");
        }
    }

    /// Spec 1293 AC-8 (R-17): a meeting that closes installs nothing the user did not press, and
    /// does not ask again for a restart that was cancelled in Home (#375, AC-8).
    #[test]
    fn a_meeting_that_closes_starts_no_update() {
        for state in [
            State::Idle,
            State::Available("9.9.9".into()),
            State::Downloading(None),
            State::Installed,
            State::Failed("no network".into()),
            State::TestCopy,
        ] {
            assert_eq!(goes_on(&state, false), None, "{state:?}");
        }
    }

    /// Spec 1293 AC-8 (R-17): the menu says why it waits, and a click does nothing.
    #[test]
    fn a_waiting_update_says_why() {
        for next in [Next::Install, Next::Restart] {
            let state = State::Waiting(next);
            let line = line(&state);
            assert_eq!(line.text, "The update waits until the meeting ends");
            assert!(!line.enabled);
            assert_eq!(on_click(&state), Action::Nothing);
        }
    }

    /// Spec 1293 AC-8 (R-17): a quit closes the meeting, and that close must not go on with the
    /// update: the app stays as it is on disk, and HyperMe does not come back.
    #[test]
    fn a_quit_lets_go_of_what_waits() {
        for next in [Next::Install, Next::Restart] {
            let left = on_quit(&State::Waiting(next)).expect("it waited");
            assert_eq!(goes_on(&left, false), None, "{next:?}");
        }
        assert_eq!(on_quit(&State::Installing), None);
    }

    /// #750 AC-2: a test copy's line says updates are off, and a click never checks or installs.
    #[test]
    fn a_test_copy_never_checks_or_installs() {
        let line = line(&State::TestCopy);
        assert_eq!(line.text, "Updates are off in a test copy");
        assert!(!line.enabled);
        assert_eq!(on_click(&State::TestCopy), Action::Nothing);
    }

    #[test]
    fn percent_needs_a_total_and_stays_in_range() {
        assert_eq!(percent(50, Some(200)), Some(25));
        assert_eq!(percent(300, Some(200)), Some(100));
        assert_eq!(percent(10, None), None);
        assert_eq!(percent(10, Some(0)), None);
        assert_eq!(percent(u64::MAX, Some(u64::MAX)), Some(100));
    }

    #[test]
    fn reasons_are_short_and_one_line() {
        assert_eq!(short_reason("timed out\nmore detail"), "timed out");
        assert_eq!(short_reason("  "), "unknown error");
        let long = "x".repeat(80);
        let short = short_reason(&long);
        assert_eq!(short.chars().count(), 61);
        assert!(short.ends_with('…'));
    }

    /// AC-5: updates come only over HTTPS from the newest GitHub release, are verified against
    /// a minisign public key, and the signature must name the version announced, so an old
    /// signed build cannot be passed off as a new one.
    #[test]
    fn updater_config_is_locked_down() {
        let conf: serde_json::Value =
            serde_json::from_str(include_str!("../tauri.conf.json")).expect("tauri.conf.json");
        let updater = &conf["plugins"]["updater"];
        assert_eq!(
            updater["endpoints"],
            serde_json::json!([
                "https://github.com/AndresHG/hyperme/releases/latest/download/latest.json"
            ])
        );
        assert_eq!(updater["requireSignedVersion"], true);
        assert!(updater.get("dangerousInsecureTransportProtocol").is_none());
        assert!(updater.get("allowDowngrades").is_none());
        let pubkey = updater["pubkey"].as_str().expect("pubkey");
        let decoded = decode_base64(pubkey).expect("pubkey is base64");
        let text = String::from_utf8(decoded).expect("pubkey is text");
        assert!(
            text.starts_with("untrusted comment: minisign public key"),
            "{text}"
        );
        // The version comes from Cargo.toml only, so the two can never disagree.
        assert!(conf.get("version").is_none());
    }

    /// Standard base64, enough for the test; no crate for it.
    fn decode_base64(text: &str) -> Option<Vec<u8>> {
        const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut bits = 0u32;
        let mut count = 0;
        let mut out = Vec::new();
        for byte in text.trim().bytes().filter(|b| *b != b'=') {
            let value = ALPHABET.iter().position(|a| *a == byte)?;
            bits = (bits << 6) | u32::try_from(value).ok()?;
            count += 6;
            if count >= 8 {
                count -= 8;
                out.push(u8::try_from((bits >> count) & 0xff).ok()?);
            }
        }
        Some(out)
    }
}
