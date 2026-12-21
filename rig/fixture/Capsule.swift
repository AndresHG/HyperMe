// Spec 1192, slice 0 (issue 1200): the pixel sampler's own fixture. One transparent, borderless,
// non-activating panel named "Rig capsule fixture" with an opaque capsule drawn in it, so
// `rig-windows pixels` (scripts/rig-windows.swift) can be checked against pixels whose place is
// known (scripts/rig-pixels.sh):
//
//   capsule WIDTH HEIGHT INSET SECONDS [SLIDE]
//
// The window is WIDTH x HEIGHT points, in the middle of the main screen. With no SLIDE the capsule
// fills it but INSET points on every side; a negative INSET draws it past every edge, so the
// window cuts it. With SLIDE (points a second) the capsule is half the window wide, starts INSET
// from the left and moves right by SLIDE a second from its first draw, redrawn at every display frame, until the
// window's right edge cuts it. It prints `window <number>` once it is on screen, and quits after
// SECONDS.
//
//   swiftc -O rig/fixture/Capsule.swift -o capsule
//
// It is not part of any product. Runs only on a GitHub-hosted macOS runner (the checks of
// rig/probe/guard.sh), as the live job's fixture does.

import AppKit

let env = ProcessInfo.processInfo.environment
// Two independent checks (rig/probe/guard.sh): the variables, and the machine. NSUserName reads
// the login user from the system, so exporting variables on a person's Mac does not pass.
guard env["GITHUB_ACTIONS"] == "true", env["RUNNER_ENVIRONMENT"] == "github-hosted",
      NSUserName() == "runner", env["ImageOS"]?.hasPrefix("macos") == true else {
    FileHandle.standardError.write("REFUSED: the capsule fixture runs only on a GitHub-hosted macOS runner\n".data(using: .utf8)!)
    exit(2)
}
let args = CommandLine.arguments
guard args.count == 5 || args.count == 6,
      let width = Double(args[1]), let height = Double(args[2]), let inset = Double(args[3]),
      let seconds = Double(args[4]), width > 0, height > 0, seconds > 0 else {
    FileHandle.standardError.write("usage: capsule WIDTH HEIGHT INSET SECONDS [SLIDE]\n".data(using: .utf8)!)
    exit(64)
}
let slide = args.count == 6 ? Double(args[5]) ?? 0 : 0

final class CapsuleView: NSView {
    let inset: Double, slide: Double
    // The slide is timed from the first draw, not the process's start, so a slow launch does not
    // eat the time the sampler has before the capsule leaves the window.
    var start: Date?
    init(frame: NSRect, inset: Double, slide: Double) {
        self.inset = inset
        self.slide = slide
        super.init(frame: frame)
    }
    required init?(coder: NSCoder) { nil }
    override var isOpaque: Bool { false }
    override func draw(_ dirtyRect: NSRect) {
        NSColor.clear.set()
        bounds.fill()
        var rect = bounds.insetBy(dx: inset, dy: inset)
        if slide > 0 {
            rect.size.width = bounds.width / 2
            let begun = start ?? Date()
            start = begun
            rect.origin.x = inset + slide * Date().timeIntervalSince(begun)
        }
        NSColor.systemBlue.setFill()
        NSBezierPath(roundedRect: rect, xRadius: rect.height / 2, yRadius: rect.height / 2).fill()
    }
}

let app = NSApplication.shared
app.setActivationPolicy(.accessory)
let screen = NSScreen.screens.first?.frame ?? NSRect(x: 0, y: 0, width: 1280, height: 800)
let panel = NSPanel(contentRect: NSRect(x: screen.midX - width / 2, y: screen.midY - height / 2, width: width, height: height),
                    styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: false)
panel.title = "Rig capsule fixture"
panel.isOpaque = false
panel.backgroundColor = .clear
panel.hasShadow = false
panel.level = .floating
let view = CapsuleView(frame: NSRect(x: 0, y: 0, width: width, height: height), inset: inset, slide: slide)
panel.contentView = view
panel.orderFrontRegardless()

if slide > 0 {
    Timer.scheduledTimer(withTimeInterval: 1.0 / 120, repeats: true) { _ in view.needsDisplay = true }
}
DispatchQueue.main.asyncAfter(deadline: .now() + 0.2) {
    print("window \(panel.windowNumber)")
    fflush(stdout)
}
DispatchQueue.main.asyncAfter(deadline: .now() + seconds) { exit(0) }
app.run()
