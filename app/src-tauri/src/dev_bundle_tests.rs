//! `scripts/bundle-macos.sh --dev` makes the test copy an application of its own,
//! `HyperMe Dev.app` (#841), and leaves the normal bundle exactly as it was. Every run here sets
//! `HOME` to a scratch folder, so `~/Applications` is never the real one, and signs ad hoc
//! (`HYPERME_LOCAL_IDENTITY=-`), so no run touches the keychain.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// A scratch folder of its own for one test, removed afterwards; it stands in for `HOME`.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        use std::sync::atomic::{AtomicU32, Ordering};
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("hyperme-841-{name}-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        // The real path, so the script's own resolving and ours agree.
        Self(std::fs::canonicalize(&dir).unwrap())
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Runs the bundle script with `args`, `HOME` set to `home`, signing ad hoc.
fn script(home: &Path, args: &[&str]) -> Output {
    Command::new("sh")
        .arg(root().join("scripts/bundle-macos.sh"))
        .args(args)
        .env("HOME", home)
        .env("HYPERME_LOCAL_IDENTITY", "-")
        .output()
        .unwrap()
}

/// The Info.plist the script prints for `args`.
fn printed(home: &Path, args: &[&str]) -> String {
    let out = script(home, &[&["--print-plist"], args].concat());
    assert!(out.status.success(), "{out:?}");
    String::from_utf8(out.stdout).unwrap()
}

/// `text` with the version and commit, which change with every release and commit, written as
/// the fixtures write them.
fn normalised(text: &str) -> String {
    let mut out = String::new();
    for line in text.split_inclusive('\n') {
        let placeholder = if line.contains("<key>CFBundleShortVersionString</key>")
            || line.contains("<key>CFBundleVersion</key>")
        {
            Some("@VERSION@")
        } else if line.contains("<key>HyperMeGitCommit</key>") {
            Some("@COMMIT@")
        } else {
            None
        };
        match placeholder.and_then(|p| line.split_once("<string>").map(|(head, _)| (head, p))) {
            Some((head, p)) => {
                out.push_str(&format!("{head}<string>{p}</string>"));
                if line.ends_with('\n') {
                    out.push('\n');
                }
            }
            None => out.push_str(line),
        }
    }
    out
}

/// The plist master d88ec96 printed, before `--dev` (`tests/fixtures/bundle-plist`).
fn fixture(name: &str) -> String {
    std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/fixtures/bundle-plist/{name}")),
    )
    .unwrap()
}

/// #841 AC-3, the costly direction: without `--dev`, the Info.plist of the installed app, of a
/// test copy built elsewhere, and of a release is byte for byte what it was.
#[test]
fn the_normal_plists_are_byte_for_byte_what_they_were() {
    let home = Scratch::new("plist");
    let apps = home.0.join("Applications");
    for (args, name) in [
        (vec![], "installed.plist"),
        (vec!["--dest", apps.to_str().unwrap()], "installed.plist"),
        (vec!["--dest", "/tmp/somewhere"], "elsewhere.plist"),
        (
            vec!["--dest", "/tmp/somewhere", "--register-scheme"],
            "release.plist",
        ),
    ] {
        assert_eq!(
            normalised(&printed(&home.0, &args)),
            fixture(name),
            "{args:?}"
        );
    }
}

/// #841 AC-1 and AC-3: the dev plist differs from a normal test copy's only in its name,
/// display name and identifier, and declares no `hyperme://`.
#[test]
fn the_dev_plist_differs_only_in_its_name_and_identifier() {
    let home = Scratch::new("dev-plist");
    let dev = normalised(&printed(&home.0, &["--dev", "--dest", "/tmp/somewhere"]));
    let normal = fixture("elsewhere.plist");
    let (dev_lines, normal_lines): (Vec<&str>, Vec<&str>) =
        (dev.lines().collect(), normal.lines().collect());
    assert_eq!(dev_lines.len(), normal_lines.len(), "{dev}");
    let changed: Vec<&str> = dev_lines
        .iter()
        .zip(&normal_lines)
        .filter(|(d, n)| d != n)
        .map(|(d, _)| d.trim())
        .collect();
    assert_eq!(
        changed,
        [
            "<key>CFBundleName</key><string>HyperMe Dev</string>",
            "<key>CFBundleDisplayName</key><string>HyperMe Dev</string>",
            "<key>CFBundleIdentifier</key><string>org.hyperme.HyperMe.dev</string>",
        ]
    );
    assert!(!dev.contains("CFBundleURLTypes"), "{dev}");
}

/// The script refused `args` as `--dev` refuses, before doing anything.
fn assert_refused(out: &Output, args: &[&str]) {
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(2), "{args:?}: {out:?}");
    assert!(stderr.starts_with("--dev: "), "{args:?}: {stderr}");
}

/// #841 AC-2: `--dev` never stands in for the installed app. It is refused without `--dest`,
/// with a `--dest` at or under `~/Applications` in any spelling (a trailing slash, a folder below,
/// another case, a link to it, a `..`), with `--register-scheme` and with `--identity`; and
/// nothing is created. These runs are real builds, not `--print-plist`, into the scratch home,
/// so a refusal that stopped working would show as a bundle there.
#[test]
fn the_dev_mode_refuses_to_stand_in_for_the_installed_app() {
    let home = Scratch::new("refuse");
    let h = home.0.to_str().unwrap();
    std::fs::create_dir_all(home.0.join("elsewhere")).unwrap();
    std::os::unix::fs::symlink(home.0.join("Applications"), home.0.join("apps-link")).unwrap();
    let cases: Vec<Vec<String>> = vec![
        vec![],
        vec!["--dest".into(), format!("{h}/Applications")],
        vec!["--dest".into(), format!("{h}/Applications/")],
        vec!["--dest".into(), format!("{h}/Applications/sub")],
        vec!["--dest".into(), format!("{h}/APPLICATIONS")],
        vec!["--dest".into(), format!("{h}/apps-link/sub")],
        vec!["--dest".into(), format!("{h}/elsewhere/../Applications")],
        // A ".." behind a link to a ~/Applications not made yet: refused for the "..".
        vec!["--dest".into(), format!("{h}/apps-link/../sub")],
        vec![
            "--dest".into(),
            format!("{h}/elsewhere"),
            "--register-scheme".into(),
        ],
        vec![
            "--dest".into(),
            format!("{h}/elsewhere"),
            "--identity".into(),
            "-".into(),
        ],
    ];
    for case in &cases {
        let args: Vec<&str> = ["--dev", "--binary", "/usr/bin/true"]
            .into_iter()
            .chain(case.iter().map(String::as_str))
            .collect();
        let out = script(&home.0, &args);
        assert_refused(&out, &args);
        // Without --dest the default would be ~/Applications: refused for asking none.
        if case.is_empty() {
            let stderr = String::from_utf8_lossy(&out.stderr);
            assert!(stderr.contains("give --dest"), "{stderr}");
        }
    }
    assert!(
        !home.0.join("Applications").exists(),
        "a refused run created it"
    );
    assert_eq!(
        std::fs::read_dir(home.0.join("elsewhere")).unwrap().count(),
        0,
        "a refused run built into elsewhere"
    );
    // /Applications itself: asked to print only, so a broken refusal still writes nothing there.
    for dest in ["/Applications", "/Applications/sub", "/applications/sub"] {
        let args = ["--print-plist", "--dev", "--dest", dest];
        assert_refused(&script(&home.0, &args), &args);
    }
}

/// #841 AC-2, the spellings macOS adds (the first review): `//`, the startup disk under
/// `/Volumes`, and the `/System/Volumes/Data` firmlink all name the same folder, so the script
/// compares folders by device and inode, not by text. `~/Applications` runs are real builds into
/// the scratch home, existing or not yet made; `/Applications` runs only print.
#[cfg(target_os = "macos")]
#[test]
fn the_dev_mode_refuses_every_macos_spelling_of_the_applications_folders() {
    let home = Scratch::new("spellings");
    let h = home.0.to_str().unwrap();
    let mut system: Vec<String> = vec![
        "//Applications".into(),
        "/System/Volumes/Data/Applications".into(),
        "/System/Volumes/Data/Applications/sub".into(),
        // Folders that exist inside it: found by the folders above them.
        "/Applications/Utilities".into(),
        "/System/Volumes/Data/Applications/Utilities".into(),
    ];
    // The startup disk is a link to `/` under `/Volumes`, whatever its name.
    for entry in std::fs::read_dir("/Volumes").unwrap().flatten() {
        if std::fs::canonicalize(entry.path()).is_ok_and(|p| p == Path::new("/")) {
            system.push(format!("{}/Applications", entry.path().display()));
        }
    }
    for dest in &system {
        let args = ["--print-plist", "--dev", "--dest", dest];
        assert_refused(&script(&home.0, &args), &args);
    }
    let homes = [
        format!("//{h}/Applications"),
        format!("/System/Volumes/Data{h}/Applications/sub"),
        format!("/System/Volumes/Data{h}/APPLICATIONS"),
    ];
    for made in [false, true] {
        if made {
            std::fs::create_dir_all(home.0.join("Applications/sub")).unwrap();
        }
        for dest in &homes {
            let args = ["--dev", "--binary", "/usr/bin/true", "--dest", dest];
            assert_refused(&script(&home.0, &args), &args);
        }
    }
    let left: Vec<_> = std::fs::read_dir(home.0.join("Applications"))
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(left, ["sub"], "a refused run built into ~/Applications");
    assert_eq!(
        std::fs::read_dir(home.0.join("Applications/sub"))
            .unwrap()
            .count(),
        0
    );
}

/// #841 AC-2, the second review: a session that changed `HOME` still cannot build the dev app
/// into the user's own `~/Applications`, which the script reads from the user database. Printed
/// only, so a broken refusal still writes nothing there.
#[cfg(target_os = "macos")]
#[test]
fn the_dev_mode_refuses_the_real_home_whatever_home_says() {
    let scratch = Scratch::new("real-home");
    let out = Command::new("id").arg("-un").output().unwrap();
    let user = String::from_utf8(out.stdout).unwrap();
    let out = Command::new("dscl")
        .args([
            ".",
            "-read",
            &format!("/Users/{}", user.trim()),
            "NFSHomeDirectory",
        ])
        .output()
        .unwrap();
    let real = String::from_utf8(out.stdout).unwrap();
    let real = real.trim().strip_prefix("NFSHomeDirectory: ").unwrap();
    assert_ne!(Path::new(real), scratch.0);
    let dest = format!("{real}/Applications/sub");
    let args = ["--print-plist", "--dev", "--dest", &dest];
    assert_refused(&script(&scratch.0, &args), &args);
}

/// #841 AC-2, round 2 of both reviews: with a real `~/Applications` (the scratch home's), a link
/// to it, a folder below the link, and a link whose target climbs back into it through `..` are
/// all refused, for `--dev` and for `--binary` without `--dev` (which would otherwise write a
/// `HyperMe.app` under the installed identifier there); so are a `..` in `--binary`'s `--dest` and
/// the default binary named explicitly. A link that climbs elsewhere is still accepted. Real runs
/// into the scratch home; a link to `/Applications` is only printed.
#[test]
fn links_and_dot_dots_into_an_existing_applications_folder_are_refused() {
    let home = Scratch::new("links");
    let h = home.0.to_str().unwrap();
    let name = home.0.file_name().unwrap().to_str().unwrap();
    std::fs::create_dir_all(home.0.join("Applications/inside")).unwrap();
    std::fs::create_dir_all(home.0.join("w")).unwrap();
    let link = |at: &str, to: &str| std::os::unix::fs::symlink(to, home.0.join(at)).unwrap();
    link("apps", &format!("{h}/Applications"));
    link(
        "climb-new",
        &format!("missing/../../{name}/Applications/new"),
    );
    link("climb-deep", &format!("a/b/../../../{name}/Applications"));
    link("w/elsewhere", "../missing/../w2");
    link("sysapps", "/Applications");

    let dests = [
        format!("{h}/apps"),
        format!("{h}/apps/"),
        format!("{h}/apps/x"),
        format!("{h}/apps/inside"),
        format!("{h}/climb-new/sub"),
        format!("{h}/climb-deep"),
    ];
    for dest in &dests {
        for mode in [&["--dev"][..], &[][..]] {
            let args: Vec<&str> = mode
                .iter()
                .copied()
                .chain(["--binary", "/usr/bin/true", "--dest", dest])
                .collect();
            let out = script(&home.0, &args);
            let stderr = String::from_utf8_lossy(&out.stderr);
            assert_eq!(out.status.code(), Some(2), "{args:?}: {out:?}");
            assert!(stderr.contains(" is in "), "{args:?}: {stderr}");
        }
    }
    for args in [
        vec!["--binary", "/usr/bin/true", "--dest"],
        vec!["--binary", "target/release/hyperme", "--dest"],
    ] {
        let dotdot = format!("{h}/missing/../../{name}/Applications");
        let plain = format!("{h}/Applications");
        for (dest, why) in [(dotdot, "without \"..\""), (plain, " is in ")] {
            let mut args = args.clone();
            args.push(&dest);
            let out = script(&home.0, &args);
            let stderr = String::from_utf8_lossy(&out.stderr);
            assert_eq!(out.status.code(), Some(2), "{args:?}: {out:?}");
            assert!(stderr.starts_with("--binary: "), "{stderr}");
            assert!(stderr.contains(why), "{args:?}: {stderr}");
        }
    }
    for dest in [format!("{h}/sysapps"), format!("{h}/sysapps/x")] {
        let args = ["--print-plist", "--dev", "--dest", &dest];
        assert_refused(&script(&home.0, &args), &args);
    }
    let elsewhere = format!("{h}/w/elsewhere/x");
    let args = ["--print-plist", "--dev", "--dest", &elsewhere];
    assert!(script(&home.0, &args).status.success(), "{args:?}");

    let left: Vec<_> = std::fs::read_dir(home.0.join("Applications"))
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(left, ["inside"], "a refused run built into ~/Applications");
    assert_eq!(
        std::fs::read_dir(home.0.join("Applications/inside"))
            .unwrap()
            .count(),
        0
    );
}

/// #841, the first review's nit: `--binary` (the tests' stand-in binary) never bundles into
/// `~/Applications`, the default destination, so it can never replace the installed app.
#[test]
fn a_given_binary_is_never_bundled_into_the_applications_folders() {
    let home = Scratch::new("binary");
    let apps = home.0.join("Applications");
    for args in [
        vec!["--binary", "/usr/bin/true"],
        vec![
            "--binary",
            "/usr/bin/true",
            "--dest",
            apps.to_str().unwrap(),
        ],
    ] {
        let out = script(&home.0, &args);
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(2), "{args:?}: {out:?}");
        assert!(stderr.starts_with("--binary: "), "{args:?}: {stderr}");
    }
    assert!(!apps.exists(), "a refused run created it");
}

/// What `codesign` says the bundle at `app` is signed as.
#[cfg(target_os = "macos")]
fn signed_identifier(app: &Path) -> String {
    let out = Command::new("codesign")
        .args(["-d", "--verbose=2"])
        .arg(app)
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stderr)
        .lines()
        .find_map(|l| l.strip_prefix("Identifier="))
        .unwrap_or_else(|| panic!("{out:?}"))
        .to_owned()
}

/// #841 AC-1, AC-3 and AC-4 end to end: the dev build is `HyperMe Dev.app`, signed under its own
/// identifier, and the app reads it as the dev app; the normal build beside it is `HyperMe.app`,
/// signed under the installed identifier, with the plist it always had.
#[cfg(target_os = "macos")]
#[test]
fn the_dev_bundle_is_an_app_of_its_own_and_the_normal_one_is_unchanged() {
    use crate::install::{INSTALLED_IDENTIFIER, Kind, identifier_of, kind_of_launch};
    let home = Scratch::new("build");
    let dest = home.0.join("scratch");
    let dest = dest.to_str().unwrap();

    let out = script(
        &home.0,
        &["--dev", "--binary", "/usr/bin/true", "--dest", dest],
    );
    assert!(out.status.success(), "{out:?}");
    let dev = home.0.join("scratch/HyperMe Dev.app");
    assert_eq!(signed_identifier(&dev), "org.hyperme.HyperMe.dev");
    let exe = dev.join("Contents/MacOS/hyperme");
    assert_eq!(
        identifier_of(&exe).as_deref(),
        Some("org.hyperme.HyperMe.dev")
    );
    assert_eq!(kind_of_launch(&exe), Kind::DevApp);
    assert!(!home.0.join("scratch/HyperMe.app").exists());

    let out = script(&home.0, &["--binary", "/usr/bin/true", "--dest", dest]);
    assert!(out.status.success(), "{out:?}");
    let normal = home.0.join("scratch/HyperMe.app");
    assert_eq!(signed_identifier(&normal), INSTALLED_IDENTIFIER);
    let plist = std::fs::read_to_string(normal.join("Contents/Info.plist")).unwrap();
    assert_eq!(normalised(&plist), fixture("elsewhere.plist"));
    // A normal bundle in a scratch folder is still a test copy, by its place.
    assert_eq!(
        kind_of_launch(&normal.join("Contents/MacOS/hyperme")),
        Kind::TestCopy
    );
}

/// Runs `command`, killed after `seconds`: `None` when it had not ended by then (it hung).
fn ended_within(mut command: Command, seconds: u64) -> Option<Output> {
    use std::process::Stdio;
    let mut child = command
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(seconds);
    while std::time::Instant::now() < deadline {
        if child.try_wait().unwrap().is_some() {
            return Some(child.wait_with_output().unwrap());
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let _ = child.kill();
    let _ = child.wait();
    None
}

/// #846, T-1 AC-9: a `--dest` under a folder the script cannot open (mode 000) is refused with
/// exit 2 and a message naming it, at once, whether it only prints the plist or builds, as the
/// dev app or from a given binary; nothing is created. Before, `cd` failed in `_split_once`, the
/// nearest folder came back empty and the walk above it never ended.
#[cfg(unix)]
#[test]
fn a_dest_under_a_folder_it_cannot_open_is_refused_without_hanging() {
    /// Opens the locked folder again when the test ends, whatever happened, so it is removed.
    struct Unlock(PathBuf);
    impl Drop for Unlock {
        fn drop(&mut self) {
            set_mode(&self.0, 0o700);
        }
    }
    let uid = Command::new("id").arg("-u").output().unwrap().stdout;
    if uid.trim_ascii() == b"0" {
        eprintln!("skipped: a mode-000 folder does not stop root");
        return;
    }
    remove_stale_locked();
    let home = Scratch::new("locked");
    let locked = home.0.join("locked");
    std::fs::create_dir(&locked).unwrap();
    set_mode(&locked, 0o000);
    let unlock = Unlock(locked.clone());
    let dest = locked.join("sub");
    let dest = dest.to_str().unwrap();
    let cases: [&[&str]; 3] = [
        &["--print-plist", "--dev", "--dest", dest],
        &["--dev", "--binary", "/usr/bin/true", "--dest", dest],
        &["--binary", "/usr/bin/true", "--dest", dest],
    ];
    for args in cases {
        let mut command = Command::new("sh");
        command
            .arg(root().join("scripts/bundle-macos.sh"))
            .args(args)
            .env("HOME", &home.0)
            .env("HYPERME_LOCAL_IDENTITY", "-");
        let out = ended_within(command, 30);
        let out = out.unwrap_or_else(|| panic!("{args:?}: still running after 30 s"));
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(2), "{args:?}: {stderr}");
        assert!(stderr.contains("cannot open"), "{args:?}: {stderr}");
        assert!(
            stderr.contains(locked.to_str().unwrap()),
            "{args:?}: {stderr}"
        );
        assert!(out.stdout.is_empty(), "{args:?}: printed a plist");
    }
    drop(unlock);
    let left: Vec<_> = std::fs::read_dir(&home.0).unwrap().flatten().collect();
    assert_eq!(left.len(), 1, "{left:?}");
    assert_eq!(std::fs::read_dir(&locked).unwrap().count(), 0);
}

/// Removes this test's scratch folders older than ten minutes: a run killed before its guard
/// ran (a timeout, a stopped `cargo test`) leaves its mode-000 folder; it is opened, then removed.
#[cfg(unix)]
fn remove_stale_locked() {
    let ten_minutes = std::time::Duration::from_secs(600);
    for entry in std::fs::read_dir(std::env::temp_dir()).unwrap().flatten() {
        let name = entry.file_name();
        if !name.to_string_lossy().starts_with("hyperme-841-locked-") {
            continue;
        }
        let old = entry
            .metadata()
            .and_then(|m| m.modified())
            .is_ok_and(|t| t.elapsed().is_ok_and(|age| age > ten_minutes));
        if old {
            let locked = entry.path().join("locked");
            if locked.exists() {
                set_mode(&locked, 0o700);
            }
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

/// The text of the shell function `name` in the bundle script, from its first line to its `}`.
fn shell_function(name: &str) -> String {
    let script = std::fs::read_to_string(root().join("scripts/bundle-macos.sh")).unwrap();
    let start = script
        .find(&format!("\n{name}() "))
        .unwrap_or_else(|| panic!("{name}"));
    let body = &script[start + 1..];
    let end = if body.lines().next().unwrap().trim_end().ends_with('}') {
        body.find('\n').unwrap()
    } else {
        body.find("\n}\n").unwrap() + 2
    };
    body[..end].to_owned()
}

/// #846, T-1 AC-10: the walk over the folders above one stops on `.` and on an empty path, where
/// `dirname` stops moving, and on the root; it still finds a folder above.
#[test]
fn the_walk_over_parent_folders_stops_on_dot_and_empty() {
    let functions = format!(
        "{}\n{}\n",
        shell_function("folder_id"),
        shell_function("above_is")
    );
    for (start, want, expected) in [
        (".", "nothing", 1),
        ("", "nothing", 1),
        ("relative/sub", "nothing", 1),
        ("/", "nothing", 1),
        ("/usr/bin", "$(folder_id /)", 0),
    ] {
        let mut command = Command::new("sh");
        command.arg("-c").arg(format!(
            "{functions}\nabove_is \"{start}\" \"{want}\"\nexit $?"
        ));
        let out =
            ended_within(command, 10).unwrap_or_else(|| panic!("above_is {start:?} never ended"));
        assert_eq!(out.status.code(), Some(expected), "{start:?}: {out:?}");
    }
}

/// Whether the bundle `app`'s Info.plist has the key `key`, by `plutil`.
#[cfg(target_os = "macos")]
fn plist_has(app: &Path, key: &str) -> bool {
    Command::new("plutil")
        .args(["-extract", key, "raw", "-o", "-"])
        .arg(app.join("Contents/Info.plist"))
        .output()
        .unwrap()
        .status
        .success()
}

/// #835 line 1, T-1 AC-8: a test copy of a release bundle (made with `ditto`, as a script would)
/// declares `hyperme://`; `strip_url_scheme` (`scripts/signing.sh`) removes the declaration and
/// signs the copy again under the same identifier, so the copy verifies and Launch Services is
/// never told the copy opens `hyperme://`. The release it was copied from is untouched.
#[cfg(target_os = "macos")]
#[test]
fn a_copy_of_a_release_bundle_loses_its_url_scheme_and_still_verifies() {
    use crate::install::INSTALLED_IDENTIFIER;
    let home = Scratch::new("strip");
    let release_dir = home.0.join("release");
    let out = script(
        &home.0,
        &[
            "--register-scheme",
            "--binary",
            "/usr/bin/true",
            "--dest",
            release_dir.to_str().unwrap(),
        ],
    );
    assert!(out.status.success(), "{out:?}");
    let release = release_dir.join("HyperMe.app");
    assert!(plist_has(&release, "CFBundleURLTypes"));
    // Signed as a release is, with the hardened runtime and the app's entitlements.
    sign_as_release(&release);
    let copy = home.0.join("copy/HyperMe.app");
    copy_bundle(&release, &copy);
    assert!(plist_has(&copy, "CFBundleURLTypes"), "the copy kept it");

    // A copy whose Info.plist it cannot write is refused, never passed as stripped.
    let plist = copy.join("Contents/Info.plist");
    set_mode(&plist, 0o444);
    let out = strip(&home.0, &copy);
    set_mode(&plist, 0o644);
    assert_eq!(out.status.code(), Some(2), "{out:?}");
    assert!(plist_has(&copy, "CFBundleURLTypes"));

    let out = strip(&home.0, &copy);
    assert!(out.status.success(), "{out:?}");
    assert!(!plist_has(&copy, "CFBundleURLTypes"));
    assert!(plist_has(&copy, "CFBundleIdentifier"));
    assert_eq!(signed_identifier(&copy), INSTALLED_IDENTIFIER);
    let verify = Command::new("codesign")
        .args(["--verify", "--strict"])
        .arg(&copy)
        .output()
        .unwrap();
    assert!(verify.status.success(), "{verify:?}");
    // Ad hoc whatever identity the machine has, and the release's runtime and entitlements kept.
    let details = signature(&copy);
    assert!(details.contains("Signature=adhoc"), "{details}");
    assert!(details.contains("runtime)"), "{details}");
    assert!(
        entitlements(&copy).contains("com.apple.security.device.audio-input"),
        "{}",
        entitlements(&copy)
    );
    assert!(
        plist_has(&release, "CFBundleURLTypes"),
        "the release changed"
    );

    // Not a bundle: refused, nothing signed.
    let out = strip(&home.0, &home.0.join("copy"));
    assert_eq!(out.status.code(), Some(2), "{out:?}");
}

/// Runs `strip_url_scheme` from `scripts/signing.sh` on `app`, `HOME` set to `home`.
#[cfg(target_os = "macos")]
fn strip(home: &Path, app: &Path) -> Output {
    strip_command(home, app).output().unwrap()
}

#[cfg(target_os = "macos")]
fn strip_command(home: &Path, app: &Path) -> Command {
    let mut command = Command::new("sh");
    command
        .arg("-c")
        .arg(". scripts/signing.sh && strip_url_scheme \"$1\"")
        .arg("strip")
        .arg(app)
        .current_dir(root())
        .env("HOME", home);
    command
}

/// Signs `app` ad hoc as a release is signed: the hardened runtime and the app's entitlement.
/// The entitlement is written without the repository file's comment, which `codesign` on this
/// macOS refuses to parse.
#[cfg(target_os = "macos")]
fn sign_as_release(app: &Path) {
    let file = app.with_extension("entitlements");
    std::fs::write(
        &file,
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8"?>"#,
            "\n<plist version=\"1.0\"><dict><key>com.apple.security.device.audio-input</key>",
            "<true/></dict></plist>\n"
        ),
    )
    .unwrap();
    let out = Command::new("codesign")
        .args([
            "--force",
            "--sign",
            "-",
            "--options",
            "runtime",
            "--entitlements",
        ])
        .arg(&file)
        .arg(app)
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
}

/// Copies the bundle `from` to `to` with `ditto`, as a script would.
#[cfg(target_os = "macos")]
fn copy_bundle(from: &Path, to: &Path) {
    let status = Command::new("ditto").arg(from).arg(to).status().unwrap();
    assert!(status.success());
}

/// What `codesign -dv` says of `app`.
#[cfg(target_os = "macos")]
fn signature(app: &Path) -> String {
    let out = Command::new("codesign")
        .args(["-dvvv"])
        .arg(app)
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stderr).into_owned()
}

/// The entitlements `app` is signed with.
#[cfg(target_os = "macos")]
fn entitlements(app: &Path) -> String {
    let out = Command::new("codesign")
        .args(["-d", "--entitlements", "-", "--xml"])
        .arg(app)
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// The code hash line of `app`'s signature: it changes whenever the bundle is signed again.
#[cfg(target_os = "macos")]
fn cdhash(app: &Path) -> String {
    signature(app)
        .lines()
        .find(|l| l.starts_with("CDHash="))
        .unwrap_or_else(|| panic!("{}", signature(app)))
        .to_owned()
}

/// T-1 AC-8, the verifier of PR 906: `strip_url_scheme` changes only a test copy. It refuses,
/// with exit 2 and the bundle untouched (still declaring `hyperme://`, the same signature): a
/// bundle in `~/Applications` (the installed app's place and identifier, with a scratch `HOME`),
/// reached directly, through `..`, through a link to the folder, or in another case; a link to a
/// bundle; a bundle outside the repository's `target/` and `$TMPDIR`; and a bundle inside another
/// bundle. The dev app's identifier changes nothing: in `~/Applications` it is refused too.
#[cfg(target_os = "macos")]
#[test]
fn strip_url_scheme_changes_only_a_test_copy() {
    let home = Scratch::new("strip-refuse");
    let h = &home.0;
    let release_dir = h.join("release");
    let out = script(
        h,
        &[
            "--register-scheme",
            "--binary",
            "/usr/bin/true",
            "--dest",
            release_dir.to_str().unwrap(),
        ],
    );
    assert!(out.status.success(), "{out:?}");
    let release = release_dir.join("HyperMe.app");
    let out = script(
        h,
        &[
            "--dev",
            "--binary",
            "/usr/bin/true",
            "--dest",
            h.join("dev").to_str().unwrap(),
        ],
    );
    assert!(out.status.success(), "{out:?}");
    let dev = h.join("dev/HyperMe Dev.app");
    // A dev bundle that declares the scheme, as a hand-made one could.
    let plist = dev.join("Contents/Info.plist");
    let added = Command::new("plutil")
        .args([
            "-insert",
            "CFBundleURLTypes",
            "-json",
            r#"[{"CFBundleURLSchemes":["hyperme"]}]"#,
        ])
        .arg(&plist)
        .status()
        .unwrap();
    assert!(added.success());

    let installed = h.join("Applications/HyperMe.app");
    copy_bundle(&release, &installed);
    let installed_dev = h.join("Applications/HyperMe Dev.app");
    copy_bundle(&dev, &installed_dev);
    std::os::unix::fs::symlink(h.join("Applications"), h.join("apps-link")).unwrap();
    std::os::unix::fs::symlink(h.join("copy-a/HyperMe.app"), h.join("bundle-link")).unwrap();
    copy_bundle(&release, &h.join("copy-a/HyperMe.app"));
    copy_bundle(&release, &h.join("elsewhere/HyperMe.app"));
    copy_bundle(
        &release,
        &h.join("Outer.app/Contents/Resources/HyperMe.app"),
    );
    std::fs::write(h.join("Outer.app/Contents/Info.plist"), "<plist/>").unwrap();
    // $TMPDIR for the "outside" case: a folder of the scratch home that holds none of the others.
    let tmp = h.join("tmp");
    std::fs::create_dir(&tmp).unwrap();

    let cases: Vec<(PathBuf, Option<&Path>, &str)> = vec![
        (installed.clone(), None, "Applications"),
        (
            h.join("Applications/../Applications/HyperMe.app"),
            None,
            "Applications",
        ),
        (h.join("apps-link/HyperMe.app"), None, "Applications"),
        (h.join("APPLICATIONS/HyperMe.app"), None, "Applications"),
        (installed_dev.clone(), None, "Applications"),
        (h.join("bundle-link"), None, "not an app bundle"),
        (h.join("elsewhere/HyperMe.app"), Some(&tmp), "outside"),
        (
            h.join("Outer.app/Contents/Resources/HyperMe.app"),
            None,
            "inside an app bundle",
        ),
    ];
    for (app, tmpdir, why) in cases {
        let real = std::fs::canonicalize(&app).unwrap_or_else(|_| app.clone());
        let before = cdhash(&real);
        let mut command = strip_command(h, &app);
        if let Some(tmpdir) = tmpdir {
            command.env("TMPDIR", tmpdir);
        }
        let out = command.output().unwrap();
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(2), "{app:?}: {stderr}");
        assert!(stderr.contains(why), "{app:?}: {stderr}");
        assert!(plist_has(&real, "CFBundleURLTypes"), "{app:?} was stripped");
        assert_eq!(cdhash(&real), before, "{app:?} was signed again");
    }
    // The same copy in a test place is changed: the refusals above are by place, not by bundle.
    let out = strip(h, &h.join("copy-a/HyperMe.app"));
    assert!(out.status.success(), "{out:?}");
}

#[cfg(unix)]
fn set_mode(path: &Path, mode: u32) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
}
