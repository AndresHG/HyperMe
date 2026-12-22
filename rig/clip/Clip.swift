// Spec 1192, slice 0b (b): does the native layer land with the window? A throwaway harness, not
// part of any product. One pill-sized NSPanel holds one WKWebView the size of a stage, pinned by
// R-7's own block: no autoresizing, the web view's origin set explicitly to the stage's AppKit
// origin minus the window's new AppKit origin, then one `setFrame:display:`, then the event that
// draws (here a script call that counts the step and draws one point of the pattern again, so
// every block gives a frame), all inside one CATransaction with actions off.
// Its page paints a known opaque pattern over the whole stage; ScreenCaptureKit captures the
// window (an SCStream on it alone, without its shadow, as scripts/rig-windows.swift's `pixels`
// does on spike/1192-setframe). Each block has two slots: the first frame displayed after the
// block (its display time after the block's end) is the step's, judged by the spec's fixed rule;
// the first frame displayed during the block (after its start, at or before its end) is kept apart
// as evidence only. Both are read against where the pattern must be.
//
//   swiftc -O rig/clip/Clip.swift -o clip && ./clip OUT.tsv
//
// The pattern: each stage point (x, y), from the stage's top-left, is drawn opaque as
//   red = 17 * (x mod 16), green = 17 * (y mod 16), blue = 17 * (4 * (x / 16 mod 4) + (y / 16 mod 4))
// so a point's place is read to the point, modulo 64, from its colour alone, with room for a
// colour drift of 6 of 255. Page and capture are both sRGB. An error of a whole multiple of 64 pt
// cannot be seen; no case moves anything that far without moving the stage with it.
//
// Cases (spec 1192, "Slice 0b", (b)), each four blocks: `centre` (the centre pin, grow and
// shrink), `end` (the end pin, grow and shrink), `clamp` (a centred frame to a clamped one and
// back), `switch` (the sheet at a corner third and a pill, frames not nested), `drag` (the window
// and the web view moved together, position only, every block a real move). With the window and
// the stage moving together the pattern never shifts in the window, so `drag` can catch only an
// unpainted strip, never a misalignment.
//
// OUT gets, tab-separated (rig/clip/verdict.sh reads it):
//   # clip display=WxH scale=S fps=F tick_ms=T stage=WxH clips_to_bounds=0|1 mode=sck
//       (fps as AppKit gives it; tick_ms 0 when that is under 24 or unknown)
//   inner -  W H                  the page's innerWidth and innerHeight before the first case
//   baseline  UNPAINTED UNREADABLE MISALIGNED WORST  the first frame before any block
//   step CASE N BLOCK_MS FRAME_MS SHOWN UNPAINTED UNREADABLE MISALIGNED WORST
//       one a block: when the block ended and the first frame displayed after it (ms since the
//       start, display time), which frame it shows (`new` or `old` by its place on screen, its
//       SCStreamFrameInfo.screenRect, or by size when that is missing and the sizes differ;
//       `unplaced` when it is missing and they do not; `other` for neither), and its points that
//       are transparent (UNPAINTED, alpha under 250), opaque but not the pattern (UNREADABLE), or
//       the pattern more than 1 pt from their place (MISALIGNED), with the worst error in
//       points. FRAME_MS and the rest `-` when no frame came after the block within 1.5 s;
//       SHOWN `unread` and the counts `-` when a frame displayed after the block went by unread
//       (it came while the block's end was not yet known and the during slot was full, or it was
//       blank or had no pixels to read), FRAME_MS then its display time.
//   idle CASE N FRAME_MS
//       an idle frame (the stream's "nothing changed") displayed after the start of a block:
//       evidence only, never a slot's frame.
//   during CASE N FRAME_MS SHOWN UNPAINTED UNREADABLE MISALIGNED WORST
//       the first frame displayed during the block, read the same way, when one was: evidence for
//       the gates only, never judged (rig/clip/verdict.sh reports it)
//   screenrect CASE N X Y W H READING  the step's frame's own screenRect as given, and which
//       reading of it was the window shown (`appkit-pt`, `appkit-px`, `tl-pt`, `tl-px`, or `none`)
//   resize CASE W H               the page's `resize` event, with innerWidth and innerHeight
//   inner CASE W H                the same, read at the end of each case
//   # end                         written last; without it the run is inconclusive
// A capture that cannot start, or sends no baseline frame in 3 s, writes `# refused WHY` and exits 3.
//
// Runs only on a GitHub-hosted macOS runner: the two checks of rig/probe/guard.sh, as the live
// fixture (rig/fixture/Fixture.swift) makes them, before anything else.

import AppKit
import CoreMedia
import QuartzCore
import ScreenCaptureKit
import WebKit

let env = ProcessInfo.processInfo.environment
// Two independent checks (rig/probe/guard.sh): the variables, and the machine. NSUserName reads
// the login user from the system, so exporting variables on a person's Mac does not pass.
guard env["GITHUB_ACTIONS"] == "true", env["RUNNER_ENVIRONMENT"] == "github-hosted",
      NSUserName() == "runner", env["ImageOS"]?.hasPrefix("macos") == true else {
    FileHandle.standardError.write("REFUSED: the clip harness runs only on a GitHub-hosted macOS runner\n".data(using: .utf8)!)
    exit(2)
}
guard CommandLine.arguments.count == 2 else {
    FileHandle.standardError.write("usage: clip OUT.tsv\n".data(using: .utf8)!)
    exit(64)
}

FileManager.default.createFile(atPath: CommandLine.arguments[1], contents: nil)
let out = FileHandle(forWritingAtPath: CommandLine.arguments[1])!
let outLock = NSLock()
func put(_ cells: [String]) {
    outLock.lock()
    defer { outLock.unlock() }
    out.write((cells.joined(separator: "\t") + "\n").data(using: .utf8)!)
}
func refuse(_ why: String) -> Never {
    put(["# refused " + why])
    FileHandle.standardError.write("clip: \(why)\n".data(using: .utf8)!)
    exit(3)
}

let start = DispatchTime.now().uptimeNanoseconds
// To 0.01 ms, so a frame just after its block never prints as the block's own time.
func ms(_ nanos: UInt64) -> String { String(format: "%.2f", Double(Int64(nanos) - Int64(start)) / 1e6) }

/// Runs the main run loop until `done` or `seconds` have passed.
func spin(_ seconds: Double, _ done: () -> Bool = { false }) {
    let deadline = Date(timeIntervalSinceNow: seconds)
    while Date() < deadline, !done() {
        _ = RunLoop.main.run(mode: .default, before: Date(timeIntervalSinceNow: 0.005))
    }
}

let app = NSApplication.shared
app.setActivationPolicy(.accessory)
guard let screen = NSScreen.screens.first else { refuse("no screen") }

// The stage: 900 x 640 pt, at the bottom centre of the usable area; it fits the runner's
// 1024 x 768 display and holds every frame below.
let W = 900.0, H = 640.0
let area = screen.visibleFrame
var stage = CGRect(x: (area.midX - W / 2).rounded(), y: area.minY + 8, width: W, height: H)

/// A view's frame in the stage, top-left points, to the window's AppKit frame.
func appKit(_ f: CGRect, in s: CGRect) -> CGRect {
    CGRect(x: s.minX + f.minX, y: s.maxY - f.maxY, width: f.width, height: f.height)
}
/// The window's top-left in the stage's own top-left points: where the pattern must be.
func offset(_ window: CGRect, in s: CGRect) -> CGPoint {
    CGPoint(x: window.minX - s.minX, y: s.maxY - window.maxY)
}

// Frames in the stage, top-left points, 12 pt from the edges as `geometry` lays them out.
let pillCentre = CGRect(x: (W - 160) / 2, y: H - 52, width: 160, height: 40)
let sheetCentre = CGRect(x: (W - 420) / 2, y: H - 532, width: 420, height: 520)
let pillEnd = CGRect(x: W - 172, y: H - 52, width: 160, height: 40)
let cardEnd = CGRect(x: W - 352, y: H - 212, width: 340, height: 200)
let pillLeft = CGRect(x: 20, y: H - 52, width: 160, height: 40)     // centred on x = 100
let cardClamped = CGRect(x: 12, y: H - 312, width: 420, height: 300) // centred on 100, clamped to 12
let sheetCorner = CGRect(x: 12, y: H - 532, width: 420, height: 520)
let pillRight = CGRect(x: W - 172, y: H - 52, width: 160, height: 40) // outside the sheet

/// A block: the frame the window takes, and how far the stage moves with it (a drag).
struct Block { let frame: CGRect; let move: CGPoint }
func at(_ f: CGRect) -> Block { Block(frame: f, move: .zero) }
let cases: [(String, [Block])] = [
    ("centre", [at(sheetCentre), at(pillCentre), at(sheetCentre), at(pillCentre)]),
    ("end", [at(cardEnd), at(pillEnd), at(cardEnd), at(pillEnd)]),
    ("clamp", [at(cardClamped), at(pillLeft), at(cardClamped), at(pillLeft)]),
    ("switch", [at(sheetCorner), at(pillRight), at(sheetCorner), at(pillRight)]),
    // The drag keeps `switch`'s last frame, pillRight, so only the place changes, and every block
    // moves (a move of nothing would leave no frame to read). Old and new are then the same size:
    // which one a frame shows is told by its place on screen (screenRect), or not at all.
    ("drag", [Block(frame: pillRight, move: CGPoint(x: 40, y: 20)), Block(frame: pillRight, move: CGPoint(x: -40, y: -20)),
              Block(frame: pillRight, move: CGPoint(x: 40, y: 20)), Block(frame: pillRight, move: CGPoint(x: -40, y: -20))]),
]

// The page: the pattern over the whole stage, one canvas pixel a point, scaled without smoothing;
// it reports its size once drawn and every `resize`.
let page = """
<!doctype html><html><head><meta charset="utf-8"><style>
html, body { margin: 0; padding: 0; overflow: hidden; background: transparent; }
canvas { display: block; image-rendering: pixelated; }
</style></head><body><canvas id="c"></canvas><script>
const w = \(Int(W)), h = \(Int(H));
const c = document.getElementById('c');
c.width = w; c.height = h; c.style.width = w + 'px'; c.style.height = h + 'px';
const ctx = c.getContext('2d', { colorSpace: 'srgb' });
const img = ctx.createImageData(w, h);
for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
  const i = (y * w + x) * 4;
  img.data[i] = 17 * (x & 15); img.data[i + 1] = 17 * (y & 15);
  img.data[i + 2] = 17 * ((((x >> 4) & 3) << 2) | ((y >> 4) & 3)); img.data[i + 3] = 255;
}
ctx.putImageData(img, 0, 0);
let steps = 0;
// The event that draws: the point under the window's top-left is drawn again with its own colour,
// so the canvas is dirty and every block gives a new frame, and what is read does not change.
function step(n, x, y) {
  steps = n;
  ctx.putImageData(img, 0, 0, x, y, 1, 1);
}
const post = (m) => window.webkit.messageHandlers.clip.postMessage(m);
addEventListener('resize', () => post('resize ' + innerWidth + ' ' + innerHeight));
requestAnimationFrame(() => requestAnimationFrame(() => post('ready ' + innerWidth + ' ' + innerHeight)));
</script></body></html>
"""

final class Messages: NSObject, WKScriptMessageHandler {
    var ready = false
    var phase = "-"
    func userContentController(_ c: WKUserContentController, didReceive m: WKScriptMessage) {
        guard let body = m.body as? String else { return }
        let words = body.split(separator: " ").map(String.init)
        if words.first == "ready" {
            ready = true
        } else if words.first == "resize", words.count == 3 {
            put(["resize", phase, words[1], words[2]])
        }
    }
}
let messages = Messages()
let config = WKWebViewConfiguration()
config.userContentController.add(messages, name: "clip")

var window = appKit(pillCentre, in: stage)
let panel = NSPanel(contentRect: window, styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: false)
panel.level = .statusBar
panel.isOpaque = false
panel.backgroundColor = .clear
panel.hasShadow = false
panel.hidesOnDeactivate = false
panel.collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .stationary, .ignoresCycle]
let content = panel.contentView!
// R-7: no autoresizing, both ways the spec names.
content.autoresizesSubviews = false
let web = WKWebView(frame: CGRect(x: 0, y: 0, width: W, height: H), configuration: config)
web.autoresizingMask = []
web.setValue(false, forKey: "drawsBackground")
content.addSubview(web)
web.setFrameOrigin(CGPoint(x: stage.minX - window.minX, y: stage.minY - window.minY))
web.loadHTMLString(page, baseURL: nil)
panel.orderFrontRegardless()
spin(10) { messages.ready }
guard messages.ready else { refuse("the page did not draw in 10 s") }

// What a block's frames are read against, set before the block starts; `blockNs`, the block's end,
// is filled in once it is committed. Two slots: `during`, the first frame displayed after
// `startNs` and at or before `blockNs` (or before `blockNs` is known), evidence only; and `got`,
// the first frame displayed after `blockNs`, the step's.
struct Expect {
    let name: String, n: Int, startNs: UInt64
    var blockNs: UInt64?
    let new: CGRect, newOffset: CGPoint, old: CGRect, oldOffset: CGPoint
    /// A frame's display time, its cells after the times, and its screenrect line's last cells.
    typealias Frame = (nanos: UInt64, cells: [String], rect: [String])
    var during: Frame?
    var got: Frame?
    /// Display times of frames not read that may be the step's: passed over while `blockNs` was
    /// unknown, or unreadable (blank, no pixels, no content rect in the buffer) while it was
    /// unknown or after it. One after the block's end and before any frame read for the step
    /// means the first frame after the block was never read.
    var skipped: [UInt64] = []
}

/// The top of the first screen, to flip AppKit's bottom-left frames to top-left ones.
let flip = NSScreen.screens.first?.frame.maxY ?? 0

/// Which reading of `r`, a frame's own screenRect (its coordinates are not documented), is the
/// AppKit window frame `w`, to 1 pt: `appkit-pt`, `appkit-px`, `tl-pt` or `tl-px` (AppKit's or
/// top-left, in points or in pixels); nil for none.
func placed(_ r: CGRect, _ w: CGRect, scale: Double) -> String? {
    let topLeft = CGRect(x: w.minX, y: flip - w.maxY, width: w.width, height: w.height)
    let points = CGRect(x: r.minX / scale, y: r.minY / scale, width: r.width / scale, height: r.height / scale)
    func near(_ a: CGRect, _ b: CGRect) -> Bool {
        abs(a.minX - b.minX) <= 1 && abs(a.minY - b.minY) <= 1 && abs(a.width - b.width) <= 1 && abs(a.height - b.height) <= 1
    }
    let readings: [(String, CGRect, CGRect)] = [("appkit-pt", r, w), ("appkit-px", points, w), ("tl-pt", r, topLeft), ("tl-px", points, topLeft)]
    return readings.first { near($0.1, $0.2) }?.0
}

/// Whether `a` is `b`'s size, to 1 pt.
func sameSize(_ a: CGSize, _ b: CGSize) -> Bool { abs(a.width - b.width) <= 1 && abs(a.height - b.height) <= 1 }

/// One frame's points against the pattern, for a window whose top-left sits at `at` in the stage.
/// BGRA pixels; each point read at its centre pixel.
func readFrame(_ base: UnsafePointer<UInt8>, stride: Int, width: Int, height: Int, scale: Double,
               at: CGPoint) -> (unpainted: Int, unreadable: Int, misaligned: Int, worst: Int) {
    var unpainted = 0, unreadable = 0, misaligned = 0, worst = 0
    func level(_ v: UInt8) -> Int? {
        let n = (Int(v) + 8) / 17
        return abs(Int(v) - 17 * n) <= 6 && n <= 15 ? n : nil
    }
    func wrap(_ d: Int) -> Int { let m = ((d % 64) + 64) % 64; return m >= 32 ? m - 64 : m }
    for py in 0..<Int(Double(height) / scale) {
        for px in 0..<Int(Double(width) / scale) {
            let x = min(width - 1, Int((Double(px) + 0.5) * scale)), y = min(height - 1, Int((Double(py) + 0.5) * scale))
            let p = base + y * stride + x * 4
            if p[3] < 250 { unpainted += 1; continue }
            guard let r = level(p[2]), let g = level(p[1]), let b = level(p[0]) else { unreadable += 1; continue }
            let readX = r + 16 * (b >> 2), readY = g + 16 * (b & 3)
            let err = max(abs(wrap(readX - px - Int(at.x.rounded()))), abs(wrap(readY - py - Int(at.y.rounded()))))
            if err > 1 { misaligned += 1 }
            worst = max(worst, err)
        }
    }
    return (unpainted, unreadable, misaligned, worst)
}

final class Sampler: NSObject, SCStreamOutput, SCStreamDelegate {
    let lock = NSLock()
    var expect: Expect?
    var baseline = true
    /// Where the window and the stage stand for the baseline frame, set under `lock` before it.
    var baseAt = CGPoint.zero
    var timebase = mach_timebase_info_data_t()
    override init() { super.init(); mach_timebase_info(&timebase) }

    /// Set under `lock` before this harness stops the stream itself, so that stop is not written.
    var stopping = false

    func stream(_ stream: SCStream, didStopWithError error: Error) {
        lock.lock()
        let ours = stopping
        lock.unlock()
        if !ours { put(["# stopped \(error.localizedDescription)"]) }
    }

    func stream(_ stream: SCStream, didOutputSampleBuffer sample: CMSampleBuffer, of type: SCStreamOutputType) {
        guard type == .screen,
              let attachments = CMSampleBufferGetSampleAttachmentsArray(sample, createIfNecessary: false) as? [[SCStreamFrameInfo: Any]],
              let info = attachments.first,
              let raw = info[.status] as? Int, let status = SCFrameStatus(rawValue: raw),
              let t = info[.displayTime] as? UInt64 else { return }
        // The frame's display time, mach time, as uptime nanoseconds (the blocks' clock).
        let nanos = t * UInt64(timebase.numer) / UInt64(timebase.denom)
        // An idle frame means nothing changed since the last one: no new image, so never a slot's.
        // Written as evidence when it comes after the start of the current block, then dropped.
        if status == .idle {
            lock.lock()
            let e = expect
            lock.unlock()
            if let e, nanos > e.startNs { put(["idle", e.name, String(e.n), ms(nanos)]) }
            return
        }
        // Any other frame that is not complete (blank and the rest) is a frame shown but unreadable.
        let buffer = status == .complete ? CMSampleBufferGetImageBuffer(sample) : nil
        lock.lock()
        defer { lock.unlock() }
        // Which slot this frame fills, if any: after the block's end, the step's; before it is
        // known or at or before it, `during`; each only once.
        var after = false
        if !baseline {
            guard let e = expect, nanos > e.startNs else { return }
            if let end = e.blockNs, nanos > end {
                guard e.got == nil else { return }
                after = true
            } else {
                guard e.during == nil else {
                    // Its slot is unknown until the block's end is: kept, so the main thread can
                    // tell whether the first frame after the block went by unread.
                    if e.blockNs == nil { expect?.skipped.append(nanos) }
                    return
                }
            }
        }
        // A frame that may be the step's but cannot be read: kept, so the step prints `unread`
        // and a later frame never stands in for it. One that is `during`'s is only not read.
        func lost() {
            if !baseline, after || expect?.blockNs == nil { expect?.skipped.append(nanos) }
        }
        guard let buffer else { lost(); return }
        let scale = (info[.scaleFactor] as? Double) ?? 1
        var rect = CGRect(x: 0, y: 0, width: CVPixelBufferGetWidth(buffer), height: CVPixelBufferGetHeight(buffer))
        if let dict = info[.contentRect] as? NSDictionary, let r = CGRect(dictionaryRepresentation: dict) {
            rect = CGRect(x: r.minX * scale, y: r.minY * scale, width: r.width * scale, height: r.height * scale)
        }
        CVPixelBufferLockBaseAddress(buffer, .readOnly)
        defer { CVPixelBufferUnlockBaseAddress(buffer, .readOnly) }
        guard let base = CVPixelBufferGetBaseAddress(buffer) else { lost(); return }
        let stride = CVPixelBufferGetBytesPerRow(buffer)
        let x0 = max(0, Int(rect.minX.rounded())), y0 = max(0, Int(rect.minY.rounded()))
        let w = min(CVPixelBufferGetWidth(buffer) - x0, Int(rect.width.rounded()))
        let h = min(CVPixelBufferGetHeight(buffer) - y0, Int(rect.height.rounded()))
        // A content rect outside the buffer, or empty: nothing to read in this frame.
        guard w > 0, h > 0 else { lost(); return }
        let first = UnsafePointer(base.assumingMemoryBound(to: UInt8.self) + y0 * stride + x0 * 4)
        let size = CGSize(width: (Double(w) / scale).rounded(), height: (Double(h) / scale).rounded())
        if baseline {
            baseline = false
            let r = readFrame(first, stride: stride, width: w, height: h, scale: scale, at: baseAt)
            put(["baseline", String(r.unpainted), String(r.unreadable), String(r.misaligned), String(r.worst)])
            return
        }
        guard let e = expect else { return }
        // Read against the frame the image shows: the new one, or the old one if the window had
        // not taken its frame yet (a layer that moved before its window is then misaligned).
        // By its place on screen when the frame says it, and only when the image's own size is
        // that window's too (a rect and content that disagree are `other`); by size only when
        // old and new differ in size (`unplaced` when they do not, so a frame of the old window
        // is never read as new).
        let screen = (info[.screenRect] as? NSDictionary).flatMap { CGRect(dictionaryRepresentation: $0) }
        let shown: String, at: CGPoint
        var reading = "none"
        if let screen, sameSize(size, e.new.size), let how = placed(screen, e.new, scale: scale) {
            shown = "new"; at = e.newOffset; reading = how
        } else if let screen, sameSize(size, e.old.size), let how = placed(screen, e.old, scale: scale) {
            shown = "old"; at = e.oldOffset; reading = how
        } else if screen != nil { shown = "other"; at = e.newOffset }
        else if e.new.size == e.old.size { shown = "unplaced"; at = e.newOffset }
        else if size == e.new.size { shown = "new"; at = e.newOffset }
        else if size == e.old.size { shown = "old"; at = e.oldOffset }
        else { shown = "other"; at = e.newOffset }
        let r = readFrame(first, stride: stride, width: w, height: h, scale: scale, at: at)
        let cells = screen.map { [$0.minX, $0.minY, $0.width, $0.height].map { String(format: "%.1f", $0) } } ?? ["-", "-", "-", "-"]
        let frame: Expect.Frame = (nanos, [shown, String(r.unpainted), String(r.unreadable), String(r.misaligned), String(r.worst)],
                                   cells + [reading])
        if after { expect?.got = frame } else { expect?.during = frame }
    }
}

// The capture: an SCStream on the panel alone, its buffer the screen's size so the window is never
// scaled to fit, sRGB, every frame the display composes.
var shareable: SCShareableContent?, failure: String?
SCShareableContent.getExcludingDesktopWindows(false, onScreenWindowsOnly: true) { c, e in
    shareable = c
    failure = e.map { "shareable content refused: \($0.localizedDescription)" } ?? (c == nil ? "no shareable content" : nil)
}
spin(5) { shareable != nil || failure != nil }
guard let shareable else { refuse(failure ?? "no shareable content in 5 s") }
guard let target = shareable.windows.first(where: { $0.windowID == CGWindowID(panel.windowNumber) }) else {
    refuse("the panel is not among the shareable windows")
}
let stream = SCStreamConfiguration()
stream.width = Int(screen.frame.width * screen.backingScaleFactor)
stream.height = Int(screen.frame.height * screen.backingScaleFactor)
stream.scalesToFit = false
stream.pixelFormat = kCVPixelFormatType_32BGRA
stream.colorSpaceName = CGColorSpace.sRGB
stream.backgroundColor = CGColor.clear
stream.showsCursor = false
stream.queueDepth = 8
stream.minimumFrameInterval = CMTime(value: 1, timescale: 240)
stream.ignoreShadowsSingleWindow = true
stream.captureResolution = .best
let sampler = Sampler()
/// Marks the stop that follows as this harness's own, so its callback writes no `# stopped`.
func stopOurs() { sampler.lock.lock(); sampler.stopping = true; sampler.lock.unlock() }
sampler.lock.lock()
sampler.baseAt = offset(window, in: stage)
sampler.lock.unlock()
let capture = SCStream(filter: SCContentFilter(desktopIndependentWindow: target), configuration: stream, delegate: sampler)
do {
    try capture.addStreamOutput(sampler, type: .screen, sampleHandlerQueue: DispatchQueue(label: "clip"))
} catch {
    refuse("the stream took no output: \(error.localizedDescription)")
}
var started = false
failure = nil
capture.startCapture { e in
    if let e { failure = "the stream did not start: \(e.localizedDescription)" } else { started = true }
}
spin(5) { started || failure != nil }
guard started else { refuse(failure ?? "the stream did not start in 5 s") }

// The display's own rate as AppKit gives it. Under 24 a second (0 when it does not say) there is no
// tick to judge by: tick_ms=0, and rig/clip/verdict.sh judges no step.
let fps = screen.maximumFramesPerSecond
let tick = fps >= 24 ? 1000.0 / Double(fps) : 0
// clipsToBounds defaults to false since macOS 14: it is the window that clips (spec 1192, (b)).
put([String(format: "# clip display=%dx%d scale=%.2f fps=%d tick_ms=%.2f stage=%dx%d clips_to_bounds=%d mode=sck",
            Int(screen.frame.width), Int(screen.frame.height), screen.backingScaleFactor, fps, tick,
            Int(W), Int(H), content.clipsToBounds ? 1 : 0)])

/// Reads the page's innerWidth and innerHeight, and writes them under `phase`.
/// Whether it was read within the wait.
@discardableResult
func inner(_ phase: String) -> Bool {
    var done = false, read = false
    web.evaluateJavaScript("innerWidth + ' ' + innerHeight") { value, _ in
        let words = (value as? String ?? "- -").split(separator: " ").map(String.init)
        read = words.count == 2 && words.allSatisfy { Int($0) != nil }
        put(["inner", phase] + (words.count == 2 ? words : ["-", "-"]))
        done = true
    }
    spin(2) { done }
    return done && read
}

// The page size every case is held to: read before any block, or the run stops (a late answer
// would land among the cases' lines).
guard inner("-") else {
    stopOurs()
    capture.stopCapture { _ in }
    refuse("the page size before the first case was not read in 2 s")
}
// The baseline: the first frame of the window as it stands, before any block. Until it comes the
// sampler takes no step's frame; without one the capture is not known to read the pattern.
spin(3) { sampler.lock.lock(); defer { sampler.lock.unlock() }; return !sampler.baseline }
sampler.lock.lock()
let noBaseline = sampler.baseline
sampler.lock.unlock()
if noBaseline {
    stopOurs()
    capture.stopCapture { _ in }
    refuse("no baseline frame")
}

for (name, blocks) in cases {
    messages.phase = name
    for (i, block) in blocks.enumerated() {
        let old = window
        let oldOffset = offset(old, in: stage)
        stage = stage.offsetBy(dx: block.move.x, dy: block.move.y)
        window = appKit(block.frame, in: stage)
        // What its first frame is read against, set before the block, so a frame shown during the
        // block is caught; the block's end is filled in after the commit.
        sampler.lock.lock()
        sampler.expect = Expect(name: name, n: i + 1, startNs: DispatchTime.now().uptimeNanoseconds, blockNs: nil,
                                new: window, newOffset: offset(window, in: stage), old: old, oldOffset: oldOffset, got: nil)
        sampler.lock.unlock()
        // R-7's block: the web view's origin, one setFrame:display:, then the event that draws.
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        web.setFrameOrigin(CGPoint(x: stage.minX - window.minX, y: stage.minY - window.minY))
        panel.setFrame(window, display: true)
        let at = offset(window, in: stage)
        web.evaluateJavaScript("step(\(i + 1), \(Int(at.x)), \(Int(at.y)))", completionHandler: nil)
        CATransaction.commit()
        let blockNs = DispatchTime.now().uptimeNanoseconds
        sampler.lock.lock()
        sampler.expect?.blockNs = blockNs
        // A frame taken before the end was known but displayed after it is the step's, not `during`.
        if let early = sampler.expect?.during, early.nanos > blockNs {
            sampler.expect?.got = early
            sampler.expect?.during = nil
        }
        sampler.lock.unlock()
        // Wait for the step's frame, read or not.
        spin(1.5) {
            sampler.lock.lock(); defer { sampler.lock.unlock() }
            return sampler.expect?.got != nil || sampler.expect?.skipped.contains { $0 > blockNs } == true
        }
        sampler.lock.lock()
        // A frame not read, displayed after the end and before any frame read for the step: the
        // first frame after the block was not read.
        var unread = sampler.expect?.skipped.filter { $0 > blockNs }.min()
        if let u = unread, let read = sampler.expect?.got, read.nanos < u { unread = nil }
        let got = sampler.expect?.got, during = sampler.expect?.during
        sampler.expect = nil
        sampler.lock.unlock()
        if let during {
            put(["during", name, String(i + 1), ms(during.nanos)] + during.cells)
        }
        if let unread {
            put(["step", name, String(i + 1), ms(blockNs), ms(unread), "unread", "-", "-", "-", "-"])
        } else if let got {
            put(["step", name, String(i + 1), ms(blockNs), ms(got.nanos)] + got.cells)
            put(["screenrect", name, String(i + 1)] + got.rect)
        } else {
            put(["step", name, String(i + 1), ms(blockNs), "-", "-", "-", "-", "-", "-"])
        }
        spin(0.3)
    }
    inner(name)
}

var stopped = false
stopOurs()
capture.stopCapture { _ in stopped = true }
spin(2) { stopped }
put(["# end"])
out.closeFile()
