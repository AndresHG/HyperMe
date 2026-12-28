//! Which copy of HyperMe is running: the installed HyperMe.app, or a test copy that a developer
//! or a coding session started from a build folder. Test copies run on the same Mac as the
//! installed app, so they keep their own data folder and open no window by themselves; otherwise
//! they pop the walkthrough or Home on the user's screen and read and write the user's files
//! (owner, 28 November 2026).
//!
//! A copy is judged by where it runs (#788) and, since #841, by the bundle identifier it names: a
//! bundle with an identifier of its own (`HyperMe Dev.app`, built by `scripts/bundle-macos.sh
//! --dev`) is a test copy wherever it is, `~/Applications` included.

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

/// The installed app's bundle identifier (`scripts/bundle-macos.sh`, `tauri.conf.json`).
pub const INSTALLED_IDENTIFIER: &str = "org.hyperme.HyperMe";

/// Which copy of HyperMe a process is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The installed app: in an installed place, its bundle naming the installed identifier.
    Installed,
    /// A test copy by its place: a build, a bare binary or a scratch copy (#788).
    TestCopy,
    /// A bundle naming an identifier of its own, `HyperMe Dev.app` (#841): a test copy wherever it
    /// runs, with provider keys of its own and no global keys unless started with
    /// `HYPERME_DEV_KEYS=1`.
    DevApp,
}

impl Kind {
    /// Whether this copy keeps away from the installed app's data, keys and updates.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub fn is_test_copy(self) -> bool {
        self != Kind::Installed
    }
}

/// The `CFBundleIdentifier` in the Info.plist of the bundle `executable` is in; `None` for a bare
/// binary, or a plist that cannot be read or names none. The bundle is found whatever the case of
/// its `.app/Contents/MacOS/` (APFS ignores case), so a renamed `HyperMe Dev.APP` still names
/// its identifier; this can only make a copy the dev app, never the installed one.
pub fn identifier_of(executable: &Path) -> Option<String> {
    let text = executable.to_str()?;
    let end = text.to_ascii_lowercase().find(".app/contents/macos/")?;
    let bundle = Path::new(&text[..end + ".app".len()]);
    let value = plist::Value::from_file(bundle.join("Contents/Info.plist")).ok()?;
    let id = value
        .as_dictionary()?
        .get("CFBundleIdentifier")?
        .as_string()?;
    Some(id.to_owned())
}

/// Whether the bundle `executable` is in names an identifier other than the installed app's.
fn names_another_app(executable: &Path) -> bool {
    identifier_of(executable).is_some_and(|id| id != INSTALLED_IDENTIFIER)
}

/// The kind of a process launched by `launched` (#841). A bundle naming any identifier but the
/// installed app's, as launched or where it really is, is the dev app, from any folder. Otherwise
/// the place decides, exactly as [`is_test_copy_launch`]: an Info.plist that is missing or cannot
/// be read changes nothing, so the installed app never turns into a test copy by it.
pub fn kind_of_launch(launched: &Path) -> Kind {
    let real = std::fs::canonicalize(launched).ok();
    if names_another_app(launched) || real.as_deref().is_some_and(names_another_app) {
        Kind::DevApp
    } else if is_test_copy_launch(launched) {
        Kind::TestCopy
    } else {
        Kind::Installed
    }
}

/// The application's name as macOS shows it in System Settings, the Dock and its dialogs (the
/// bundle's `CFBundleName`, `scripts/bundle-macos.sh`): "HyperMe Dev" for the dev app, "HyperMe"
/// for the installed app and a test copy by its place, whose bundle is HyperMe.app (#849 AC-3).
/// Every text that tells the person which app to pick, and every window title, takes it from
/// here.
pub fn app_name(kind: Kind) -> &'static str {
    match kind {
        Kind::DevApp => "HyperMe Dev",
        Kind::Installed | Kind::TestCopy => "HyperMe",
    }
}

/// This process's name ([`app_name`] of its kind).
#[cfg(target_os = "macos")]
pub fn running_app_name() -> &'static str {
    app_name(running_kind())
}

/// The data folder's name under `~/Library/Application Support`.
pub fn data_folder_name(test_copy: bool) -> &'static str {
    if test_copy { "HyperMe Dev" } else { "HyperMe" }
}

/// The log folder's name under `~/Library/Logs` (#843): named by the verdict as the data folder
/// is, so a test copy's warnings, crash files, permissions log and timing log never reach the
/// installed app's Diagnostics or a Report a problem bundle.
pub fn log_folder_name(test_copy: bool) -> &'static str {
    if test_copy { "HyperMe Dev" } else { "HyperMe" }
}

/// The home folder every log path is under: `$HOME`, or the one a test forced on its thread
/// ([`forced::home`]), so the real log writers can be run over an empty scratch home.
#[cfg(target_os = "macos")]
pub fn home() -> Option<PathBuf> {
    #[cfg(test)]
    if let Some(home) = forced::forced_home() {
        return Some(home);
    }
    std::env::var_os("HOME").map(PathBuf::from)
}

/// This process's log folder (#843): `~/Library/Logs/HyperMe Dev` for a test copy, the dev app
/// included, and `~/Library/Logs/HyperMe` for the installed app. `main` makes it once, at start
/// ([`LogFolder::of_this_process`]), and hands it to the crash hook and, as managed state, to
/// every log writer and reader; nothing else names a log path (`no_other_file_names_a_log_path`).
#[cfg(target_os = "macos")]
#[derive(Clone, Debug, PartialEq)]
pub struct LogFolder {
    home: PathBuf,
    dir: PathBuf,
}

#[cfg(target_os = "macos")]
impl LogFolder {
    /// The log folder of a copy that is (`test_copy`) or is not a test copy, under `home`.
    fn in_home(home: &Path, test_copy: bool) -> LogFolder {
        LogFolder {
            home: home.to_path_buf(),
            dir: home
                .join("Library")
                .join("Logs")
                .join(log_folder_name(test_copy)),
        }
    }

    /// This process's log folder, under [`home`] (the system's temporary folder in the case,
    /// never seen on a Mac, of a process with no home folder), by its verdict. Always one, so no
    /// log writer can be handed "none". Called once, by `main`. A rig build's scenario names its
    /// own (spec 671, AC-26).
    pub fn of_this_process() -> LogFolder {
        let home = home().unwrap_or_else(std::env::temp_dir);
        #[cfg(feature = "rig")]
        if let Some(scenario) = crate::rig::scenario() {
            return LogFolder {
                home,
                dir: scenario.logs_dir.clone(),
            };
        }
        if let Some(own) = own_data() {
            return LogFolder {
                home,
                dir: own.join("logs"),
            };
        }
        LogFolder::in_home(&home, running_test_copy())
    }

    /// The home folder it is under (macOS's own crash reports are read from there).
    pub fn home(&self) -> &Path {
        &self.home
    }

    /// The folder itself, where the crash files go (`crashes`).
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// The warnings and errors file (spec 182, R-14).
    pub fn warnings(&self) -> PathBuf {
        self.dir.join("warnings.log")
    }

    /// The timing log (spec 25).
    pub fn timing(&self) -> PathBuf {
        self.dir.join("timing.tsv")
    }

    /// The permissions log the walkthrough appends to.
    pub fn permissions(&self) -> PathBuf {
        self.dir.join("permissions.log")
    }
}

/// The folders of a real HyperMe under `home`: the installed app's and the dev app's data and log
/// folders, which a rig scenario (spec 671, AC-26) and a test copy's own folder (#1575) may not
/// be, be inside or hold.
#[cfg(target_os = "macos")]
pub fn real_folders(home: &Path) -> Vec<PathBuf> {
    let support = home.join("Library").join("Application Support");
    let mut folders = Vec::new();
    for test_copy in [false, true] {
        folders.push(support.join(data_folder_name(test_copy)));
        folders.push(LogFolder::in_home(home, test_copy).dir);
    }
    folders
}

/// `path` with its deepest existing part resolved (links followed), and the rest as written.
/// `None` for a relative path or one with `..`, which no caller may use.
#[cfg(target_os = "macos")]
fn resolved(path: &Path) -> Option<PathBuf> {
    if !path.is_absolute()
        || path
            .components()
            .any(|c| c == std::path::Component::ParentDir)
    {
        return None;
    }
    let mut existing = path;
    let mut rest = Vec::new();
    loop {
        if let Ok(real) = std::fs::canonicalize(existing) {
            return Some(rest.iter().rev().fold(real, |p, part| p.join(part)));
        }
        rest.push(existing.file_name()?.to_owned());
        existing = existing.parent()?;
    }
}

/// Where `path` is on the disk: the identity of its deepest existing part, and the names after it
/// without case, since APFS ignores case and `hyperme dev` is `HyperMe Dev` (review 2 of PR 932).
/// Another name of the same place (`/System/Volumes/Data/Users`) has the same identity.
#[cfg(target_os = "macos")]
fn place(path: &Path) -> (Option<(u64, u64)>, Vec<String>) {
    use std::os::unix::fs::MetadataExt as _;
    let mut rest = Vec::new();
    for at in path.ancestors() {
        if let Ok(found) = std::fs::metadata(at) {
            return (Some((found.dev(), found.ino())), rest);
        }
        let name = at.file_name().unwrap_or_default();
        rest.push(name.to_string_lossy().to_lowercase());
    }
    (None, rest)
}

/// Whether `inner` is `outer` or is inside it.
#[cfg(target_os = "macos")]
fn holds(outer: &Path, inner: &Path) -> bool {
    let outer = place(outer);
    inner.ancestors().any(|at| place(at) == outer)
}

/// `folder` with its links followed, or why not: it must be an absolute path that is not, is not
/// inside and does not hold one of `real` ([`real_folders`]).
#[cfg(target_os = "macos")]
pub fn apart_from(folder: &Path, real: &[PathBuf]) -> Result<PathBuf, String> {
    let Some(mine) = resolved(folder) else {
        return Err(format!(
            "must be an absolute path without `..`: {}",
            folder.display()
        ));
    };
    for theirs in real {
        let theirs = resolved(theirs).unwrap_or_else(|| theirs.clone());
        if holds(&theirs, &mine) || holds(&mine, &theirs) {
            return Err(format!(
                "{} is, is inside or holds {}, a folder of a real HyperMe",
                folder.display(),
                theirs.display()
            ));
        }
    }
    Ok(mine)
}

/// The folder a test copy keeps everything in instead of the shared `HyperMe Dev` one (#1575), so
/// that a branch with newer files never spoils the other copies' data. The installed app ignores
/// it.
#[cfg(target_os = "macos")]
pub const DEV_DATA: &str = "HYPERME_DEV_DATA";

/// The folder [`DEV_DATA`] gave this process, checked and made by [`take_own_data`].
#[cfg(target_os = "macos")]
static OWN_DATA: OnceLock<PathBuf> = OnceLock::new();

/// This test copy's own data folder; `None` for the installed app and a copy that was given none.
#[cfg(target_os = "macos")]
pub fn own_data() -> Option<&'static Path> {
    OWN_DATA.get().map(PathBuf::as_path)
}

/// The home folder of the account that runs this, whatever `$HOME` says.
#[cfg(target_os = "macos")]
fn account_home() -> Option<PathBuf> {
    use hyperme_core::tools::{Tool, command};
    // name:password:uid:gid:class:change:expire:full name:home:shell
    let out = command(Tool::Id).arg("-P").output().ok()?;
    let entry = String::from_utf8(out.stdout).ok()?;
    entry.trim_end().rsplit(':').nth(1).map(PathBuf::from)
}

/// The folders a test copy's own may not touch: the real ones under `$HOME` and under the
/// account's home, which the app falls back to when `$HOME` is empty.
#[cfg(target_os = "macos")]
fn kept_away(home: Option<PathBuf>, account: Option<PathBuf>) -> Result<Vec<PathBuf>, String> {
    let mut real = Vec::new();
    for home in [home, account] {
        let home = home.filter(|h| h.is_absolute());
        real.extend(real_folders(
            &home.ok_or("cannot be checked without a home folder")?,
        ));
    }
    Ok(real)
}

/// Called by `main`'s head before anything names a folder: takes the folder in [`DEV_DATA`] for a
/// test copy and makes it. An error is a refusal to start, never another folder.
#[cfg(target_os = "macos")]
pub fn take_own_data() -> Result<(), String> {
    let Some(asked) = std::env::var_os(DEV_DATA).filter(|_| running_test_copy()) else {
        return Ok(());
    };
    let real = kept_away(home(), account_home())?;
    let own = apart_from(Path::new(&asked), &real)?;
    let unusable = |e: std::io::Error| format!("cannot be used: {e}");
    std::fs::create_dir_all(&own).map_err(unusable)?;
    // A link in it, such as `logs` or `config.toml`, may not lead to a real folder either.
    for entry in std::fs::read_dir(&own).map_err(unusable)? {
        // Followed first: a link to a file that is not there yet is refused here.
        let path = std::fs::canonicalize(entry.map_err(unusable)?.path()).map_err(unusable)?;
        apart_from(&path, &real)?;
    }
    let _ = OWN_DATA.set(own);
    Ok(())
}

/// The log folder `main` made at start, as the app's managed state: read by every log writer and
/// reader (`runtime::log_folder`).
#[cfg(target_os = "macos")]
pub struct Logs(pub LogFolder);

/// The variable every script that launches a copy sets (#820): an installed copy started with it
/// refuses to start, so a test script that reaches the installed binary by any path (a launcher
/// that execs it, a link, a hard link) never opens the owner's data, keychain or logs.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub const REQUIRE_TEST_COPY: &str = "HYPERME_REQUIRE_TEST_COPY";

/// The switch that lets a test copy listen to the global keys and hold a card's keys (#841, card
/// #842, #845; `global_keys`). No script that launches a copy passes it (T-1 AC-3).
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub const DEV_KEYS_SWITCH: &str = "HYPERME_DEV_KEYS";

/// The exit status of an installed copy that refused a test script's start (#820), and of a test
/// copy that refused the folder it was given (#1575).
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub const REFUSED_EXIT: i32 = 3;

/// Whether a copy of `kind` refuses to start, with [`REQUIRE_TEST_COPY`] set to `require` (#820):
/// only the installed app, and only when the variable is set at all (any value: a normal start
/// never sets it, so a doubtful value refuses). A test copy, the dev app included, starts.
pub fn refuses_to_start(kind: Kind, require: Option<&std::ffi::OsStr>) -> bool {
    kind == Kind::Installed && require.is_some()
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
fn verdict_once(once: &OnceLock<Kind>, launch: impl FnOnce() -> std::io::Result<PathBuf>) -> Kind {
    *once.get_or_init(|| launch().map_or(Kind::TestCopy, |exe| kind_of_launch(&exe)))
}

/// This process's verdict, taken at the first ask (#788 AC-5).
#[cfg(target_os = "macos")]
static VERDICT: OnceLock<Kind> = OnceLock::new();

/// Which copy this process is: judged once, from the path it was launched by and the bundle
/// identifier there.
#[cfg(target_os = "macos")]
pub fn running_kind() -> Kind {
    #[cfg(test)]
    if let Some(forced) = forced::get() {
        return forced;
    }
    verdict_once(&VERDICT, std::env::current_exe)
}

/// Whether this process is a test copy, the dev app included.
#[cfg(target_os = "macos")]
pub fn running_test_copy() -> bool {
    running_kind().is_test_copy()
}

/// Tests force this thread's verdict, to show that each place taking it follows it (#788 AC-6).
#[cfg(test)]
pub mod forced {
    use super::Kind;
    use std::cell::Cell;

    thread_local! {
        static FORCED: Cell<Option<Kind>> = const { Cell::new(None) };
    }

    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub(super) fn get() -> Option<Kind> {
        FORCED.with(Cell::get)
    }

    /// Until the guard drops, `running_test_copy` on this thread answers `test_copy` (a test
    /// copy by its place, or the installed app).
    #[must_use]
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub fn test_copy(test_copy: bool) -> Guard {
        kind(if test_copy {
            Kind::TestCopy
        } else {
            Kind::Installed
        })
    }

    /// Until the guard drops, `running_kind` on this thread answers `kind` (#841).
    #[must_use]
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub fn kind(kind: Kind) -> Guard {
        FORCED.with(|f| f.set(Some(kind)));
        Guard
    }

    pub struct Guard;

    impl Drop for Guard {
        fn drop(&mut self) {
            FORCED.with(|f| f.set(None));
        }
    }

    thread_local! {
        static HOME: std::cell::RefCell<Option<std::path::PathBuf>> =
            const { std::cell::RefCell::new(None) };
    }

    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub(super) fn forced_home() -> Option<std::path::PathBuf> {
        HOME.with(|h| h.borrow().clone())
    }

    /// Until the guard drops, `install::home` on this thread answers `home` (#843 AC-6).
    #[must_use]
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub fn home(home: &std::path::Path) -> HomeGuard {
        HOME.with(|h| *h.borrow_mut() = Some(home.to_owned()));
        HomeGuard
    }

    pub struct HomeGuard;

    impl Drop for HomeGuard {
        fn drop(&mut self) {
            HOME.with(|h| *h.borrow_mut() = None);
        }
    }
}

/// An empty home folder for one test, and the files a test made in it (#843 AC-6: a check starts
/// from a home with no folders and lists everything that was created).
#[cfg(all(test, target_os = "macos"))]
pub mod scratch_home {
    use std::path::{Path, PathBuf};

    /// The app's source files outside tests: `(name, code)`, the test modules and comments cut
    /// off.
    pub fn app_sources() -> Vec<(String, String)> {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut files = Vec::new();
        let mut stack = vec![dir.clone()];
        while let Some(at) = stack.pop() {
            for entry in std::fs::read_dir(&at).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    stack.push(path);
                    continue;
                }
                let name = path.strip_prefix(&dir).unwrap().display().to_string();
                if !name.ends_with(".rs") || name.ends_with("_tests.rs") {
                    continue;
                }
                let text = std::fs::read_to_string(&path).unwrap();
                let code = text
                    .find("#[cfg(test)]\nmod tests")
                    .map_or(text.as_str(), |at| &text[..at]);
                let code: Vec<&str> = code
                    .lines()
                    .filter(|line| !line.trim_start().starts_with("//"))
                    .collect();
                files.push((name, code.join("\n")));
            }
        }
        assert!(files.len() > 20, "{files:?}");
        files
    }

    pub struct Home(PathBuf);

    impl Home {
        pub fn new(name: &str) -> Self {
            use std::sync::atomic::{AtomicU32, Ordering};
            static NEXT: AtomicU32 = AtomicU32::new(0);
            let n = NEXT.fetch_add(1, Ordering::Relaxed);
            let dir =
                std::env::temp_dir().join(format!("hyperme-843-{name}-{}-{n}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }

        pub fn path(&self) -> &Path {
            &self.0
        }

        /// Every file and folder under the home, relative to it, sorted.
        pub fn created(&self) -> Vec<String> {
            fn walk(dir: &Path, root: &Path, out: &mut Vec<String>) {
                for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
                    let path = entry.path();
                    out.push(path.strip_prefix(root).unwrap().display().to_string());
                    if path.is_dir() {
                        walk(&path, root, out);
                    }
                }
            }
            let mut out = Vec::new();
            walk(&self.0, &self.0, &mut out);
            out.sort();
            out
        }
    }

    impl Drop for Home {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// One dictation's timing line, for a test that writes the timing log.
    pub fn timing_line() -> hyperme_core::traits::TimingLine {
        hyperme_core::traits::TimingLine {
            first_audio_ms: None,
            first_sample_ms: None,
            release_ms: 1,
            stt_ms: 1,
            first_ms: None,
            total_ms: 1,
            paste_ms: 1,
            language: None,
            words: 1,
            fallback: false,
            speech_via: None,
            cleanup_via: None,
            edit: None,
        }
    }

    /// What a log written to `file` in a log folder named `folder` creates in an empty home.
    pub fn one_log(folder: &str, file: &str) -> Vec<String> {
        vec![
            "Library".to_owned(),
            "Library/Logs".to_owned(),
            format!("Library/Logs/{folder}"),
            format!("Library/Logs/{folder}/{file}"),
        ]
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
    impl Scratch {
        /// A bundle at `app` (`HyperMe Dev.app`) with its executable and an Info.plist naming
        /// `identifier`; returns the executable.
        fn bundle(&self, app: &str, identifier: &str) -> PathBuf {
            let exe = self.file(&format!("{app}/Contents/MacOS/hyperme"));
            let mut dict = plist::Dictionary::new();
            dict.insert("CFBundleIdentifier".into(), identifier.into());
            dict.insert("CFBundleName".into(), "HyperMe Dev".into());
            plist::Value::Dictionary(dict)
                .to_file_xml(self.0.join(app).join("Contents/Info.plist"))
                .unwrap();
            exe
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
        assert_eq!(verdict_once(&once, || Ok(first)), Kind::TestCopy);
        assert_eq!(
            verdict_once(&once, || panic!("asked again")),
            Kind::TestCopy
        );

        let unreadable = OnceLock::new();
        assert_eq!(
            verdict_once(&unreadable, || Err(std::io::Error::other("gone"))),
            Kind::TestCopy
        );
    }

    /// #788 AC-5, the running app: the first unforced ask stores this process's verdict in the
    /// one module static, so every later ask reads it instead of judging the path again.
    #[cfg(target_os = "macos")]
    #[test]
    fn the_running_apps_verdict_is_kept_after_the_first_ask() {
        let first = running_test_copy();
        assert_eq!(
            VERDICT.get().map(|kind| kind.is_test_copy()),
            Some(first),
            "the verdict must be kept"
        );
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
        assert_eq!(
            verdict_once(&once, || Ok(exe.clone())),
            Kind::Installed,
            "installed at first"
        );
        std::fs::remove_dir_all(apps.0.join("HyperMe.app")).unwrap();
        assert!(is_test_copy_launch(&exe), "judged again, it would flip");
        assert_eq!(
            verdict_once(&once, || Ok(exe.clone())),
            Kind::Installed,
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

    /// The dev app's identifier, as `scripts/bundle-macos.sh --dev` writes it.
    #[cfg(target_os = "macos")]
    const DEV: &str = "org.hyperme.HyperMe.dev";

    /// #841 AC-4, the costly case: a dev bundle someone put in an installed place (the stand-in
    /// for `~/Applications`, whose path alone reads as installed) is a test copy, the dev app.
    #[cfg(target_os = "macos")]
    #[test]
    fn a_dev_bundle_in_an_installed_place_is_the_dev_app() {
        assert!(!is_test_copy(Path::new(
            "/Users/me/Applications/HyperMe Dev.app/Contents/MacOS/hyperme"
        )));
        let apps = Scratch::under(&installed_looking_base(), "dev-installed");
        let exe = apps.bundle("HyperMe Dev.app", DEV);
        assert!(
            !is_test_copy_launch(&exe),
            "its place alone reads as installed"
        );
        assert_eq!(identifier_of(&exe).as_deref(), Some(DEV));
        assert_eq!(kind_of_launch(&exe), Kind::DevApp);
        assert!(kind_of_launch(&exe).is_test_copy());
        // Any identifier but the installed app's: a renamed or hand-made copy is no installed app.
        let other = apps.bundle("Other.app", "org.example.Something");
        assert_eq!(kind_of_launch(&other), Kind::DevApp);
        // A bundle renamed in another case (the second review): still read by its identifier.
        let shouted = apps.bundle("Shouted Dev.APP", DEV);
        assert_eq!(kind_of_launch(&shouted), Kind::DevApp);
    }

    /// #841 AC-4: the dev app in a test place, and a link in an installed place leading to it,
    /// are the dev app too; the identifier is read where the bundle really is.
    #[cfg(target_os = "macos")]
    #[test]
    fn a_dev_bundle_is_the_dev_app_from_a_test_place_and_through_a_link() {
        let copies = Scratch::under(&test_place_base(), "dev-test");
        let exe = copies.bundle("HyperMe Dev.app", DEV);
        assert_eq!(kind_of_launch(&exe), Kind::DevApp);

        let apps = Scratch::under(&installed_looking_base(), "dev-link");
        let link = apps.0.join("HyperMe.app/Contents/MacOS/hyperme");
        std::fs::create_dir_all(link.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(&exe, &link).unwrap();
        assert_eq!(
            identifier_of(&link),
            None,
            "the launched bundle has no Info.plist"
        );
        assert_eq!(kind_of_launch(&link), Kind::DevApp);
    }

    /// #841 AC-4, both ways: a bundle naming the installed identifier keeps exactly the place's
    /// verdict, and an Info.plist that is missing or unreadable changes nothing.
    #[cfg(target_os = "macos")]
    #[test]
    fn the_installed_identifier_keeps_the_places_verdict() {
        let apps = Scratch::under(&installed_looking_base(), "id-installed");
        let installed = apps.bundle("HyperMe.app", INSTALLED_IDENTIFIER);
        assert_eq!(kind_of_launch(&installed), Kind::Installed);

        let copies = Scratch::under(&test_place_base(), "id-test");
        let copy = copies.bundle("HyperMe.app", INSTALLED_IDENTIFIER);
        assert_eq!(kind_of_launch(&copy), Kind::TestCopy);
        let bare = copies.file("target/debug/hyperme");
        assert_eq!(kind_of_launch(&bare), Kind::TestCopy);

        let no_plist = apps.file("Plain.app/Contents/MacOS/hyperme");
        assert_eq!(kind_of_launch(&no_plist), Kind::Installed);
        let garbled = apps.file("Garbled.app/Contents/MacOS/hyperme");
        std::fs::write(
            apps.0.join("Garbled.app/Contents/Info.plist"),
            b"not a plist",
        )
        .unwrap();
        assert_eq!(identifier_of(&garbled), None);
        assert_eq!(kind_of_launch(&garbled), Kind::Installed);
    }

    /// #841 AC-4, the running app: the kept verdict is the kind, so a dev bundle's verdict is
    /// taken from its identifier at the first ask.
    #[cfg(target_os = "macos")]
    #[test]
    fn the_kept_verdict_is_the_dev_app_for_a_dev_bundle() {
        let apps = Scratch::under(&installed_looking_base(), "dev-once");
        let exe = apps.bundle("HyperMe Dev.app", DEV);
        let once = OnceLock::new();
        assert_eq!(verdict_once(&once, || Ok(exe.clone())), Kind::DevApp);
    }

    /// #841 AC-5: the dev app answers as a test copy everywhere the verdict is taken, and as
    /// the dev app where only it differs.
    #[cfg(target_os = "macos")]
    #[test]
    fn the_dev_app_is_a_test_copy_everywhere() {
        {
            let _forced = forced::kind(Kind::DevApp);
            assert_eq!(running_kind(), Kind::DevApp);
            assert!(running_test_copy());
            assert_eq!(data_folder_name(running_test_copy()), "HyperMe Dev");
        }
        {
            let _forced = forced::test_copy(true);
            assert!(running_test_copy());
            assert_eq!(running_kind(), Kind::TestCopy);
        }
        let _forced = forced::test_copy(false);
        assert!(!running_test_copy());
        assert_eq!(running_kind(), Kind::Installed);
    }

    /// #849 AC-3: the dev app is named as its bundle names it; the installed app and a test copy
    /// by its place (a HyperMe.app or a bare build) keep "HyperMe", and so their texts.
    #[test]
    fn only_the_dev_app_is_named_hyperme_dev() {
        assert_eq!(app_name(Kind::DevApp), "HyperMe Dev");
        assert_eq!(app_name(Kind::Installed), "HyperMe");
        assert_eq!(app_name(Kind::TestCopy), "HyperMe");
    }

    /// #849 AC-3: the running process's name follows its kind.
    #[cfg(target_os = "macos")]
    #[test]
    fn the_running_name_follows_the_kind() {
        for kind in [Kind::DevApp, Kind::Installed, Kind::TestCopy] {
            let _forced = forced::kind(kind);
            assert_eq!(running_app_name(), app_name(kind), "{kind:?}");
        }
    }

    /// #843 AC-1: a test copy's logs go to a folder of their own; the installed app keeps
    /// `~/Library/Logs/HyperMe`.
    #[test]
    fn test_copies_keep_their_own_log_folder() {
        assert_eq!(log_folder_name(false), "HyperMe");
        assert_eq!(log_folder_name(true), "HyperMe Dev");
    }

    /// #843 AC-1: the running process's log folder follows its kind: the dev app and a test copy
    /// by its place log under `HyperMe Dev`, the installed app under `HyperMe`, as before; each
    /// file is in it.
    #[cfg(target_os = "macos")]
    #[test]
    fn the_log_folder_follows_the_kind() {
        let home = Path::new("/Users/me");
        let _home = forced::home(home);
        for (kind, folder) in [
            (Kind::DevApp, "HyperMe Dev"),
            (Kind::TestCopy, "HyperMe Dev"),
            (Kind::Installed, "HyperMe"),
        ] {
            let _forced = forced::kind(kind);
            let logs = LogFolder::of_this_process();
            let dir = home.join("Library/Logs").join(folder);
            assert_eq!(logs.dir(), dir, "{kind:?}");
            assert_eq!(logs.home(), home, "{kind:?}");
            assert_eq!(logs.warnings(), dir.join("warnings.log"), "{kind:?}");
            assert_eq!(logs.timing(), dir.join("timing.tsv"), "{kind:?}");
            assert_eq!(logs.permissions(), dir.join("permissions.log"), "{kind:?}");
        }
    }

    /// #843, the costly case (the verifier of PR 895, D to H): no file of the app outside this
    /// one names a log path or makes a log folder of its own, so every writer and reader takes
    /// the one `main` made, and none can be pointed back at `~/Library/Logs/HyperMe`.
    #[cfg(target_os = "macos")]
    #[test]
    fn no_other_file_names_a_log_path() {
        let files = scratch_home::app_sources();
        for (name, code) in &files {
            if name == "install.rs" {
                continue;
            }
            for word in ["\"Logs\"", "Library/Logs", "log_folder_name"] {
                assert!(!code.contains(word), "{name} names `{word}`");
            }
            let made = code.matches("LogFolder::of_this_process").count();
            let expected = usize::from(name == "main.rs");
            assert_eq!(made, expected, "{name} makes a log folder");
        }
    }

    /// #1575 AC-3: with `$HOME` changed, the folders of the account that runs it are kept away
    /// too; without a usable home there is nothing to check against, which refuses.
    #[cfg(target_os = "macos")]
    #[test]
    fn the_accounts_own_folders_are_kept_away_whatever_home_says() {
        let real = kept_away(Some(Path::new("/scratch").into()), Some("/Users/me".into())).unwrap();
        for home in ["/scratch", "/Users/me"] {
            let data = Path::new(home).join("Library/Application Support/HyperMe");
            assert!(real.contains(&data), "{real:?}");
        }
        for home in [None, Some(PathBuf::new()), Some("here".into())] {
            assert!(kept_away(home.clone(), Some("/Users/me".into())).is_err());
            assert!(kept_away(Some("/scratch".into()), home).is_err());
        }
        assert!(account_home().is_some_and(|home| home.is_dir()));
    }

    /// #1575 AC-3: a real folder is found under another name of the same place, which neither a
    /// link nor its text shows.
    #[cfg(target_os = "macos")]
    #[test]
    fn a_real_folder_under_another_name_is_found() {
        let home = scratch_home::Home::new("another-name");
        let real = std::fs::canonicalize(home.path()).unwrap().join("HyperMe");
        std::fs::create_dir_all(&real).unwrap();
        let other = Path::new("/System/Volumes/Data").join(real.strip_prefix("/").unwrap());
        assert!(other.is_dir(), "{other:?}");
        let refused = |folder: &Path| apart_from(folder, std::slice::from_ref(&real)).is_err();
        assert!(refused(&other.join("mine")));
        assert!(refused(other.parent().unwrap()));
        // Before that HyperMe ever ran, too.
        std::fs::remove_dir(&real).unwrap();
        assert!(refused(&other));
        assert!(refused(&other.with_file_name("hyperme").join("mine")));
        let mine = real.with_file_name("HyperMe 2");
        assert_eq!(apart_from(&mine, &[real]), Ok(mine.clone()));
    }

    /// #820 AC-4: only the installed app refuses, and only with the variable set; a normal start
    /// (no variable) and every test copy start as before.
    #[test]
    fn only_the_installed_app_refuses_a_test_scripts_start() {
        use std::ffi::OsStr;
        for require in [
            Some(OsStr::new("1")),
            Some(OsStr::new("0")),
            Some(OsStr::new("")),
        ] {
            assert!(refuses_to_start(Kind::Installed, require), "{require:?}");
            assert!(!refuses_to_start(Kind::TestCopy, require), "{require:?}");
            assert!(!refuses_to_start(Kind::DevApp, require), "{require:?}");
        }
        for kind in [Kind::Installed, Kind::TestCopy, Kind::DevApp] {
            assert!(!refuses_to_start(kind, None), "{kind:?}");
        }
    }

    /// A test copy never reads or writes the installed app's data.
    #[test]
    fn test_copies_keep_their_own_data_folder() {
        assert_eq!(data_folder_name(false), "HyperMe");
        assert_ne!(data_folder_name(true), data_folder_name(false));
    }
}
