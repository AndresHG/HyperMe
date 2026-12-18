// Spec 1049, slice 0 (section 7.4, risks 1 and 2): the child-window spike. No product code.
//
// A 96 pt borderless panel stands in for Hyper, at the level just below the Dock's, bottom right
// of the main screen; a 420 x 520 non-activating panel is its child window, 8 pt to its left,
// bottoms level (spec 391 R-10). A press on the stand-in calls `performDrag(with:)`, the window
// server's drag that Hyper uses (`HyperMeBubble`). A thread of this program posts the press, a
// drag across the screen paced for 120 events a second (the summary gives the rate reached: a
// virtual runner's sleeps stretch), and the release, at the HID level, as a hand would; so it refuses to run anywhere but a GitHub-hosted macOS runner, with the checks of
// rig/probe/guard.sh, before it opens anything.
//
// It records, and writes to <out>/samples.tsv and <out>/summary.txt:
//   - every display frame (CVDisplayLink): both windows' frames as the window server has them
//     (CGWindowListCreateDescriptionFromArray) and the pointer (NSEvent.mouseLocation);
//   - on the main thread, a timer in the common modes: whether the main thread runs during the
//     window server's drag, and the drag events this program receives (a local monitor);
//   - in the middle of the drag, from the main thread, a hop (the child moves to Hyper's other
//     side once it would leave the screen) and later a shrink (520 to 400 pt high), both placed
//     from Hyper's frame as AppKit holds it (`hyper.frame`); each logs every source of Hyper's
//     frame (that one, the press frame plus the pointer's move of 5.2, the window server's), and
//     the offset the child holds afterwards must be within 1 pt of the one asked for.
// It answers 7.4 risk 1's three questions: does the child follow in the same frame; does this
// program get pointer samples while the window server drags; can the child be re-framed while its
// parent is being moved. Then risk 2's text field: the child, hidden and shown three times, takes
// the keyboard each time and a posted key lands in its field.
//
//   swiftc -O spikes/quickpanel-child/Spike.swift -o spike && ./spike <out folder>
//
// `--by-hand` is for the owner's Mac, in a slot the coordinator sets with him: it posts nothing and
// waits for a person to drag the purple circle to the screen's left edge and back to the middle,
// then reports risk 1 alone (no text field rounds, which need posted keys). It opens two windows
// for at most two minutes and runs anywhere, since a person's own hand is the input.
//
//   ./spike <out folder> --by-hand

import AppKit
import CoreVideo

let env = ProcessInfo.processInfo.environment
let byHand = CommandLine.arguments.count == 3 && CommandLine.arguments[2] == "--by-hand"
// Off a runner, only the by-hand mode, which posts nothing, may start.
guard byHand || (env["GITHUB_ACTIONS"] == "true" && env["RUNNER_ENVIRONMENT"] == "github-hosted" &&
      NSUserName() == "runner" && env["ImageOS"]?.hasPrefix("macos") == true) else {
    FileHandle.standardError.write("REFUSED: the quick panel spike posts input only on a GitHub-hosted macOS runner; on a Mac, use --by-hand\n".data(using: .utf8)!)
    exit(2)
}
guard CommandLine.arguments.count == 2 || byHand else {
    FileHandle.standardError.write("usage: spike <out folder> [--by-hand]\n".data(using: .utf8)!)
    exit(64)
}
let outDir = URL(fileURLWithPath: CommandLine.arguments[1], isDirectory: true)
try? FileManager.default.createDirectory(at: outDir, withIntermediateDirectories: true)

func now() -> Double { Double(DispatchTime.now().uptimeNanoseconds) / 1e6 }

final class Log: @unchecked Sendable {
    private let lock = NSLock()
    private var lines: [String] = []
    func add(_ line: String) { lock.lock(); lines.append(line); lock.unlock() }
    func all() -> [String] { lock.lock(); defer { lock.unlock() }; return lines }
}
let samples = Log()   // display-frame samples
let notes = Log()     // events, in order

// MARK: - Windows

final class HyperView: NSView {
    var pressedAt: Double = 0
    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }
    override func draw(_ dirtyRect: NSRect) {
        NSColor.systemPurple.setFill()
        NSBezierPath(ovalIn: bounds.insetBy(dx: 18, dy: 18)).fill()
    }
    override func mouseDown(with event: NSEvent) {
        pressedAt = now()
        State.shared.dragStart(window: window!.frame, pointer: NSEvent.mouseLocation)
        notes.add("\(now())\tperformDrag begins")
        window?.performDrag(with: event)
        // The window server's drag may go on after this returns; the drag ends at the button's
        // release, which the main-thread timer watches (State.tick).
        notes.add("\(now())\tperformDrag returned")
    }
}

final class ChildPanel: NSPanel {
    var allowKey = false
    override var canBecomeKey: Bool { allowKey }
}

let gap: CGFloat = 8
let childSize = NSSize(width: 420, height: 520)
let screen = NSScreen.main!
let usable = screen.visibleFrame

let app = NSApplication.shared
app.setActivationPolicy(.accessory)

let hyper = NSPanel(contentRect: NSRect(x: usable.maxX - 96 - 24, y: usable.minY + 24, width: 96, height: 96),
                    styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: false)
hyper.level = NSWindow.Level(rawValue: Int(CGWindowLevelForKey(.dockWindow)) - 1)
hyper.isOpaque = false
hyper.backgroundColor = .clear
hyper.hasShadow = false
hyper.collectionBehavior = [.canJoinAllSpaces, .stationary, .ignoresCycle]
let hyperView = HyperView(frame: NSRect(x: 0, y: 0, width: 96, height: 96))
hyper.contentView = hyperView

let child = ChildPanel(contentRect: NSRect(origin: .zero, size: childSize),
                       styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: false)
child.isOpaque = false
child.backgroundColor = NSColor(calibratedWhite: 0.12, alpha: 0.96)
child.hasShadow = true
let field = NSTextField(frame: NSRect(x: 16, y: 16, width: 388, height: 24))
field.placeholderString = "Ask"
child.contentView?.addSubview(field)

/// The child's frame for Hyper at `h`: on `side` (-1 left, +1 right), bottoms level, `height` high.
func childFrame(for h: NSRect, side: CGFloat, height: CGFloat) -> NSRect {
    let x = side < 0 ? h.minX - gap - childSize.width : h.maxX + gap
    return NSRect(x: x, y: h.minY, width: childSize.width, height: height)
}

// MARK: - The drag's state, on the main thread

final class State: @unchecked Sendable {
    static let shared = State()
    var dragging = false
    var pressFrame = NSRect.zero
    var pressPointer = NSPoint.zero
    var side: CGFloat = -1
    var height: CGFloat = 520
    var hopped = false
    var shrunk = false
    var mainTicksInDrag = 0
    var dragEventsSeen = 0
    var reframes: [(at: Double, name: String, side: CGFloat, height: CGFloat)] = []

    func dragStart(window: NSRect, pointer: NSPoint) {
        pressFrame = window; pressPointer = pointer; dragging = true
    }
    var drops = 0
    func dragEnd() {
        dragging = false
        drops += 1
        // By hand, one drag that reached the left edge (the hop) is the whole run.
        if byHand && hopped { DispatchQueue.main.async { finish() } }
    }

    /// Sets the child's frame for Hyper at `h`, logging every source of Hyper's frame.
    func reframe(_ name: String, from h: NSRect) {
        let asked = childFrame(for: h, side: side, height: height)
        let est = hyperNow(), app = hyper.frame, ws = serverHyper() ?? .zero
        child.setFrame(asked, display: true)
        reframes.append((now(), name, side, height))
        notes.add(String(format: "%.3f\t%@: used x %.1f y %.1f; press+pointer x %.1f y %.1f; AppKit x %.1f y %.1f; window server x %.1f y %.1f; child asked x %.1f, child.frame after x %.1f",
                         now(), name, h.minX, h.minY, est.minX, est.minY, app.minX, app.minY, ws.minX, ws.minY, asked.minX, child.frame.minX))
    }

    /// Hyper's frame from the press frame plus the pointer's move (5.2).
    func hyperNow() -> NSRect {
        let p = NSEvent.mouseLocation
        return pressFrame.offsetBy(dx: p.x - pressPointer.x, dy: p.y - pressPointer.y)
    }

    func tick() {
        guard dragging else { return }
        if NSEvent.pressedMouseButtons & 1 == 0 {
            notes.add("\(now())\tbutton released; Hyper at x \(Int(hyper.frame.minX)), y \(Int(hyper.frame.minY))")
            dragEnd()
            return
        }
        mainTicksInDrag += 1
        let h = hyperNow()
        if !hopped, h.minX - gap - childSize.width < usable.minX {
            side = 1; hopped = true
            reframe("hop (AppKit frame)", from: hyper.frame)
        } else if hopped, !shrunk, h.minX > usable.minX + 600 {
            height = 400; shrunk = true
            reframe("shrink (AppKit frame)", from: hyper.frame)
        }
    }
}

let timer = Timer(timeInterval: 1.0 / 240, repeats: true) { _ in State.shared.tick() }
RunLoop.main.add(timer, forMode: .common)
NSEvent.addLocalMonitorForEvents(matching: [.leftMouseDragged]) { e in
    if State.shared.dragging { State.shared.dragEventsSeen += 1 }
    return e
}

// MARK: - Display-frame samples

func cgBounds(_ ids: [CGWindowID]) -> [CGWindowID: CGRect] {
    // The array holds the window ids themselves as its values, not CFNumbers.
    var raw = ids.map { UnsafeRawPointer(bitPattern: UInt($0)) }
    guard let arr = CFArrayCreate(nil, &raw, raw.count, nil),
          let info = CGWindowListCreateDescriptionFromArray(arr) as? [[String: Any]] else { return [:] }
    var out: [CGWindowID: CGRect] = [:]
    for w in info {
        guard let n = w[kCGWindowNumber as String] as? Int,
              let b = w[kCGWindowBounds as String] as? NSDictionary,
              let r = CGRect(dictionaryRepresentation: b) else { continue }
        out[CGWindowID(n)] = r
    }
    return out
}

/// Hyper's frame as the window server has it, in AppKit's bottom-left coordinates.
func serverHyper() -> NSRect? {
    guard let b = cgBounds([CGWindowID(hyper.windowNumber)])[CGWindowID(hyper.windowNumber)] else { return nil }
    return NSRect(x: b.minX, y: screen.frame.maxY - b.maxY, width: b.width, height: b.height)
}

// CVDisplayLink, deprecated since macOS 15 but working, because it calls back on its own thread:
// its replacement (NSScreen.displayLink) calls back on the main thread, which the window server's
// drag may hold, and whether it does is one of the questions.
nonisolated(unsafe) var ids: [CGWindowID] = []
var link: CVDisplayLink?
CVDisplayLinkCreateWithActiveCGDisplays(&link)
CVDisplayLinkSetOutputHandler(link!) { _, _, _, _, _ in
    guard ids.count == 2 else { return kCVReturnSuccess }
    let b = cgBounds(ids)
    let p = NSEvent.mouseLocation
    if let h = b[ids[0]], let c = b[ids[1]] {
        // Window-server bounds have a top-left origin; only differences are used.
        samples.add(String(format: "%.3f\t%.1f\t%.1f\t%.1f\t%.1f\t%.1f\t%.1f\t%.1f\t%.1f",
                           now(), h.minX, h.minY, c.minX, c.minY, c.width, c.height, p.x, p.y))
    }
    return kCVReturnSuccess
}

// MARK: - Posted input, off the main thread

let source = CGEventSource(stateID: .hidSystemState)
func post(_ type: CGEventType, _ at: CGPoint) {
    let e = CGEvent(mouseEventSource: source, mouseType: type, mouseCursorPosition: at, mouseButton: .left)
    e?.flags = []
    e?.post(tap: .cghidEventTap)
}
func key(_ code: CGKeyCode) {
    for down in [true, false] {
        let e = CGEvent(keyboardEventSource: source, virtualKey: code, keyDown: down)
        e?.flags = []
        e?.post(tap: .cghidEventTap)
        usleep(40_000)
    }
}
/// Global top-left coordinates of a point in AppKit's bottom-left space on the main screen.
let screenTop = screen.frame.maxY
@Sendable func global(_ p: NSPoint) -> CGPoint { CGPoint(x: p.x, y: screenTop - p.y) }

var fieldResults: [String] = []

func script() {
    usleep(1_500_000)
    let start = DispatchQueue.main.sync { hyper.frame }
    let from = global(NSPoint(x: start.midX, y: start.midY))
    // Leftwards across nearly the whole screen (forcing the hop), then back right (the shrink).
    let leftmost = CGPoint(x: usable.minX + 60, y: from.y - 120)
    post(.mouseMoved, from); usleep(300_000)
    post(.leftMouseDown, from); usleep(100_000)
    func glide(_ a: CGPoint, _ b: CGPoint, seconds: Double) {
        let n = Int(seconds * 120)
        for i in 1...n {
            let t = Double(i) / Double(n)
            post(.leftMouseDragged, CGPoint(x: a.x + (b.x - a.x) * t, y: a.y + (b.y - a.y) * t))
            usleep(8_333)
        }
    }
    let glideStart = now()
    glide(from, leftmost, seconds: 4)
    let back = CGPoint(x: usable.minX + 900, y: leftmost.y)
    glide(leftmost, back, seconds: 3)
    let glideSeconds = (now() - glideStart) / 1000
    notes.add(String(format: "%.3f\tposted %d drag events over %.1f s (%.0f a second; paced for 120)",
                     now(), 7 * 120, glideSeconds, Double(7 * 120) / glideSeconds))
    usleep(200_000)
    post(.leftMouseUp, back)
    usleep(1_000_000)

    // Risk 2: hidden and shown three times; each time the child takes the keyboard and a key lands.
    for round in 1...3 {
        DispatchQueue.main.sync {
            hyper.removeChildWindow(child)
            child.orderOut(nil)
            child.allowKey = false
        }
        usleep(500_000)
        DispatchQueue.main.sync {
            hyper.addChildWindow(child, ordered: .above)
            child.orderFront(nil)
            child.allowKey = true
            child.makeKey()
            child.makeFirstResponder(field)
            field.stringValue = ""
        }
        usleep(300_000)
        key(7) // x
        usleep(400_000)
        let r = DispatchQueue.main.sync { () -> String in
            let editor = child.firstResponder as? NSTextView
            return "round \(round)\tkey=\(child.isKeyWindow)\tfieldEditor=\(editor != nil && editor === field.currentEditor())\ttext=\(field.stringValue)"
        }
        fieldResults.append(r)
    }
    DispatchQueue.main.async { finish() }
}

// MARK: - Report

func finish() {
    CVDisplayLinkStop(link!)
    let header = "ms\thyper_x\thyper_y\tchild_x\tchild_y\tchild_w\tchild_h\tpointer_x\tpointer_y"
    let rows = samples.all()
    try? ([header] + rows).joined(separator: "\n").write(to: outDir.appendingPathComponent("samples.tsv"), atomically: true, encoding: .utf8)

    // Risk 1, question 1: the child's offset from Hyper, frame by frame. Between re-frames the
    // offset must not change while Hyper moves; a frame where it does (by over 1 pt) is a lag.
    // Rows before both windows show (zero bounds) are left out, and so is each pair of frames
    // within 150 ms after a re-frame, which the re-frame itself moves.
    let s = State.shared
    let settling = { (t: Double) in s.reframes.contains { t >= $0.at && t <= $0.at + 150 } }
    var moved = 0, lagged = 0, maxLag: Double = 0
    var prev: [Double]? = nil
    var good: [[Double]] = []
    for line in rows {
        let v = line.split(separator: "\t").compactMap { Double($0) }
        guard v.count == 9, v[5] > 0, v[1] != 0 || v[2] != 0 else { continue }
        good.append(v)
        if let p = prev {
            let hyperMoved = abs(v[1] - p[1]) > 0.5 || abs(v[2] - p[2]) > 0.5
            if hyperMoved && !settling(v[0]) && !settling(p[0]) {
                moved += 1
                let dx = (v[3] - v[1]) - (p[3] - p[1])
                let dy = (v[4] - v[2]) - (p[4] - p[2])
                let lag = max(abs(dx), abs(dy))
                if lag > 1 { lagged += 1 }
                maxLag = max(maxLag, lag)
            }
        }
        prev = v
    }
    // The offset the child holds after each re-frame, against the one asked for (window-server
    // coordinates: top-left origin, so y is Hyper's 96 pt less the child's height).
    // The child keeps its offset from the parent's frame as AppKit holds it (run 50190435494: the
    // offset was off by exactly AppKit's frame less the frame used), so the re-frames use
    // `hyper.frame` and each must land within 1 pt of the asked offset.
    var reframeLines: [String] = []
    var offsetsOK = s.reframes.count == 2
    for r in s.reframes {
        guard let v = good.first(where: { $0[0] > r.at + 150 }) else { continue }
        let wantX = r.side > 0 ? 96 + gap : -(gap + childSize.width)
        let wantY = 96 - r.height
        reframeLines.append(String(format: "after %@, child offset from Hyper\t%.1f, %.1f (asked %.0f, %.0f)",
                                   r.name, v[3] - v[1], v[4] - v[2], wantX, wantY))
        if abs(v[3] - v[1] - wantX) > 1 || abs(v[4] - v[2] - wantY) > 1 { offsetsOK = false }
    }
    let roundsOK = fieldResults.count == 3 && fieldResults.allSatisfy { $0.hasSuffix("key=true\tfieldEditor=true\ttext=x") }
    let final = cgBounds([CGWindowID(hyper.windowNumber), CGWindowID(child.windowNumber)])
    var summary = [
        "display frames sampled\t\(rows.count)",
        "frames where Hyper moved\t\(moved)",
        "of those, the child's offset changed by over 1 pt\t\(lagged)",
        String(format: "largest change of the offset in one frame (pt)\t%.1f", maxLag),
        "main-thread timer ticks during the drag\t\(s.mainTicksInDrag)",
        "drag events this program received during the drag\t\(s.dragEventsSeen)",
        "hopped mid-drag\t\(s.hopped)",
        "shrunk mid-drag\t\(s.shrunk)",
    ] + reframeLines
    if let h = final[CGWindowID(hyper.windowNumber)], let c = final[CGWindowID(child.windowNumber)] {
        summary.append(String(format: "after the drop, child offset from Hyper\t%.1f, %.1f; size %.0f x %.0f",
                              c.minX - h.minX, c.minY - h.minY, c.width, c.height))
    }
    summary += fieldResults
    summary.append("--- notes")
    summary += notes.all()
    let text = summary.joined(separator: "\n") + "\n"
    try? text.write(to: outDir.appendingPathComponent("summary.txt"), atomically: true, encoding: .utf8)
    print(text, terminator: "")
    // A run that saw no frames, or never saw Hyper move, measured nothing: it fails.
    // Scripted, it also fails without the hop, the shrink, both offsets within 1 pt and three good
    // text-field rounds.
    let measured = !good.isEmpty && moved > 0
    exit(measured && (byHand || (s.hopped && s.shrunk && roundsOK && offsetsOK)) ? 0 : 1)
}

// MARK: - Start

hyper.orderFrontRegardless()
notes.add("\(now())\tstart; Hyper at x \(Int(hyper.frame.minX)), y \(Int(hyper.frame.minY))")
child.setFrame(childFrame(for: hyper.frame, side: -1, height: 520), display: true)
hyper.addChildWindow(child, ordered: .above)
child.orderFront(nil)
ids = [CGWindowID(hyper.windowNumber), CGWindowID(child.windowNumber)]
CVDisplayLinkStart(link!)
if byHand {
    print("Drag the purple circle (bottom right) to the screen's left edge and back to the middle, in one drag, then let go.")
} else {
    Thread.detachNewThread { script() }
}
DispatchQueue.main.asyncAfter(deadline: .now() + (byHand ? 120 : 60)) {
    notes.add("\(now())\ttimed out")
    finish()
}
app.run()
