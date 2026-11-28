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
