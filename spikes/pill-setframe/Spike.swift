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
// 160 x 40 px with 4 px of margin on every side. The panel shows at its small frame and waits for
// the page's first paint (run 50878297073: WebKit's first paint came up to 2 s after the window,
// so its first steps resized a blank page). It writes `window <number>`, then `painted <uptime
// ns>`; from then, every 0.5 s, one `setFrame:display:` to its large frame and back, keeping the
// pinned side still on screen, eight steps (grow, shrink, ...), each written as
// `step <uptime ns> grow|shrink x y w h` (AppKit points), and it quits 1.5 s after the last.
//
// A 4 x 4 px marker in the top-left corner changes its colour at every animation frame, at an
// alpha of 2 to 4% (5 to 10 of 255), under the sampler's threshold of 32: it is never in the box
// or a cut, but every frame WebKit draws changes pixels, so ScreenCaptureKit sends each composed
// frame as complete rather than idle, and a frame after a step is seen even when the capsule's
// own pixels do not change (run 50878297073 saw about one complete frame per step).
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
#marker { position: fixed; left: 0; top: 0; width: 4px; height: 4px; }
</style></head><body><div id="marker"></div><div id="capsule"></div><script>
let n = 0;
const marker = document.getElementById("marker");
function frame() {
  n += 1;
  marker.style.background = n % 2 ? "rgba(0, 0, 0, 0.02)" : "rgba(0, 0, 255, 0.04)";
  if (n === 2) window.webkit.messageHandlers.painted.postMessage(n);
  requestAnimationFrame(frame);
}
requestAnimationFrame(frame);
</script></body></html>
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
/// The page's second animation frame: it has drawn, so the steps can start.
final class Painted: NSObject, WKScriptMessageHandler {
    var done = false
    func userContentController(_ controller: WKUserContentController, didReceive message: WKScriptMessage) {
        guard !done else { return }
        done = true
        say("painted \(DispatchTime.now().uptimeNanoseconds)")
        startSteps()
    }
}
let painted = Painted()
let configuration = WKWebViewConfiguration()
configuration.userContentController.add(painted, name: "painted")
let web = WKWebView(frame: NSRect(origin: .zero, size: small), configuration: configuration)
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

DispatchQueue.main.asyncAfter(deadline: .now() + 0.2) { say("window \(panel.windowNumber)") }
// No first paint in 15 s: quit, and the job says so.
DispatchQueue.main.asyncAfter(deadline: .now() + 15) { if !painted.done { exit(3) } }

func startSteps() {
  for i in 0..<8 {
    let grow = i % 2 == 0
    DispatchQueue.main.asyncAfter(deadline: .now() + 0.5 * Double(i + 1)) {
        let to = anchored(panel.frame, grow ? large : small)
        let t = DispatchTime.now().uptimeNanoseconds
        // The one step: one setFrame:display:, on the main thread.
        panel.setFrame(to, display: true)
        say(String(format: "step %llu %@ %.1f %.1f %.1f %.1f", t, grow ? "grow" : "shrink", to.minX, to.minY, to.width, to.height))
    }
  }
  DispatchQueue.main.asyncAfter(deadline: .now() + 5.5) { exit(0) }
}
app.run()
