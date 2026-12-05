//! Which copy of HyperMe is running: the installed HyperMe.app, or a test copy that a developer
//! or a coding session started from a build folder. Test copies run on the same Mac as the
//! installed app, so they keep their own data folder and open no window by themselves; otherwise
//! they pop the walkthrough or Home on the user's screen and read and write the user's files
//! (owner, 28 November 2026).

use std::path::Path;

/// Whether `executable` is a test copy: a bare binary outside any `.app` bundle, anything inside
/// a Cargo `target` folder, or anything under a temporary folder (scratch copies of the bundle):
/// `/tmp` or the per-user one `mktemp -d` gives (`/var/folders/<x>/<y>/T`). An app that
/// Gatekeeper runs from a randomised path (App Translocation, under that same per-user folder) is
/// still the installed app.
pub fn is_test_copy(executable: &Path) -> bool {
    let Some(text) = executable.to_str() else {
        return true;
    };
    crate::onboarding::bundle_of(executable).is_none()
        || text.contains("/target/")
        || text.starts_with("/tmp/")
        || text.starts_with("/private/tmp/")
        || per_user_temp_child(text).is_some_and(|child| child != "AppTranslocation")
}

/// The first folder under the per-user temporary folder, `/var/folders/<x>/<y>/T/<child>`, in
/// either spelling (`/var` is a link to `/private/var`); `None` for a path outside it. Only that
/// first folder decides App Translocation, so a scratch copy that merely contains an
/// `AppTranslocation` folder deeper down stays a test copy.
fn per_user_temp_child(path: &str) -> Option<&str> {
    let rest = path
        .strip_prefix("/private")
        .unwrap_or(path)
        .strip_prefix("/var/folders/")?;
    let mut parts = rest.split('/').skip(2);
    (parts.next() == Some("T")).then(|| parts.next()).flatten()
}

/// The data folder's name under `~/Library/Application Support`.
pub fn data_folder_name(test_copy: bool) -> &'static str {
    if test_copy { "HyperMe Dev" } else { "HyperMe" }
}

/// Whether this process is a test copy.
#[cfg(target_os = "macos")]
pub fn running_test_copy() -> bool {
    std::env::current_exe().map_or(true, |exe| is_test_copy(&exe))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The installed app, wherever the user put it, is not a test copy.
    #[test]
    fn the_installed_app_is_not_a_test_copy() {
        for path in [
            "/Applications/HyperMe.app/Contents/MacOS/hyperme",
            "/Users/me/Applications/HyperMe.app/Contents/MacOS/hyperme",
            "/private/var/folders/x1/abc/T/AppTranslocation/1234/d/HyperMe.app/Contents/MacOS/hyperme",
        ] {
            assert!(!is_test_copy(Path::new(path)), "{path}");
        }
    }

    /// Builds and scratch copies are test copies, bundled or not.
    #[test]
    fn builds_and_scratch_copies_are_test_copies() {
        for path in [
            "/Users/me/Github/hyperme/target/debug/hyperme",
            "/Users/me/Github/hyperme/target/release/hyperme",
            "/Users/me/Github/hyperme/target/release/bundle/HyperMe.app/Contents/MacOS/hyperme",
            "/private/tmp/claude-501/x/scratchpad/hyperme-sheet",
            "/private/tmp/claude-501/x/scratchpad/perfapp/HyperMe.app/Contents/MacOS/hyperme",
            "/tmp/HyperMe.app/Contents/MacOS/hyperme",
        ] {
            assert!(is_test_copy(Path::new(path)), "{path}");
        }
    }

    /// A bundle copied into the folder `mktemp -d` gives on macOS is a test copy, in either
    /// spelling of that folder (#523).
    #[test]
    fn copies_in_the_per_user_temporary_folder_are_test_copies() {
        for path in [
            "/var/folders/x1/abc123/T/tmp.Xy12Ab/HyperMe.app/Contents/MacOS/hyperme",
            "/private/var/folders/x1/abc123/T/tmp.Xy12Ab/HyperMe.app/Contents/MacOS/hyperme",
            "/var/folders/x1/abc123/T/tmp.Xy12Ab/AppTranslocation/HyperMe.app/Contents/MacOS/hyperme",
        ] {
            assert!(is_test_copy(Path::new(path)), "{path}");
        }
    }

    /// An installed app that macOS moved under the temporary folder (App Translocation) is still
    /// the installed app (#523).
    #[test]
    fn a_translocated_app_in_the_temporary_folder_is_installed() {
        let path = "/var/folders/x1/abc123/T/AppTranslocation/1234-ABCD/d/HyperMe.app/Contents/MacOS/hyperme";
        assert!(!is_test_copy(Path::new(path)), "{path}");
    }

    /// A test copy never reads or writes the installed app's data.
    #[test]
    fn test_copies_keep_their_own_data_folder() {
        assert_eq!(data_folder_name(false), "HyperMe");
        assert_ne!(data_folder_name(true), data_folder_name(false));
    }
}
