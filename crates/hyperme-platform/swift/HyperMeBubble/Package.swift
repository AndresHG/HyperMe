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

let package = Package(
    name: "HyperMeBubble",
    // The app's minimum (LSMinimumSystemVersion in scripts/bundle-macos.sh), which build.rs
    // passes to swift-rs and .cargo/config.toml to rustc.
    platforms: [.macOS(.v13)],
    products: [
        .library(name: "HyperMeBubble", type: .static, targets: ["HyperMeBubble"])
    ],
    targets: [
        .target(name: "HyperMeBubble", swiftSettings: spike),
        .testTarget(name: "HyperMeBubbleTests", dependencies: ["HyperMeBubble"], swiftSettings: spike),
    ]
)
