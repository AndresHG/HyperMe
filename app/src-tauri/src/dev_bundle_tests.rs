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
