//! The installed app must serve its embedded pages. Since the pages moved to Vite (spec 257),
//! tauri.conf.json has a `devUrl`, and a build without the `custom-protocol` feature loads that
//! Vite server instead: with none running, every window was white. The first V0.1 install,
//! built by scripts/bundle-macos.sh with plain cargo, opened a white Home (28 November 2026).

use std::path::Path;

fn read(relative: &str) -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    std::fs::read_to_string(root.join(relative)).unwrap()
}

#[test]
fn the_bundle_script_builds_with_the_embedded_pages() {
    let script = read("scripts/bundle-macos.sh");
    let builds: Vec<&str> = script
        .lines()
        .filter(|line| !line.trim_start().starts_with('#') && line.contains("cargo build"))
        .collect();
    assert!(
        !builds.is_empty(),
        "bundle-macos.sh no longer runs cargo build"
    );
    for line in builds {
        assert!(
            line.contains("--features custom-protocol"),
            "bundle-macos.sh builds without the custom-protocol feature, so the app would load \
             the Vite dev server and show white windows: {line}"
        );
    }
}

#[test]
fn the_custom_protocol_feature_turns_on_tauris() {
    let manifest = read("app/src-tauri/Cargo.toml");
    assert!(
        manifest.contains(r#"custom-protocol = ["tauri/custom-protocol"]"#),
        "app/src-tauri/Cargo.toml lost its custom-protocol feature"
    );
}

/// The Info.plist bundle-macos.sh would write, with `args` and `HOME` set to `home`.
fn plist(home: &Path, args: &[&str]) -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let out = std::process::Command::new("sh")
        .arg(root.join("scripts/bundle-macos.sh"))
        .arg("--print-plist")
        .args(args)
        .env("HOME", home)
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    String::from_utf8(out.stdout).unwrap()
}

/// #140: only the installed app (or a release, which asks with --register-scheme) declares
/// `hyperme://`. A test bundle built into a temporary folder must not, or Launch Services could
/// send the owner's links to that copy instead of ~/Applications/HyperMe.app.
#[test]
fn only_the_installed_or_released_app_registers_the_url_scheme() {
    let home = std::env::temp_dir().join("hyperme-bundle-plist-test");
    let scheme = "<string>hyperme</string>";

    let installed = plist(&home, &[]);
    assert!(installed.contains("CFBundleURLTypes") && installed.contains(scheme));
    let explicit = home.join("Applications");
    let installed = plist(&home, &["--dest", explicit.to_str().unwrap()]);
    assert!(installed.contains("CFBundleURLTypes"), "{installed}");

    let test_copy = plist(&home, &["--dest", "/tmp/somewhere"]);
    assert!(
        test_copy.contains("<key>CFBundleIdentifier</key>"),
        "{test_copy}"
    );
    assert!(!test_copy.contains("CFBundleURLTypes"), "{test_copy}");

    let release = plist(&home, &["--dest", "/tmp/somewhere", "--register-scheme"]);
    assert!(release.contains("CFBundleURLTypes") && release.contains(scheme));
}

/// #140: the release script asks for the scheme, since it bundles into a temporary folder.
#[test]
fn the_release_script_registers_the_url_scheme() {
    let script = read("scripts/release-macos.sh");
    let calls: Vec<&str> = script
        .lines()
        .filter(|l| l.trim_start().starts_with("scripts/bundle-macos.sh"))
        .collect();
    assert!(!calls.is_empty());
    for call in calls {
        assert!(call.contains("--register-scheme"), "{call}");
    }
}
