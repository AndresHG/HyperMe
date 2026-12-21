// Spec 1192, slice 0, the spike (R-7, D-5). Never merged: its numbers go to docs/results/.
//
// The question: after one `setFrame:display:` on the pill panel (a non-activating, transparent
// NSPanel whose content view is a WKWebView, as tauri-nspanel makes it), does WebKit draw the old
// layout displaced for any frame?
//
//   spike PIN SIGNALS
//
// PIN is start, centre or end (the capsule pinned left, centred or right by flex, the panel's
// height fixed) or top or bottom (pinned by align-items, the width fixed). The capsule is
// 160 x 40 px with 4 px of margin on every side. The panel shows at its small frame and writes
// `window <number>`. Then it waits for two things, in this order (review of 1eface2): the file
// SIGNALS.go, which run.sh makes once the sampler's first line has arrived, so no step comes
// before the stream sees the window; and the page's first paint (run 50878297073: WebKit's first
// paint came up to 2 s after the window, so its first steps resized a blank page), written as
// `painted <uptime ns>`. From then, every 0.5 s, one `setFrame:display:` to its large frame and
// back, keeping the pinned side still on screen, eight steps (grow, shrink, ...), each written as
// `step <uptime ns> grow|shrink x y w h` (AppKit points, the time just before the call) and
// `stepped <uptime ns>` (just after it returned: the main thread, and the marker, were blocked
// between the two). It stays on screen until run.sh makes
// SIGNALS.stop, after the sampler has ended (a window that closes under the stream stops it), and
// exits 0; 3 when there is no go or no paint in 20 s, 4 when there is no stop in 30 s after it.
//
// A 2 x 2 pt native marker, a layer-backed view above the web view in the top-left corner,
// changes its colour at every tick of the display (a CADisplayLink), at an alpha of 2 to 4% (5 to
// 10 of 255), under the sampler's threshold of 32: it is never in the box or a cut, but every
// display frame changes the window's pixels, so ScreenCaptureKit sends each composed frame as
// complete rather than idle, and a frame after a step is seen even when the capsule's own pixels
// do not change (run 50878297073 saw about one complete frame per step). It is native so that it
// ticks with the display whatever WebKit does; the page has no animation loop.
//
// Runs only on a GitHub-hosted macOS runner (rig/probe/guard.sh's checks).

import AppKit
import QuartzCore
import WebKit

let env = ProcessInfo.processInfo.environment
guard env["GITHUB_ACTIONS"] == "true", env["RUNNER_ENVIRONMENT"] == "github-hosted",
      NSUserName() == "runner", env["ImageOS"]?.hasPrefix("macos") == true else {
    FileHandle.standardError.write("REFUSED: the setFrame spike runs only on a GitHub-hosted macOS runner\n".data(using: .utf8)!)
    exit(2)
}
let pins = ["start": ("flex-start", "center"), "centre": ("center", "center"), "end": ("flex-end", "center"),
            "top": ("center", "flex-start"), "bottom": ("center", "flex-end")]
guard CommandLine.arguments.count == 3, let pin = pins[CommandLine.arguments[1]] else {
    FileHandle.standardError.write("usage: spike start|centre|end|top|bottom SIGNALS\n".data(using: .utf8)!)
    exit(64)
}
let name = CommandLine.arguments[1]
let signals = CommandLine.arguments[2]
let horizontal = ["start", "centre", "end"].contains(name)
let small = NSSize(width: 200, height: 60)
let large = horizontal ? NSSize(width: 320, height: 60) : NSSize(width: 200, height: 120)

let html = """
<!doctype html><html><head><style>
html, body { margin: 0; height: 100%; background: transparent; overflow: hidden; }
body { display: flex; justify-content: \(pin.0); align-items: \(pin.1); box-sizing: border-box; padding: 4px; }
#capsule { width: 160px; height: 40px; flex: none; border-radius: 20px; background: rgb(20, 20, 24); }
</style></head><body><div id="capsule"></div><script>
// Two animation frames after the load the capsule has been drawn: say so once.
requestAnimationFrame(() => requestAnimationFrame(() => window.webkit.messageHandlers.painted.postMessage(1)));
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
/// The page's second animation frame: it has drawn. The steps start once run.sh's go is there too.
final class Painted: NSObject, WKScriptMessageHandler {
    var done = false
    var at: UInt64 = 0
    func userContentController(_ controller: WKUserContentController, didReceive message: WKScriptMessage) {
        guard !done else { return }
        done = true
        at = DispatchTime.now().uptimeNanoseconds
        if go { say("painted \(at)"); startSteps() }
    }
}
/// Run.sh's signals, files it makes: `go` once the sampler's first line has arrived, `stop` once
/// the sampler has ended.
func signalled(_ what: String) -> Bool { FileManager.default.fileExists(atPath: signals + "." + what) }
var go = false
let painted = Painted()
let configuration = WKWebViewConfiguration()
configuration.userContentController.add(painted, name: "painted")
let web = WKWebView(frame: NSRect(origin: .zero, size: small), configuration: configuration)
web.setValue(false, forKey: "drawsBackground")
web.autoresizingMask = [.width, .height]
let content = NSView(frame: NSRect(origin: .zero, size: small))
content.addSubview(web)
/// The marker: above the web view, top-left, its colour changed at every display tick.
final class Marker: NSView {
    var n = 0
    @objc func tick(_ link: CADisplayLink) {
        n += 1
        layer?.backgroundColor = n % 2 == 0 ? NSColor(red: 0, green: 0, blue: 0, alpha: 0.02).cgColor
                                            : NSColor(red: 0, green: 0, blue: 1, alpha: 0.04).cgColor
    }
}
let marker = Marker(frame: NSRect(x: 0, y: small.height - 2, width: 2, height: 2))
marker.wantsLayer = true
marker.autoresizingMask = [.minYMargin]
content.addSubview(marker)
panel.contentView = content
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

let link = marker.displayLink(target: marker, selector: #selector(Marker.tick(_:)))
link.add(to: .main, forMode: .common)

DispatchQueue.main.asyncAfter(deadline: .now() + 0.2) { say("window \(panel.windowNumber)") }
// Wait for run.sh's go, then the paint (or the paint already made).
_ = Timer.scheduledTimer(withTimeInterval: 0.005, repeats: true) { timer in
    guard signalled("go") else { return }
    timer.invalidate()
    go = true
    say("go \(DispatchTime.now().uptimeNanoseconds)")
    if painted.done { say("painted \(painted.at)"); startSteps() }
}
// No go or no first paint in 20 s: quit, and the job says so.
DispatchQueue.main.asyncAfter(deadline: .now() + 20) { if !(go && painted.done) { exit(3) } }

func startSteps() {
  for i in 0..<8 {
    let grow = i % 2 == 0
    DispatchQueue.main.asyncAfter(deadline: .now() + 0.5 * Double(i + 1)) {
        let to = anchored(panel.frame, grow ? large : small)
        let t = DispatchTime.now().uptimeNanoseconds
        // The one step: one setFrame:display:, on the main thread.
        panel.setFrame(to, display: true)
        // When setFrame:display: returned: the main thread (and the marker) was blocked from t.
        let back = DispatchTime.now().uptimeNanoseconds
        say(String(format: "step %llu %@ %.1f %.1f %.1f %.1f", t, grow ? "grow" : "shrink", to.minX, to.minY, to.width, to.height))
        say("stepped \(back)")
    }
  }
  // Stay on screen until the sampler has ended.
  let begun = Date()
  Timer.scheduledTimer(withTimeInterval: 0.05, repeats: true) { _ in
    if signalled("stop") { exit(0) }
    if Date().timeIntervalSince(begun) > 30 { exit(4) }
  }
}
app.run()
