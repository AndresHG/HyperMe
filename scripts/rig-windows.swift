// Issue 848 (spec 671, layer 2): what scripts/rig-app-start.sh reads from the window server.
// Reads only; posts nothing.
//
//   swift scripts/rig-windows.swift list
//       One line per window, tab-separated: number, owner pid, owner name, layer, on screen (1 or
//       0), x, y, width, height (points), name. A window's name is visible only to a process
//       allowed to record the screen: on a hosted runner the job's shell is (the image grants
//       bash), so the names of the app's windows are read.
//   swift scripts/rig-windows.swift colours FILE.png [SKIP_TOP]
//       The number of distinct colours in the image, below its top SKIP_TOP points (a window's
//       title bar; the image's own scale is read from its width against the window's, so give
//       points): a window whose page never drew is one or two flat colours there.
//   swift scripts/rig-windows.swift compare CAPTURE.png APPROVED.png
//       One line for scripts/rig-live-lib.sh's look_verdict (spec 671 AC-31): `diff N TOTAL`, the
//       pixels whose red, green, blue or alpha differ by more than 24 of 255, of all; `size WxH
//       WxH` when the two differ in size; `no-capture` or `no-approved` when one cannot be read.
//   rig-windows frames PID SECONDS OUT.tsv
//       Spec 1049, slice 1: the frame sampler of live::panel_follows_drag (AC-6). For SECONDS, at
//       60 a second (the runner display's rate), Hyper's window (the app's square window of 64 to
//       128 points above normal ones, the rule of scripts/rig-live-lib.sh's bubble_centre) and the
//       quick panel's (the app's window named "Quick panel") as the window server has them.
//       Both come from one call each time, never one from AppKit and one from the window server:
//       slice 0 found AppKit's frame of Hyper up to 12 pt behind the window server's during a
//       drag (docs/results/2026-12-18-quick-panel-slice-0.md), so only like with like compares.
//       OUT gets `# usable X Y W H` (the main screen's usable area, top-left points), then one
//       line a sample, tab-separated: milliseconds since the start, Hyper's x y w h, the panel's
//       x y w h, `-` for a window not on screen. Last, its own cost, which the record states:
//       `# cost samples=N seconds=S cpu_ms=C per_second_ms=P` (processor time of this process
//       per second sampled), also printed. scripts/rig-live-lib.sh's drag_verdict reads OUT.
//       Compile it (`swiftc -O`) for this: run as a script, its first samples wait on the compiler.
//   rig-windows pixels TARGET SECONDS OUT.tsv [--alpha N] [--sides lrtb] [--fallback]
//       Spec 1192, slice 0 (issue 1200): the per-frame pixel sampler of live::pill_never_cut
//       (AC-3) and live::pill_frame_in_one_step (AC-5). TARGET is a window number, or PID/TITLE
//       (the on-screen window of that owner with that name). For SECONDS it captures that window
//       alone with ScreenCaptureKit (an SCStream filtered to it, without its shadow) at every
//       display frame, and writes one line a frame the stream delivers, tab-separated:
//         ms status x y w h content_w content_h scale bbox_x bbox_y bbox_w bbox_h l r t b cut
//           screen_x screen_y screen_w screen_h
//       ms since the start (the frame's display time), `complete` or `idle` (no new pixels: the
//       rest of the line is `-` but the window's frame and screen rect), the window's frame as the
//       window server has it when the frame reaches the sampler (top-left points; it can be
//       later than the image), the frame's own size in points (what the image
//       shows, which may lag the window server's), pixels per point, the bounding box of pixels
//       whose alpha is above N (default 32 of 255) in points from the window's top-left, the
//       number of such pixels in the outermost column or row on each side (left, right, top,
//       bottom), `cut`: 1 when any side named by --sides (default all four) has one, else 0, and
//       last the frame's own on-screen rect (ScreenCaptureKit's SCStreamFrameInfo.screenRect, in
//       its own coordinates; `-` on the fallback), which belongs to the image itself.
//       First line: `# pixels window=N mode=sck ... start_ns=T display=WxH scale=S fps=F
//       refresh=R interval=1/240` (T, the uptime nanoseconds that ms counts from, so other logs on
//       that clock line up; the captured window's display: its size, scale, AppKit's frame rate
//       and its mode's refresh; the stream's minimum frame interval) or
//       `mode=screencapture ... reason=...`. Last, `# vsync ticks=N seconds=S per_second=P
//       longest_gap_ms=G` (that display's own refresh while sampling, from a display link), then
//       `# vsync_ms T1 T2 ...` (each of its ticks on the ms clock of the frames)
//       and `# cost frames=N complete=C seconds=S cpu_ms=C` (S to the millisecond, the end of the
//       sample on the ms clock), both also printed. If ScreenCaptureKit is
//       refused, cannot start or sends no frame in 1 s, it falls back to `screencapture -l` at the
//       rate that comes and says so in the mode line; --fallback forces that (its own check).
import AppKit
import CoreGraphics
import CoreMedia
import Foundation
import ImageIO
import QuartzCore
import ScreenCaptureKit

func list() {
    let options: CGWindowListOption = [.optionAll]
    guard let windows = CGWindowListCopyWindowInfo(options, kCGNullWindowID) as? [[String: Any]] else {
        FileHandle.standardError.write("the window server gave no list\n".data(using: .utf8)!)
        exit(1)
    }
    for window in windows {
        let number = window[kCGWindowNumber as String] as? Int ?? -1
        let pid = window[kCGWindowOwnerPID as String] as? Int ?? -1
        let owner = (window[kCGWindowOwnerName as String] as? String ?? "").replacingOccurrences(of: "\t", with: " ")
        let layer = window[kCGWindowLayer as String] as? Int ?? 0
        let onScreen = (window[kCGWindowIsOnscreen as String] as? Bool ?? false) ? 1 : 0
        let name = (window[kCGWindowName as String] as? String ?? "").replacingOccurrences(of: "\t", with: " ")
        var x = 0, y = 0, w = 0, h = 0
        if let bounds = window[kCGWindowBounds as String] as? [String: Any],
           let rect = CGRect(dictionaryRepresentation: bounds as CFDictionary) {
            x = Int(rect.origin.x)
            y = Int(rect.origin.y)
            w = Int(rect.width)
            h = Int(rect.height)
        }
        print([String(number), String(pid), owner, String(layer), String(onScreen), String(x), String(y), String(w), String(h), name].joined(separator: "\t"))
    }
}

/// The image's pixels as RGBA bytes, with its width and height; nil if it cannot be read.
func rgba(_ path: String) -> (pixels: [UInt8], width: Int, height: Int)? {
    guard let source = CGImageSourceCreateWithURL(URL(fileURLWithPath: path) as CFURL, nil),
          let image = CGImageSourceCreateImageAtIndex(source, 0, nil) else {
        return nil
    }
    let width = image.width, height = image.height
    var pixels = [UInt8](repeating: 0, count: width * height * 4)
    guard let context = CGContext(data: &pixels, width: width, height: height, bitsPerComponent: 8,
                                  bytesPerRow: width * 4, space: CGColorSpaceCreateDeviceRGB(),
                                  bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) else {
        return nil
    }
    context.draw(image, in: CGRect(x: 0, y: 0, width: width, height: height))
    return (pixels, width, height)
}

func compare(_ capture: String, _ approved: String) {
    guard let a = rgba(capture) else { print("no-capture"); return }
    guard let b = rgba(approved) else { print("no-approved"); return }
    guard a.width == b.width, a.height == b.height else {
        print("size \(a.width)x\(a.height) \(b.width)x\(b.height)")
        return
    }
    var differing = 0
    var i = 0
    while i < a.pixels.count {
        for c in 0..<4 where abs(Int(a.pixels[i + c]) - Int(b.pixels[i + c])) > 24 {
            differing += 1
            break
        }
        i += 4
    }
    print("diff \(differing) \(a.width * a.height)")
}

func colours(_ path: String, skipTop: Int) {
    guard let (pixels, width, height) = rgba(path) else {
        FileHandle.standardError.write("cannot read \(path)\n".data(using: .utf8)!)
        exit(1)
    }
    // A capture of a 640-point window is 640 or 1280 pixels wide: its scale in pixels per point.
    let scale = max(1, width / 640)
    var seen = Set<UInt32>()
    var i = min(skipTop * scale, height) * width * 4
    while i < pixels.count {
        seen.insert(UInt32(pixels[i]) << 16 | UInt32(pixels[i + 1]) << 8 | UInt32(pixels[i + 2]))
        i += 4
    }
    print(seen.count)
}

/// The bounds of these windows, top-left points, in one call to the window server.
func bounds(_ ids: [CGWindowID]) -> [CGWindowID: CGRect] {
    // The array holds the window ids themselves as its values, not CFNumbers (the slice 0 spike).
    var raw = ids.map { UnsafeRawPointer(bitPattern: UInt($0)) }
    guard let array = CFArrayCreate(nil, &raw, raw.count, nil),
          let info = CGWindowListCreateDescriptionFromArray(array) as? [[String: Any]] else { return [:] }
    var out: [CGWindowID: CGRect] = [:]
    for w in info {
        guard (w[kCGWindowIsOnscreen as String] as? Bool) == true,
              let n = w[kCGWindowNumber as String] as? Int,
              let b = w[kCGWindowBounds as String] as? [String: Any],
              let r = CGRect(dictionaryRepresentation: b as CFDictionary) else { continue }
        out[CGWindowID(n)] = r
    }
    return out
}

/// Hyper's and the panel's window numbers, from the full list; nil for one not on screen.
func find(_ pid: Int) -> (hyper: CGWindowID?, panel: CGWindowID?) {
    let all = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]] ?? []
    var hyper: CGWindowID?, panel: CGWindowID?
    for w in all where (w[kCGWindowOwnerPID as String] as? Int) == pid {
        guard let n = w[kCGWindowNumber as String] as? Int,
              let b = w[kCGWindowBounds as String] as? [String: Any],
              let r = CGRect(dictionaryRepresentation: b as CFDictionary) else { continue }
        let layer = w[kCGWindowLayer as String] as? Int ?? 0
        if (w[kCGWindowName as String] as? String) == "Quick panel" {
            panel = CGWindowID(n)
        } else if layer > 0, r.width == r.height, r.width >= 64, r.width <= 128 {
            hyper = CGWindowID(n)
        }
    }
    return (hyper, panel)
}

func cpuMs() -> Double {
    var usage = rusage()
    getrusage(RUSAGE_SELF, &usage)
    func ms(_ t: timeval) -> Double { Double(t.tv_sec) * 1000 + Double(t.tv_usec) / 1000 }
    return ms(usage.ru_utime) + ms(usage.ru_stime)
}

func frames(pid: Int, seconds: Double, out: String) {
    FileManager.default.createFile(atPath: out, contents: nil)
    guard let file = FileHandle(forWritingAtPath: out) else {
        FileHandle.standardError.write("cannot write \(out)\n".data(using: .utf8)!)
        exit(1)
    }
    func put(_ line: String) { file.write((line + "\n").data(using: .utf8)!) }
    if let screen = NSScreen.screens.first {
        let top = screen.frame.maxY
        let v = screen.visibleFrame
        put("# usable \(Int(v.minX)) \(Int(top - v.maxY)) \(Int(v.width)) \(Int(v.height))")
    }
    func cells(_ r: CGRect?) -> String {
        guard let r else { return "-\t-\t-\t-" }
        return String(format: "%.1f\t%.1f\t%.1f\t%.1f", r.minX, r.minY, r.width, r.height)
    }
    let period: UInt64 = 1_000_000_000 / 60
    let start = DispatchTime.now().uptimeNanoseconds
    let cpuStart = cpuMs()
    var ids = find(pid)
    // The full list is slow (tens of ms on the runner): a missing window is looked for at most
    // every 100 ms, so it does not stall the samples while the panel is not open.
    let lookEvery: UInt64 = 100_000_000
    var looked = start
    var samples = 0
    var next = start
    while next - start < UInt64(seconds * 1e9) {
        let now = DispatchTime.now().uptimeNanoseconds
        if now < next { usleep(UInt32((next - now) / 1000)) }
        if ids.hyper == nil || ids.panel == nil,
           DispatchTime.now().uptimeNanoseconds - looked >= lookEvery {
            ids = find(pid)
            looked = DispatchTime.now().uptimeNanoseconds
        }
        let known = [ids.hyper, ids.panel].compactMap { $0 }
        let b = bounds(known)
        let hyper = ids.hyper.flatMap { b[$0] }
        let panel = ids.panel.flatMap { b[$0] }
        // A window gone (closed, or made again) is looked for afresh next time.
        if hyper == nil { ids.hyper = nil }
        if panel == nil { ids.panel = nil }
        let t = Double(DispatchTime.now().uptimeNanoseconds - start) / 1e6
        put(String(format: "%.1f", t) + "\t" + cells(hyper) + "\t" + cells(panel))
        samples += 1
        // A late sample skips the ticks it missed rather than taking them back to back: a burst
        // records the same frame several times and hides the gap.
        next = max(next + period, DispatchTime.now().uptimeNanoseconds)
    }
    let wall = Double(DispatchTime.now().uptimeNanoseconds - start) / 1e9
    let cpu = cpuMs() - cpuStart
    let cost = String(format: "# cost samples=%d seconds=%.1f cpu_ms=%.0f per_second_ms=%.1f", samples, wall, cpu, cpu / wall)
    put(cost)
    print(cost)
}

// MARK: pixels (spec 1192, slice 0)

/// What one frame's pixels say: the box of pixels above the alpha threshold, in pixels from the
/// image's top-left, and the count of such pixels in the outermost column or row of each side.
struct Reading {
    var box: (x: Int, y: Int, w: Int, h: Int)?
    var left = 0, right = 0, top = 0, bottom = 0
}

/// Reads `width` x `height` pixels of 4 bytes each, `alphaAt` bytes into a pixel, `stride` bytes a
/// row, starting at `base`.
func read(_ base: UnsafePointer<UInt8>, stride: Int, width: Int, height: Int, alphaAt: Int, above: UInt8) -> Reading {
    var r = Reading()
    guard width > 0, height > 0 else { return r }
    var minX = Int.max, minY = Int.max, maxX = -1, maxY = -1
    for y in 0..<height {
        let row = base + y * stride + alphaAt
        for x in 0..<width where row[x * 4] > above {
            if x < minX { minX = x }
            if x > maxX { maxX = x }
            if y < minY { minY = y }
            if y > maxY { maxY = y }
            if x == 0 { r.left += 1 }
            if x == width - 1 { r.right += 1 }
            if y == 0 { r.top += 1 }
            if y == height - 1 { r.bottom += 1 }
        }
    }
    if maxX >= 0 { r.box = (minX, minY, maxX - minX + 1, maxY - minY + 1) }
    return r
}

/// The window a TARGET names: a number, or PID/TITLE (that owner's on-screen window of that name).
func window(_ target: String) -> CGWindowID? {
    if let n = UInt32(target) { return n }
    guard let slash = target.firstIndex(of: "/"), let pid = Int(target[..<slash]) else { return nil }
    let title = String(target[target.index(after: slash)...])
    let all = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]] ?? []
    for w in all where (w[kCGWindowOwnerPID as String] as? Int) == pid && (w[kCGWindowName as String] as? String) == title {
        if let n = w[kCGWindowNumber as String] as? Int { return CGWindowID(n) }
    }
    return nil
}

final class PixelLog {
    let file: FileHandle
    let sides: String
    let start = DispatchTime.now().uptimeNanoseconds
    let lock = NSLock()
    var frames = 0, complete = 0, closed = false
    /// False once the sampler has given ScreenCaptureKit up for the fallback: a late frame of
    /// that stream is dropped, so it never lands among the fallback's lines.
    var streamOpen = true

    init?(_ path: String, sides: String) {
        FileManager.default.createFile(atPath: path, contents: nil)
        guard let f = FileHandle(forWritingAtPath: path) else { return nil }
        file = f
        self.sides = sides
    }

    /// One frame's line. `nanos` is its time on the uptime clock; `reading` nil for an idle frame.
    /// `screen` is the frame's own on-screen rect (ScreenCaptureKit's screenRect), nil when the
    /// frame has none; `stream` is true for a ScreenCaptureKit frame.
    func frame(nanos: UInt64, frame: CGRect?, content: CGSize?, scale: Double, reading: Reading?,
               screen: CGRect? = nil, stream: Bool = false) {
        let ms = Double(Int64(nanos) - Int64(start)) / 1e6
        var cells = [String(format: "%.1f", ms), reading == nil ? "idle" : "complete"]
        if let f = frame {
            cells += [f.minX, f.minY, f.width, f.height].map { String(format: "%.1f", $0) }
        } else {
            cells += ["-", "-", "-", "-"]
        }
        if let r = reading, let c = content {
            cells += [String(format: "%.1f", c.width), String(format: "%.1f", c.height), String(format: "%.2f", scale)]
            if let b = r.box {
                cells += [b.x, b.y, b.w, b.h].map { String(format: "%.1f", Double($0) / scale) }
            } else {
                cells += ["-", "-", "-", "-"]
            }
            cells += [r.left, r.right, r.top, r.bottom].map(String.init)
            let cut = (sides.contains("l") && r.left > 0) || (sides.contains("r") && r.right > 0)
                || (sides.contains("t") && r.top > 0) || (sides.contains("b") && r.bottom > 0)
            cells.append(cut ? "1" : "0")
        } else {
            cells += Array(repeating: "-", count: 12)
        }
        if let s = screen {
            cells += [s.minX, s.minY, s.width, s.height].map { String(format: "%.1f", $0) }
        } else {
            cells += ["-", "-", "-", "-"]
        }
        lock.lock()
        defer { lock.unlock() }
        // A late frame of a stream being stopped is dropped once the log is closed, or once the
        // sampler has fallen back.
        guard !closed, !(stream && !streamOpen) else { return }
        frames += 1
        if reading != nil { complete += 1 }
        file.write((cells.joined(separator: "\t") + "\n").data(using: .utf8)!)
    }

    var count: Int { lock.lock(); defer { lock.unlock() }; return frames }

    func closeStream() { lock.lock(); streamOpen = false; lock.unlock() }

    func close(_ last: String) {
        lock.lock()
        defer { lock.unlock() }
        file.write((last + "\n").data(using: .utf8)!)
        closed = true
        file.closeFile()
    }
}

/// The ScreenCaptureKit stream's receiver: each frame's pixels are read on its own queue.
final class Sampler: NSObject, SCStreamOutput, SCStreamDelegate {
    let log: PixelLog
    let id: CGWindowID
    let above: UInt8
    private var stoppedError: Error?
    private let stopLock = NSLock()
    var stopped: Error? { stopLock.lock(); defer { stopLock.unlock() }; return stoppedError }
    var timebase = mach_timebase_info_data_t()

    init(log: PixelLog, id: CGWindowID, above: UInt8) {
        self.log = log
        self.id = id
        self.above = above
        mach_timebase_info(&timebase)
    }

    func stream(_ stream: SCStream, didStopWithError error: Error) {
        stopLock.lock()
        stoppedError = error
        stopLock.unlock()
    }

    func stream(_ stream: SCStream, didOutputSampleBuffer sample: CMSampleBuffer, of type: SCStreamOutputType) {
        guard type == .screen,
              let attachments = CMSampleBufferGetSampleAttachmentsArray(sample, createIfNecessary: false) as? [[SCStreamFrameInfo: Any]],
              let info = attachments.first,
              let raw = info[.status] as? Int, let status = SCFrameStatus(rawValue: raw) else { return }
        // The frame's display time, on the mach clock, as uptime nanoseconds (the log's clock).
        var nanos = DispatchTime.now().uptimeNanoseconds
        if let t = info[.displayTime] as? UInt64 {
            nanos = t * UInt64(timebase.numer) / UInt64(timebase.denom)
        }
        // The window server's frame is read when this callback runs, which can be after the image
        // was composed; screenRect is the frame's own on-screen rect, as ScreenCaptureKit gives it.
        let frame = bounds([id])[id]
        let screen = (info[.screenRect]).flatMap { CGRect(dictionaryRepresentation: $0 as! CFDictionary) }
        switch status {
        // The stream's first frame comes as `started`, with pixels like any complete one.
        case .complete, .started:
            guard let buffer = CMSampleBufferGetImageBuffer(sample) else { return }
            let scale = info[.scaleFactor] as? Double ?? 1
            var rect = CGRect(x: 0, y: 0, width: CVPixelBufferGetWidth(buffer), height: CVPixelBufferGetHeight(buffer))
            if let dict = info[.contentRect], let r = CGRect(dictionaryRepresentation: dict as! CFDictionary) {
                // In points of the frame; its pixels are `scale` a point. contentScale is 1 unless the
                // window had to be shrunk to fit the buffer, which this sampler's screen-sized
                // buffer prevents; it is not applied, and a size that disagrees with the window's
                // shows in content_w and content_h.
                rect = CGRect(x: r.minX * scale, y: r.minY * scale, width: r.width * scale, height: r.height * scale)
            }
            CVPixelBufferLockBaseAddress(buffer, .readOnly)
            defer { CVPixelBufferUnlockBaseAddress(buffer, .readOnly) }
            guard let base = CVPixelBufferGetBaseAddress(buffer) else { return }
            let stride = CVPixelBufferGetBytesPerRow(buffer)
            let x0 = max(0, Int(rect.minX.rounded())), y0 = max(0, Int(rect.minY.rounded()))
            let w = min(CVPixelBufferGetWidth(buffer) - x0, Int(rect.width.rounded()))
            let h = min(CVPixelBufferGetHeight(buffer) - y0, Int(rect.height.rounded()))
            let start = base.assumingMemoryBound(to: UInt8.self) + y0 * stride + x0 * 4
            // BGRA: alpha is the fourth byte.
            let reading = read(UnsafePointer(start), stride: stride, width: w, height: h, alphaAt: 3, above: above)
            log.frame(nanos: nanos, frame: frame, content: CGSize(width: Double(w) / scale, height: Double(h) / scale),
                      scale: scale, reading: reading, screen: screen, stream: true)
        case .idle:
            log.frame(nanos: nanos, frame: frame, content: nil, scale: 1, reading: nil, screen: screen, stream: true)
        default:
            return
        }
    }
}

/// Runs the main run loop until `done` or `deadline` (uptime nanoseconds).
func spin(until deadline: UInt64, _ done: () -> Bool = { false }) {
    while DispatchTime.now().uptimeNanoseconds < deadline, !done() {
        _ = RunLoop.main.run(mode: .default, before: Date(timeIntervalSinceNow: 0.01))
    }
}

/// The stream's minimum frame interval, as the mode line names it.
let streamInterval = CMTime(value: 1, timescale: 240)

/// Starts a stream on the window; nil and a reason when ScreenCaptureKit cannot.
func startStream(_ id: CGWindowID, sampler: Sampler) -> (SCStream?, String) {
    var content: SCShareableContent?, failure: String?
    SCShareableContent.getExcludingDesktopWindows(false, onScreenWindowsOnly: true) { c, e in
        content = c
        failure = e.map { "shareable content refused: \($0.localizedDescription)" } ?? (c == nil ? "no shareable content" : nil)
    }
    spin(until: DispatchTime.now().uptimeNanoseconds + 5_000_000_000) { content != nil || failure != nil }
    guard let content else { return (nil, failure ?? "no shareable content in 5 s") }
    guard let target = content.windows.first(where: { $0.windowID == id }) else {
        return (nil, "window \(id) is not among the shareable windows")
    }
    let config = SCStreamConfiguration()
    // A buffer the size of the largest screen, so the window is never scaled to fit it.
    let screen = NSScreen.screens.map { $0.frame.size.applying(.init(scaleX: $0.backingScaleFactor, y: $0.backingScaleFactor)) }
        .max(by: { $0.width * $0.height < $1.width * $1.height }) ?? CGSize(width: 3840, height: 2160)
    config.width = Int(screen.width)
    config.height = Int(screen.height)
    config.scalesToFit = false
    config.pixelFormat = kCVPixelFormatType_32BGRA
    config.backgroundColor = CGColor.clear
    config.showsCursor = false
    config.queueDepth = 8
    // Faster than any display the runner has, so no composed frame is held back. Idle lines
    // come about 4.5 ms apart with it (run 50878297073); the mode line names it (`interval=`).
    config.minimumFrameInterval = streamInterval
    if #available(macOS 14.0, *) {
        config.ignoreShadowsSingleWindow = true
        config.captureResolution = .best
    }
    let stream = SCStream(filter: SCContentFilter(desktopIndependentWindow: target), configuration: config, delegate: sampler)
    do {
        try stream.addStreamOutput(sampler, type: .screen, sampleHandlerQueue: DispatchQueue(label: "pixels"))
    } catch {
        return (nil, "the stream took no output: \(error.localizedDescription)")
    }
    var started = false
    failure = nil
    stream.startCapture { e in
        if let e { failure = "the stream did not start: \(e.localizedDescription)" } else { started = true }
    }
    spin(until: DispatchTime.now().uptimeNanoseconds + 5_000_000_000) { started || failure != nil }
    guard started else { return (nil, failure ?? "the stream did not start in 5 s") }
    return (stream, "")
}

/// The fallback: `screencapture -l` of the window, one after another, as fast as they come.
func screencaptures(_ id: CGWindowID, log: PixelLog, until deadline: UInt64, above: UInt8) {
    let png = NSTemporaryDirectory() + "rig-pixels-\(getpid()).png"
    defer { try? FileManager.default.removeItem(atPath: png) }
    while DispatchTime.now().uptimeNanoseconds < deadline {
        let taken = DispatchTime.now().uptimeNanoseconds
        let frame = bounds([id])[id]
        let p = Process()
        p.executableURL = URL(fileURLWithPath: "/usr/sbin/screencapture")
        p.arguments = ["-x", "-o", "-l", String(id), png]
        guard (try? p.run()) != nil else { break }
        p.waitUntilExit()
        guard p.terminationStatus == 0, var image = rgba(png) else { continue }
        let scale = frame.map { Double(image.width) / max(1, $0.width) } ?? 1
        // rgba() draws premultiplied RGBA: alpha is the fourth byte.
        let reading = image.pixels.withUnsafeMutableBufferPointer {
            read(UnsafePointer($0.baseAddress!), stride: image.width * 4, width: image.width, height: image.height, alphaAt: 3, above: above)
        }
        log.frame(nanos: taken, frame: frame, content: CGSize(width: Double(image.width) / scale, height: Double(image.height) / scale),
                  scale: scale, reading: reading)
    }
}

/// The main display's own refresh, counted while the sampler runs: whether a stretch with no
/// frame from the stream is the display stalling too, or only the stream (run 50878297073 had
/// stretches of about 1 s with no line at all).
final class VSync: NSObject {
    var ticks = 0, first = 0.0, last = 0.0, worst = 0.0
    /// Each tick on the frames' ms clock, so a gap can be judged where it falls.
    var times: [String] = []
    let startMs: Double
    init(start: UInt64) { startMs = Double(start) / 1e6 }
    @objc func tick(_ link: CADisplayLink) {
        // CADisplayLink's timestamp is CACurrentMediaTime: mach time in seconds, the clock that
        // DispatchTime's uptime and the frames' display times count on.
        let t = link.timestamp
        if ticks > 0 { worst = max(worst, t - last) } else { first = t }
        last = t
        ticks += 1
        times.append(String(format: "%.1f", t * 1000 - startMs))
    }
    var line: String {
        let span = last - first
        return String(format: "# vsync ticks=%d seconds=%.2f per_second=%.1f longest_gap_ms=%.1f",
                      ticks, span, span > 0 ? Double(ticks - 1) / span : 0, worst * 1000)
            + "\n# vsync_ms " + times.joined(separator: " ")
    }
}

/// The screen the window is on: the one holding its centre (window-server frame, top-left
/// points, against each screen's frame flipped from AppKit's bottom-left origin).
func screen(of frame: CGRect) -> NSScreen? {
    let top = NSScreen.screens.first?.frame.maxY ?? 0
    let centre = CGPoint(x: frame.midX, y: frame.midY)
    return NSScreen.screens.first { s in
        CGRect(x: s.frame.minX, y: top - s.frame.maxY, width: s.frame.width, height: s.frame.height).contains(centre)
    } ?? NSScreen.screens.first
}

/// The captured window's display as the mode line names it: points, pixels a point, the rate
/// AppKit says it draws at, and the display mode's refresh rate (0 when the mode does not say).
func displayFields(_ s: NSScreen?) -> String {
    guard let s else { return "display=none" }
    let number = (s.deviceDescription[NSDeviceDescriptionKey("NSScreenNumber")] as? NSNumber)?.uint32Value ?? CGMainDisplayID()
    let refresh = CGDisplayCopyDisplayMode(number)?.refreshRate ?? 0
    return String(format: "display=%ldx%ld scale=%.2f fps=%ld refresh=%.1f", Int(s.frame.width), Int(s.frame.height),
                  s.backingScaleFactor, s.maximumFramesPerSecond, refresh)
}

func pixels(target: String, seconds: Double, out: String, alpha: UInt8, sides: String, forced: Bool) {
    // A command-line tool's first window-server call: ScreenCaptureKit needs the connection.
    _ = NSApplication.shared
    guard let id = window(target), bounds([id])[id] != nil else {
        FileHandle.standardError.write("pixels: no window on screen for \(target)\n".data(using: .utf8)!)
        exit(1)
    }
    guard let log = PixelLog(out, sides: sides) else {
        FileHandle.standardError.write("cannot write \(out)\n".data(using: .utf8)!)
        exit(1)
    }
    let cpuStart = cpuMs()
    let deadline = log.start + UInt64(seconds * 1e9)
    let vsync = VSync(start: log.start)
    var link: CADisplayLink?
    // The display link and the mode line's fields are the captured window's own display.
    let display = bounds([id])[id].flatMap(screen(of:))
    let fields = displayFields(display) + " interval=\(streamInterval.value)/\(streamInterval.timescale)"
    if #available(macOS 14.0, *), let display {
        link = display.displayLink(target: vsync, selector: #selector(VSync.tick(_:)))
        link?.add(to: .main, forMode: .default)
    }
    var reason = "forced by --fallback"
    var header = ""
    if !forced {
        let sampler = Sampler(log: log, id: id, above: alpha)
        let (stream, why) = startStream(id, sampler: sampler)
        reason = why
        if let stream {
            header = "# pixels window=\(id) mode=sck alpha=\(alpha) sides=\(sides) start_ns=\(log.start) \(fields)"
            // A stream that sends nothing in its first second is as good as refused.
            spin(until: min(deadline, DispatchTime.now().uptimeNanoseconds + 1_000_000_000)) { log.count > 0 }
            if log.count > 0 || DispatchTime.now().uptimeNanoseconds >= deadline {
                spin(until: deadline) { sampler.stopped != nil }
                var done = false
                stream.stopCapture { _ in done = true }
                spin(until: DispatchTime.now().uptimeNanoseconds + 2_000_000_000) { done }
                if let e = sampler.stopped { header += " stopped=\"\(e.localizedDescription)\"" }
            } else {
                log.closeStream()
                var done = false
                stream.stopCapture { _ in done = true }
                spin(until: DispatchTime.now().uptimeNanoseconds + 2_000_000_000) { done }
                reason = "no frame in 1 s"
                header = ""
            }
        }
    }
    if header.isEmpty {
        header = "# pixels window=\(id) mode=screencapture alpha=\(alpha) sides=\(sides) start_ns=\(log.start) \(fields) reason=\"\(reason)\""
        screencaptures(id, log: log, until: deadline, above: alpha)
    }
    link?.invalidate()
    let wall = Double(DispatchTime.now().uptimeNanoseconds - log.start) / 1e9
    let cost = vsync.line + "\n" + String(format: "# cost frames=%d complete=%d seconds=%.3f cpu_ms=%.0f", log.frames, log.complete, wall, cpuMs() - cpuStart)
    log.close(cost)
    // The mode line first: the frames were written as they came, so it is put in front now.
    if let body = try? String(contentsOfFile: out, encoding: .utf8) {
        try? (header + "\n" + body).write(toFile: out, atomically: true, encoding: .utf8)
    }
    print(header)
    print(cost)
}

let arguments = CommandLine.arguments
switch arguments.count > 1 ? arguments[1] : "" {
case "list": list()
case "frames" where arguments.count == 5:
    guard let pid = Int(arguments[2]), let seconds = Double(arguments[3]), seconds > 0 else {
        FileHandle.standardError.write("frames needs a pid and a number of seconds\n".data(using: .utf8)!)
        exit(2)
    }
    frames(pid: pid, seconds: seconds, out: arguments[4])
case "pixels" where arguments.count >= 5:
    guard let seconds = Double(arguments[3]), seconds > 0 else {
        FileHandle.standardError.write("pixels needs a window and a number of seconds\n".data(using: .utf8)!)
        exit(2)
    }
    var alpha = 32, sides = "lrtb", forced = false
    var rest = Array(arguments.dropFirst(5))
    while let flag = rest.first {
        rest.removeFirst()
        switch flag {
        case "--alpha": alpha = Int(rest.first ?? "") ?? -1; if !rest.isEmpty { rest.removeFirst() }
        case "--sides": sides = rest.first ?? ""; if !rest.isEmpty { rest.removeFirst() }
        case "--fallback": forced = true
        default: alpha = -1
        }
    }
    guard (0...254).contains(alpha), !sides.isEmpty, sides.allSatisfy({ "lrtb".contains($0) }) else {
        FileHandle.standardError.write("pixels: --alpha takes 0 to 254, --sides some of lrtb\n".data(using: .utf8)!)
        exit(2)
    }
    pixels(target: arguments[2], seconds: seconds, out: arguments[4], alpha: UInt8(alpha), sides: sides, forced: forced)
case "colours" where arguments.count == 3: colours(arguments[2], skipTop: 0)
case "colours" where arguments.count == 4: colours(arguments[2], skipTop: Int(arguments[3]) ?? 0)
case "compare" where arguments.count == 4: compare(arguments[2], arguments[3])
default:
    FileHandle.standardError.write("usage: rig-windows.swift list | colours FILE.png [SKIP_TOP] | compare CAPTURE.png APPROVED.png | frames PID SECONDS OUT.tsv | pixels TARGET SECONDS OUT.tsv [--alpha N] [--sides lrtb] [--fallback]\n".data(using: .utf8)!)
    exit(2)
}
