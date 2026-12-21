// Spec 1192, slice 0, the spike (R-7, D-5). Never merged: its numbers go to docs/results/.
//
// The question: after one `setFrame:display:` on the pill panel (a non-activating, transparent
// NSPanel whose content view is a WKWebView, as tauri-nspanel makes it), does WebKit draw the old
// layout displaced for any frame?
//
//   spike PIN
//
// PIN is start, centre or end (the capsule pinned left, centred or right by flex, the panel's
// height fixed) or top or bottom (pinned by align-items, the width fixed). The capsule is
// 160 x 40 px with 4 px of margin on every side. The panel shows at its small frame, then every
// second makes one `setFrame:display:` to its large frame and back, keeping the pinned side still
// on screen: 1 s grow, 2 s shrink, 3 s grow, 4 s shrink, and quits at 5 s. Each step writes
// `step <uptime ns> grow|shrink x y w h` (AppKit points) to stdout, and `window <number>` first.
//
// Runs only on a GitHub-hosted macOS runner (rig/probe/guard.sh's checks).

import AppKit
import WebKit

let env = ProcessInfo.processInfo.environment
guard env["GITHUB_ACTIONS"] == "true", env["RUNNER_ENVIRONMENT"] == "github-hosted",
      NSUserName() == "runner", env["ImageOS"]?.hasPrefix("macos") == true else {
    FileHandle.standardError.write("REFUSED: the setFrame spike runs only on a GitHub-hosted macOS runner\n".data(using: .utf8)!)
    exit(2)
}
let pins = ["start": ("flex-start", "center"), "centre": ("center", "center"), "end": ("flex-end", "center"),
            "top": ("center", "flex-start"), "bottom": ("center", "flex-end")]
guard CommandLine.arguments.count == 2, let pin = pins[CommandLine.arguments[1]] else {
    FileHandle.standardError.write("usage: spike start|centre|end|top|bottom\n".data(using: .utf8)!)
    exit(64)
}
let name = CommandLine.arguments[1]
let horizontal = ["start", "centre", "end"].contains(name)
let small = NSSize(width: 200, height: 60)
let large = horizontal ? NSSize(width: 320, height: 60) : NSSize(width: 200, height: 120)

let html = """
<!doctype html><html><head><style>
html, body { margin: 0; height: 100%; background: transparent; overflow: hidden; }
body { display: flex; justify-content: \(pin.0); align-items: \(pin.1); box-sizing: border-box; padding: 4px; }
#capsule { width: 160px; height: 40px; flex: none; border-radius: 20px; background: rgb(20, 20, 24); }
</style></head><body><div id="capsule"></div></body></html>
"""

func say(_ line: String) {
    print(line)
    fflush(stdout)
}

let app = NSApplication.shared
app.setActivationPolicy(.accessory)
let screen = NSScreen.screens.first?.frame ?? NSRect(x: 0, y: 0, width: 1280, height: 800)
let panel = NSPanel(contentRect: NSRect(x: screen.midX - small.width / 2, y: screen.midY - small.height / 2,
                                        width: small.width, height: small.height),
                    styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: false)
panel.title = "Pill setFrame spike"
panel.isOpaque = false
panel.backgroundColor = .clear
panel.hasShadow = false
panel.level = .floating
panel.isFloatingPanel = true
panel.becomesKeyOnlyIfNeeded = true
let web = WKWebView(frame: NSRect(origin: .zero, size: small), configuration: WKWebViewConfiguration())
web.setValue(false, forKey: "drawsBackground")
web.autoresizingMask = [.width, .height]
panel.contentView = web
web.loadHTMLString(html, baseURL: nil)
panel.orderFrontRegardless()

/// The frame of `size` that keeps the pinned side of `from` still (the centre for centre).
func anchored(_ from: NSRect, _ size: NSSize) -> NSRect {
    var r = NSRect(origin: from.origin, size: size)
    switch name {
    case "start": break
    case "end": r.origin.x = from.maxX - size.width
    case "centre": r.origin.x = from.midX - size.width / 2
    // AppKit's y grows upward: the top stays still when the bottom moves.
    case "top": r.origin.y = from.maxY - size.height
    case "bottom": break
    default: break
    }
    return r
}

DispatchQueue.main.asyncAfter(deadline: .now() + 0.5) { say("window \(panel.windowNumber)") }
for (i, grow) in [true, false, true, false].enumerated() {
    DispatchQueue.main.asyncAfter(deadline: .now() + Double(i + 1)) {
        let to = anchored(panel.frame, grow ? large : small)
        let t = DispatchTime.now().uptimeNanoseconds
        // The one step: one setFrame:display:, on the main thread.
        panel.setFrame(to, display: true)
        say(String(format: "step %llu %@ %.1f %.1f %.1f %.1f", t, grow ? "grow" : "shrink", to.minX, to.minY, to.width, to.height))
    }
}
DispatchQueue.main.asyncAfter(deadline: .now() + 5) { exit(0) }
app.run()
