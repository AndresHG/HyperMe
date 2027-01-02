// swift-tools-version:6.0
// HyperMe's native bubble on the Mac (spec 391, D-8): a static library linked into the app's own
// binary by hyperme-platform's build.rs through swift-rs. Only plain C functions cross into Rust
// (Sources/HyperMeBubble/CInterface.swift); every decision stays in Rust.
import PackageDescription

// The Hyper spike (`HyperSpike`) is compiled only for the gate: hyperme-platform's build.rs runs
// `swift build` with Cargo's CARGO_FEATURE_GATE391 set by its gate391 feature. By hand:
// `HYPERME_SWIFT_HYPER_SPIKE=1 swift build`.
let env = Context.environment
let spike: [SwiftSetting] =
    env["CARGO_FEATURE_GATE391"] != nil || env["HYPERME_SWIFT_HYPER_SPIKE"] == "1"
    ? [.define("HYPER_SPIKE")] : []
// The quick panel's motions recorded from the screen (issue 1243), on a hosted Mac only
// (approve-images.yml): test code, never in the library.
let frames: [SwiftSetting] =
    env["HYPERME_SWIFT_MOTION_FRAMES"] == "1" ? [.define("MOTION_FRAMES")] : []

// The rig build's own marks (`DictationPill`), from Cargo's `rig` feature as above. Never in a release:
// scripts/release-symbols.sh looks for them in its bytes.
let rig: [SwiftSetting] = env["CARGO_FEATURE_RIG"] != nil ? [.define("RIG_MARKS")] : []

let package = Package(
    name: "HyperMeBubble",
    // The app's minimum (LSMinimumSystemVersion in scripts/bundle-macos.sh), which build.rs
    // passes to swift-rs and .cargo/config.toml to rustc.
    platforms: [.macOS("14.2")],
    products: [
        .library(name: "HyperMeBubble", type: .static, targets: ["HyperMeBubble"])
    ],
    targets: [
        .target(name: "HyperMeBubble", swiftSettings: spike + rig),
        // `panel-model/` holds the quick panel's golden model files (spec 1049, AC-3), which Rust's
        // tests write and QuickPanelTests reads through `#filePath`, not as bundle resources.
        .testTarget(
            name: "HyperMeBubbleTests", dependencies: ["HyperMeBubble"], exclude: ["panel-model"],
            swiftSettings: spike + frames),
    ]
)
