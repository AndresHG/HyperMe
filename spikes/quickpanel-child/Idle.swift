// Spec 1049, slice 0 (section 7.3, risk 4): what linking SwiftUI costs a program that never opens
// a SwiftUI view. The same idle program, a 96 pt panel standing in for Hyper, is built twice:
//
//   swiftc -O spikes/quickpanel-child/Idle.swift -o idle-appkit
//   swiftc -O -D SWIFTUI spikes/quickpanel-child/Idle.swift -o idle-swiftui
//
// The second imports SwiftUI and holds a function that would build an NSHostingView, never
// called, so the framework is linked and loaded at launch as it would be in HyperMe. The job
// reads each one's physical footprint after it settles (scripts/quick-panel-spike.sh). It opens a
// window, so it refuses to run anywhere but a GitHub-hosted macOS runner.

import AppKit
#if SWIFTUI
import SwiftUI

func neverOpened() -> NSView { NSHostingView(rootView: Text("never shown")) }
#endif

let env = ProcessInfo.processInfo.environment
guard env["GITHUB_ACTIONS"] == "true", env["RUNNER_ENVIRONMENT"] == "github-hosted",
      NSUserName() == "runner", env["ImageOS"]?.hasPrefix("macos") == true else {
    FileHandle.standardError.write("REFUSED: the idle program runs only on a GitHub-hosted macOS runner; it opens a window\n".data(using: .utf8)!)
    exit(2)
}
#if SWIFTUI
// Read, never true: keeps the function in the binary without calling it.
if env["NEVER_SET_QUICK_PANEL_SPIKE"] == "open" { _ = neverOpened() }
#endif

let app = NSApplication.shared
app.setActivationPolicy(.accessory)
let usable = NSScreen.main!.visibleFrame
let panel = NSPanel(contentRect: NSRect(x: usable.maxX - 120, y: usable.minY + 24, width: 96, height: 96),
                    styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: false)
panel.backgroundColor = .systemPurple
panel.orderFrontRegardless()
app.run()
