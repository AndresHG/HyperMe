//! Builds and links the native bubble's Swift package (spec 391, D-8, design.md "How it is built
//! and linked"), only when the target is macOS. `#[cfg]` in a build script names the host, so the
//! target is read from `CARGO_CFG_TARGET_OS`; Linux and Windows builds never need Swift.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("macos") {
        return;
    }
    #[cfg(target_os = "macos")]
    mac::link();
    #[cfg(not(target_os = "macos"))]
    panic!("the native bubble's Swift package builds only on a Mac host");
}

#[cfg(target_os = "macos")]
mod mac {
    use std::path::{Path, PathBuf};
    use std::process::Command;

    const PACKAGE: &str = "HyperMeBubble";
    const PATH: &str = "swift/HyperMeBubble";
    /// The app's minimum macOS (`LSMinimumSystemVersion` in scripts/bundle-macos.sh); the same
    /// value as `MACOSX_DEPLOYMENT_TARGET` in .cargo/config.toml, so the Swift runtime and its
    /// concurrency library link from /usr/lib/swift instead of an `@rpath` back-deploy copy.
    const MACOS_MIN: &str = "14.2";
    /// Every function of the C interface (CInterface.swift); each must be a global symbol.
    const SYMBOLS: &[&str] = &[
        "hm_bubble_create",
        "hm_bubble_show",
        "hm_bubble_place",
        "hm_bubble_set_label",
        "hm_bubble_set_ring",
        "hm_bubble_set_waiting",
        "hm_bubble_set_sheet_open",
        "hm_bubble_set_activity",
        "hm_bubble_set_level",
        "hm_bubble_set_countdown",
        "hm_bubble_set_awake",
        "hm_bubble_set_drag_probe",
        "hm_bubble_focus",
        "hm_bubble_black_pill",
        // Spec 1049: the native quick panel (QuickPanelCInterface.swift, interface.md).
        "hm_panel_create",
        "hm_panel_geometry_context",
        "hm_panel_open",
        "hm_panel_update",
        "hm_panel_place",
        "hm_panel_close",
        "hm_panel_focus_box",
        "hm_panel_is_key",
        // Spec 1293: Apple's recognizer for a meeting's sound (SpeechReader.swift).
        "hm_reader_look",
        "hm_reader_open",
        "hm_reader_feed",
        "hm_reader_end",
        "hm_reader_close",
        // Spec 1293: the red sign of a meeting (MeetingSign.swift).
        "hm_sign_create",
        "hm_sign_draw",
        "hm_sign_place",
        "hm_sign_words",
        "hm_sign_hide",
        "hm_sign_shows",
    ];

    pub fn link() {
        let found = Command::new("xcrun")
            .args(["--find", "swift"])
            .output()
            .is_ok_and(|out| out.status.success());
        if !found {
            panic!(
                "hyperme-platform needs Swift to build the native bubble on macOS: install Xcode \
                 or the Command Line Tools (`xcode-select --install`)."
            );
        }
        // The Hyper spike is compiled only for the gate's builds: `swift build` inherits Cargo's
        // CARGO_FEATURE_GATE391, and Package.swift defines HYPER_SPIKE from it. Each feature set
        // has its own OUT_DIR, so its own Swift build.
        swift_rs::SwiftLinker::new(MACOS_MIN)
            .with_package(PACKAGE, PATH)
            .link();
        let out = PathBuf::from(std::env::var("OUT_DIR").expect("cargo sets OUT_DIR"));
        let archive = find_archive(&out.join("swift-rs").join(PACKAGE)).unwrap_or_else(|| {
            panic!("swift build made no lib{PACKAGE}.a under {}", out.display())
        });
        check_global(&archive);
    }

    fn find_archive(dir: &Path) -> Option<PathBuf> {
        let name = format!("lib{PACKAGE}.a");
        for entry in std::fs::read_dir(dir).ok()?.flatten() {
            let path = entry.path();
            if path.is_dir() {
                if let Some(found) = find_archive(&path) {
                    return Some(found);
                }
            } else if path.file_name().is_some_and(|n| n == name.as_str()) {
                return Some(path);
            }
        }
        None
    }

    /// Fails the build, rather than swift-rs's warning and a link error later, when Xcode 27's
    /// SwiftPM left the `@_cdecl` exports internal (design.md, "Xcode 27 and `@_cdecl`").
    fn check_global(archive: &Path) {
        let nm = Command::new("nm")
            .arg(archive)
            .output()
            .expect("nm runs (Xcode or the Command Line Tools)");
        let table = String::from_utf8_lossy(&nm.stdout);
        let missing: Vec<&str> = SYMBOLS
            .iter()
            .copied()
            .filter(|symbol| {
                let global = format!(" T _{symbol}");
                !table.lines().any(|line| line.ends_with(&global))
            })
            .collect();
        if !missing.is_empty() {
            panic!(
                "the native bubble's symbols are not global in {}: {}. Xcode 27 keeps @_cdecl \
                 exports of static Swift products internal; run `rustup component add \
                 llvm-tools` so swift-rs can promote them, then build again.",
                archive.display(),
                missing.join(", ")
            );
        }
    }
}
