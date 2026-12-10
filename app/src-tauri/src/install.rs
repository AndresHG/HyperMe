//! Which copy of HyperMe is running: the installed HyperMe.app, or a test copy that a developer
//! or a coding session started from a build folder. Test copies run on the same Mac as the
//! installed app, so they keep their own data folder and open no window by themselves; otherwise
//! they pop the walkthrough or Home on the user's screen and read and write the user's files
//! (owner, 28 November 2026).

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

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

/// Whether a process launched by `launched` is a test copy (#788). On macOS the launch path is
/// the path as it was written (`current_exe` does not follow links or `..`), so it is judged
/// twice: as written and where it really is. Either looking like a test copy, or a path that
/// cannot be followed, makes it a test copy: any doubt keeps a build away from the owner's data
/// folder and keychain. The installed app started normally is at the path it was started by, so
/// both judgements agree and it stays installed.
pub fn is_test_copy_launch(launched: &Path) -> bool {
    is_test_copy(launched)
        || std::fs::canonicalize(launched).map_or(true, |real| is_test_copy(&real))
}

/// The verdict for `launch`, taken the first time and kept in `once` (#788 AC-5): an update or a
/// move of the bundle while the app runs cannot switch it to the other data folder halfway.
fn verdict_once(once: &OnceLock<bool>, launch: impl FnOnce() -> std::io::Result<PathBuf>) -> bool {
    *once.get_or_init(|| launch().map_or(true, |exe| is_test_copy_launch(&exe)))
}

/// This process's verdict, taken at the first ask (#788 AC-5).
#[cfg(target_os = "macos")]
static VERDICT: OnceLock<bool> = OnceLock::new();

/// Whether this process is a test copy: judged once, from the path it was launched by.
#[cfg(target_os = "macos")]
pub fn running_test_copy() -> bool {
    #[cfg(test)]
    if let Some(forced) = forced::get() {
        return forced;
    }
    verdict_once(&VERDICT, std::env::current_exe)
}

/// Tests force this thread's verdict, to show that each place taking it follows it (#788 AC-6).
#[cfg(test)]
pub mod forced {
    use std::cell::Cell;

    thread_local! {
        static FORCED: Cell<Option<bool>> = const { Cell::new(None) };
    }

    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub(super) fn get() -> Option<bool> {
        FORCED.with(Cell::get)
    }

    /// Until the guard drops, `running_test_copy` on this thread answers `test_copy`.
    #[must_use]
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub fn test_copy(test_copy: bool) -> Guard {
        FORCED.with(|f| f.set(Some(test_copy)));
        Guard
    }

    pub struct Guard;

    impl Drop for Guard {
        fn drop(&mut self) {
            FORCED.with(|f| f.set(None));
        }
    }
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

    /// A folder of its own for one test, removed afterwards.
    #[cfg(target_os = "macos")]
    struct Scratch(PathBuf);

    #[cfg(target_os = "macos")]
    impl Scratch {
        fn under(base: &Path, name: &str) -> Self {
            use std::sync::atomic::{AtomicU32, Ordering};
            static NEXT: AtomicU32 = AtomicU32::new(0);
            let n = NEXT.fetch_add(1, Ordering::Relaxed);
            let dir = base.join(format!("hyperme-788-{name}-{}-{n}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }

        /// A real file at `relative`, with its folders.
        fn file(&self, relative: &str) -> PathBuf {
            let path = self.0.join(relative);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, b"binary").unwrap();
            path
        }
    }

    #[cfg(target_os = "macos")]
    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// A per-user folder that the text rule counts as installed: macOS's per-user cache folder
    /// (`/var/folders/<x>/<y>/C`), which is neither temporary nor a build folder. Tests put "an
    /// installed app" there, since they cannot write to `/Applications`.
    #[cfg(target_os = "macos")]
    fn installed_looking_base() -> PathBuf {
        let out = std::process::Command::new("getconf")
            .arg("DARWIN_USER_CACHE_DIR")
            .output()
            .unwrap();
        let base = PathBuf::from(String::from_utf8(out.stdout).unwrap().trim());
        let probe = base.join("HyperMe.app/Contents/MacOS/hyperme");
        assert!(!is_test_copy(&probe), "{probe:?} must read as installed");
        base
    }

    /// The real per-user temporary folder (`/var/folders/<x>/<y>/T`), a test place.
    #[cfg(target_os = "macos")]
    fn test_place_base() -> PathBuf {
        let base = std::env::temp_dir();
        assert!(is_test_copy(
            &base.join("x/HyperMe.app/Contents/MacOS/hyperme")
        ));
        base
    }

    /// #788 AC-1, the costly direction: a link where an installed app would be, pointing at a
    /// build, is a test copy, though its launch path reads as installed.
    #[cfg(target_os = "macos")]
    #[test]
    fn a_link_that_looks_installed_but_leads_to_a_build_is_a_test_copy() {
        let builds = Scratch::under(&test_place_base(), "build");
        let build = builds.file("hyperme/target/debug/hyperme");
        let apps = Scratch::under(&installed_looking_base(), "link");
        let link = apps.0.join("HyperMe.app/Contents/MacOS/hyperme");
        std::fs::create_dir_all(link.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(&build, &link).unwrap();
        assert!(
            !is_test_copy(&link),
            "the launch path alone reads as installed"
        );
        assert!(is_test_copy_launch(&link), "{link:?}");
    }

    /// #788 AC-2: a `..` path that reads as installed but leads into a test place is a test copy.
    #[cfg(target_os = "macos")]
    #[test]
    fn a_dot_dot_path_that_leads_into_a_test_place_is_a_test_copy() {
        let copies = Scratch::under(&test_place_base(), "copy");
        copies.file("HyperMe.app/Contents/MacOS/hyperme");
        let cache = installed_looking_base();
        let tmp_name = copies.0.file_name().unwrap().to_str().unwrap();
        // `<cache>/../T/<copy>/HyperMe.app/…`: the cache folder and the temporary one are siblings.
        let launched = cache.join(format!(
            "../T/{tmp_name}/HyperMe.app/Contents/MacOS/hyperme"
        ));
        assert!(launched.exists(), "{launched:?}");
        assert!(
            !is_test_copy(&launched),
            "the launch path alone reads as installed"
        );
        assert!(is_test_copy_launch(&launched), "{launched:?}");
    }

    /// #788 AC-3: a path that cannot be followed is a test copy, wherever it seems to be.
    #[test]
    fn a_path_that_cannot_be_followed_is_a_test_copy() {
        let gone = Path::new("/Applications/HyperMe-788-missing.app/Contents/MacOS/hyperme");
        assert!(!is_test_copy(gone));
        assert!(is_test_copy_launch(gone));
    }

    /// #788 AC-4: the installed app keeps its verdict. A real file in an installed-looking
    /// place is installed by its own path and by a `..` path that stays there; a link in a test
    /// place pointing at it stays a test copy, as before.
    #[cfg(target_os = "macos")]
    #[test]
    fn the_installed_app_keeps_its_verdict_and_a_link_to_it_stays_a_test_copy() {
        let apps = Scratch::under(&installed_looking_base(), "installed");
        let exe = apps.file("HyperMe.app/Contents/MacOS/hyperme");
        assert!(!is_test_copy_launch(&exe), "{exe:?}");
        let name = apps.0.file_name().unwrap().to_str().unwrap();
        let round = apps
            .0
            .join(format!("../{name}/HyperMe.app/Contents/MacOS/hyperme"));
        assert!(!is_test_copy_launch(&round), "{round:?}");

        let links = Scratch::under(&test_place_base(), "link-to-installed");
        let link = links.0.join("hyperme");
        std::os::unix::fs::symlink(&exe, &link).unwrap();
        assert!(is_test_copy_launch(&link), "{link:?}");
        let bundled = links.0.join("HyperMe.app/Contents/MacOS/hyperme");
        std::fs::create_dir_all(bundled.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(&exe, &bundled).unwrap();
        assert!(is_test_copy_launch(&bundled), "{bundled:?}");
    }

    /// #788 AC-5: the verdict is taken once per process. A launch path that later reads
    /// differently (the bundle moved by an update) does not change it, and one that cannot be
    /// read is a test copy.
    #[test]
    fn the_verdict_is_taken_once_and_kept() {
        let once = OnceLock::new();
        let first = Path::new("/Users/me/Github/hyperme/target/debug/hyperme").to_path_buf();
        assert!(verdict_once(&once, || Ok(first)));
        assert!(verdict_once(&once, || panic!("asked again")));

        let unreadable = OnceLock::new();
        assert!(verdict_once(&unreadable, || Err(std::io::Error::other(
            "gone"
        ))));
    }

    /// #788 AC-5, the running app: the first unforced ask stores this process's verdict in the
    /// one module static, so every later ask reads it instead of judging the path again.
    #[cfg(target_os = "macos")]
    #[test]
    fn the_running_apps_verdict_is_kept_after_the_first_ask() {
        let first = running_test_copy();
        assert_eq!(VERDICT.get(), Some(&first), "the verdict must be kept");
        // `cargo test` runs a build from `target/`: a test copy.
        assert!(first);
    }

    /// #788 AC-5, the costly case: the installed app's verdict, kept, does not flip to a test
    /// copy when its launch path stops resolving while it runs (an update swapping the bundle,
    /// a drag to another folder).
    #[cfg(target_os = "macos")]
    #[test]
    fn a_kept_installed_verdict_survives_its_bundle_moving_away() {
        let apps = Scratch::under(&installed_looking_base(), "moved");
        let exe = apps.file("HyperMe.app/Contents/MacOS/hyperme");
        let once = OnceLock::new();
        assert!(
            !verdict_once(&once, || Ok(exe.clone())),
            "installed at first"
        );
        std::fs::remove_dir_all(apps.0.join("HyperMe.app")).unwrap();
        assert!(is_test_copy_launch(&exe), "judged again, it would flip");
        assert!(
            !verdict_once(&once, || Ok(exe.clone())),
            "the kept verdict holds"
        );
    }

    /// The forced verdict of the wiring tests holds on its thread until its guard drops.
    #[cfg(target_os = "macos")]
    #[test]
    fn a_forced_verdict_holds_until_its_guard_drops() {
        {
            let _forced = forced::test_copy(false);
            assert!(!running_test_copy());
        }
        // `cargo test` runs a build from `target/`: a test copy.
        assert!(running_test_copy());
    }

    /// A test copy never reads or writes the installed app's data.
    #[test]
    fn test_copies_keep_their_own_data_folder() {
        assert_eq!(data_folder_name(false), "HyperMe");
        assert_ne!(data_folder_name(true), data_folder_name(false));
    }
}
