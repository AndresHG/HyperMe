// Issue 848 (spec 671, layer 2): what scripts/rig-app-start.sh reads from the window server.
// Reads only; posts nothing.
//
//   swift scripts/rig-windows.swift list
//       One line per window, tab-separated: number, owner pid, owner name, layer, on screen (1, 0
//       or ?), x, y, width, height (points), name; the windows on screen first, front to back, then
//       the others. `?`: it came or went while the list was read, so it is neither on screen nor
//       gone, and its line, with the others, says nothing of its order: read again. A window's name is visible only to a process
//       allowed to record the screen: on a hosted runner the job's shell is (the image grants
//       bash), so the names of the app's windows are read.
//   rig-windows screens
//       Each screen's frame, `x,y,WxH` in points from the main screen's top left, main screen first.
//   swift scripts/rig-windows.swift pointer
//       `pointer X Y left up` (or `down`): the pointer, top-left points as the list's, and whether
//       the window server has the left button pressed.
//   swift scripts/rig-windows.swift colours FILE.png [SKIP_TOP]
//       The number of distinct colours in the image, below its top SKIP_TOP points (a window's
//       title bar; the image's own scale is read from its width against the window's, so give
//       points): a window whose page never drew is one or two flat colours there.
//   swift scripts/rig-windows.swift colours FILE.png beside HEIGHT FROM TO
//       The same without the rows FROM to TO, in points of a window HEIGHT points high.
//   swift scripts/rig-windows.swift compare CAPTURE.png APPROVED.png [WIDTH X,Y,W,H ...]
//       One line for scripts/rig-live-lib.sh's look_verdict (spec 671 AC-31): `diff N TOTAL`, the
//       pixels whose red, green, blue or alpha differ by more than 24 of 255, of all; `size WxH
//       WxH` when the two differ in size; `no-capture` or `no-approved` when one cannot be read.
//       With the window's WIDTH in points, the rectangles after it (points from its top left) are
//       left out of both images and of the total.
//   swift scripts/rig-windows.swift reds FILE.png
//       The number of its pixels that are plainly red (spec 1293: the sign and the icon of a meeting).
//   swift scripts/rig-windows.swift words FILE.png…
//       The words macOS's own text recogniser reads in each image, one line an image (#1233: the countdown in
//       Hyper's pill). The image is read four times larger: the digits are 13 points tall.
//   rig-windows motion
//       `reduced` or `full`: whether macOS asks apps to reduce motion.
//   rig-windows frames PID SECONDS OUT.tsv [NAME]
//       Spec 1049, slice 1: the frame sampler of live::panel_follows_drag (AC-6). For SECONDS, at
//       60 a second (the runner display's rate), Hyper's window (the app's square window of 64 to
//       128 points above normal ones, the rule of scripts/rig-live-lib.sh's bubble_centre) and the
//       quick panel's (the app's window named "Quick panel") as the window server has them.
//       Both come from one call each time, never one from AppKit and one from the window server:
//       slice 0 found AppKit's frame of Hyper up to 12 pt behind the window server's during a
//       drag (docs/results/2026-12-18-quick-panel-slice-0.md), so only like with like compares.
//       OUT gets `# usable X Y W H` (the main screen's usable area, top-left points), `# clock MS`
//       (the wall clock's Unix ms at its 0 ms, so its frames line up with the app's notes, `GET
//       /rig/panel-log`; spec 1049 slice 6), `# uptime MS` (the uptime clock's ms at the same
//       moment, which the gesture helper's times are on too; 1435 AC-3), then one
//       line a sample, tab-separated: milliseconds since the start, Hyper's x y w h, the panel's
//       x y w h, `-` for a window not on screen. Last, its own cost, which the record states:
//       `# cost samples=N seconds=S cpu_ms=C per_second_ms=P` (processor time of this process
//       per second sampled), also printed. scripts/rig-live-lib.sh's drag_verdict reads OUT.
//       Each sample waits for its tick exactly (waitUntil, #1364), and that cost includes the wait.
//       NAME samples that window of the app in the quick panel's place (spec 1364 AC-9: "Dictation
//       pill"). Compile it (`swiftc -O`) for this: run as a script, its first samples wait on the compiler.
import AppKit
import CoreGraphics
import Foundation
import ImageIO
import Vision

// WINDOW-LIST begin
/// The ordered on-screen windows and all the windows, two answers taken one after the other, as one
/// list. Only the ordered one says what is in front of what. A window the two do not agree on came or
/// went between them: `?`, after the ordered ones, never among them (#1364: the pill came up between
/// the two and was read as behind Hyper).
func merged(ordered: [[String: Any]], all: [[String: Any]]) -> [([String: Any], String)] {
    func number(_ window: [String: Any]) -> Int { window[kCGWindowNumber as String] as? Int ?? -1 }
    func shown(_ window: [String: Any]) -> Bool { window[kCGWindowIsOnscreen as String] as? Bool ?? false }
    let first = Set(ordered.map(number))
    let second = Set(all.filter(shown).map(number))
    var told: [([String: Any], String)] = []
    var others: [([String: Any], String)] = []
    for window in ordered {
        if second.contains(number(window)) { told.append((window, "1")) } else { others.append((window, "?")) }
    }
    for window in all where !first.contains(number(window)) {
        others.append((window, shown(window) ? "?" : "0"))
    }
    return told + others
}

func list() {
    // Only the on-screen list comes front to back; `.optionAll` has no order, and read as one it said
    // Home was over a window that was over Home (#1244). So: the on-screen windows, then the rest.
    guard let shown = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]],
          let all = CGWindowListCopyWindowInfo([.optionAll], kCGNullWindowID) as? [[String: Any]] else {
        FileHandle.standardError.write("the window server gave no list\n".data(using: .utf8)!)
        exit(1)
    }
    for (window, onScreen) in merged(ordered: shown, all: all) {
        let number = window[kCGWindowNumber as String] as? Int ?? -1
        let pid = window[kCGWindowOwnerPID as String] as? Int ?? -1
        let owner = (window[kCGWindowOwnerName as String] as? String ?? "").replacingOccurrences(of: "\t", with: " ")
        let layer = window[kCGWindowLayer as String] as? Int ?? 0
        let name = (window[kCGWindowName as String] as? String ?? "").replacingOccurrences(of: "\t", with: " ")
        var x = 0, y = 0, w = 0, h = 0
        if let bounds = window[kCGWindowBounds as String] as? [String: Any],
           let rect = CGRect(dictionaryRepresentation: bounds as CFDictionary) {
            x = Int(rect.origin.x)
            y = Int(rect.origin.y)
            w = Int(rect.width)
            h = Int(rect.height)
        }
        print([String(number), String(pid), owner, String(layer), onScreen, String(x), String(y), String(w), String(h), name].joined(separator: "\t"))
    }
}
// WINDOW-LIST end

func pointer() {
    guard let at = CGEvent(source: nil)?.location else { print("pointer unknown"); return }
    let down = CGEventSource.buttonState(.combinedSessionState, button: .left)
    print("pointer \(Int(at.x)) \(Int(at.y)) left \(down ? "down" : "up")")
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

/// `ignored`: rectangles left out of both images, in points of a window `width` points wide.
func compare(_ capture: String, _ approved: String, width: Double = 0, ignored: [CGRect] = []) {
    guard let a = rgba(capture) else { print("no-capture"); return }
    guard let b = rgba(approved) else { print("no-approved"); return }
    guard a.width == b.width, a.height == b.height else {
        print("size \(a.width)x\(a.height) \(b.width)x\(b.height)")
        return
    }
    let scale = width > 0 ? Double(a.width) / width : 1
    let left = ignored.map { $0.applying(CGAffineTransform(scaleX: scale, y: scale)) }
    var differing = 0
    var compared = 0
    var i = -4
    while i + 4 < a.pixels.count {
        i += 4
        let at = CGPoint(x: i / 4 % a.width, y: i / 4 / a.width)
        if left.contains(where: { $0.contains(at) }) { continue }
        compared += 1
        for c in 0..<4 where abs(Int(a.pixels[i + c]) - Int(b.pixels[i + c])) > 24 {
            differing += 1
            break
        }
    }
    print("diff \(differing) \(compared)")
}

func colours(_ path: String, skipTop: Int, beside: (height: Int, from: Int, to: Int)? = nil) {
    guard let (pixels, width, height) = rgba(path) else {
        FileHandle.standardError.write("cannot read \(path)\n".data(using: .utf8)!)
        exit(1)
    }
    // A capture of a 640-point window is 640 or 1280 pixels wide: its scale in pixels per point.
    let scale = max(1, width / 640)
    var seen = Set<UInt32>()
    var i = min(skipTop * scale, height) * width * 4
    while i < pixels.count {
        if let beside {
            let y = i / 4 / width * beside.height / height
            if y >= beside.from && y < beside.to { i += 4; continue }
        }
        seen.insert(UInt32(pixels[i]) << 16 | UInt32(pixels[i + 1]) << 8 | UInt32(pixels[i + 2]))
        i += 4
    }
    print(seen.count)
}

func reds(_ path: String) {
    guard let (pixels, _, _) = rgba(path) else {
        FileHandle.standardError.write("cannot read \(path)\n".data(using: .utf8)!)
        exit(1)
    }
    // #FF4D4F, whatever the display's colours make of it.
    print(stride(from: 0, to: pixels.count, by: 4).filter { i in
        let (red, green, blue) = (Int(pixels[i]), Int(pixels[i + 1]), Int(pixels[i + 2]))
        return red > 180 && red - max(green, blue) > 80
    }.count)
}

func words(_ path: String) {
    guard let source = CGImageSourceCreateWithURL(URL(fileURLWithPath: path) as CFURL, nil),
          let image = CGImageSourceCreateImageAtIndex(source, 0, nil),
          let context = CGContext(data: nil, width: image.width * 4, height: image.height * 4,
                                  bitsPerComponent: 8, bytesPerRow: 0, space: CGColorSpaceCreateDeviceRGB(),
                                  bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) else {
        FileHandle.standardError.write("cannot read \(path)\n".data(using: .utf8)!)
        exit(1)
    }
    let all = CGRect(x: 0, y: 0, width: context.width, height: context.height)
    context.setFillColor(CGColor(gray: 0, alpha: 1))
    context.fill(all)
    context.interpolationQuality = .high
    context.draw(image, in: all)
    let request = VNRecognizeTextRequest()
    request.recognitionLevel = .accurate
    request.usesLanguageCorrection = false
    do {
        try VNImageRequestHandler(cgImage: context.makeImage()!).perform([request])
    } catch {
        FileHandle.standardError.write("\(error)\n".data(using: .utf8)!)
        exit(1)
    }
    print((request.results ?? []).compactMap { $0.topCandidates(1).first?.string }.joined(separator: " "))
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

/// Hyper's window number and that of the app's window named `name`, from the full list; nil for one
/// not on screen. With `hidden`, the named window also when it is made and not on screen.
func find(_ pid: Int, _ name: String, hidden: Bool = false) -> (hyper: CGWindowID?, panel: CGWindowID?) {
    let which: CGWindowListOption = hidden ? .optionAll : .optionOnScreenOnly
    let all = CGWindowListCopyWindowInfo(which, kCGNullWindowID) as? [[String: Any]] ?? []
    var hyper: CGWindowID?, panel: CGWindowID?
    for w in all where (w[kCGWindowOwnerPID as String] as? Int) == pid {
        guard let n = w[kCGWindowNumber as String] as? Int,
              let b = w[kCGWindowBounds as String] as? [String: Any],
              let r = CGRect(dictionaryRepresentation: b as CFDictionary) else { continue }
        let layer = w[kCGWindowLayer as String] as? Int ?? 0
        let shows = (w[kCGWindowIsOnscreen as String] as? Bool) == true
        if (w[kCGWindowName as String] as? String) == name {
            if shows || panel == nil { panel = CGWindowID(n) }
        } else if shows, layer > 0, r.width == r.height, r.width >= 64, r.width <= 128 {
            hyper = CGWindowID(n)
        }
    }
    return (hyper, panel)
}

// EXACT-WAIT begin
/// Returns at `tick`. macOS may fire a timer late to fire it with others: for a process it holds to
/// its slowest usual tier by four times the wait (xnu, osfmk/arm/arm_timer.c, latency_qos_scale),
/// and a thread is held to its process's tier (osfmk/kern/thread_policy.c). #1364: usleep(8 ms) woke
/// after up to 40 on the hosted Mac. So each sleep is a fifth of what is left: four times late, it
/// still ends at the tick. The last quarter of a millisecond is spun.
func waitUntil(_ tick: UInt64, now: () -> UInt64, sleep: (UInt64) -> Void) {
    while true {
        let at = now()
        if at >= tick { return }
        if tick - at > 250_000 { sleep((tick - at) / 5) }
    }
}

/// The first tick after `now`, counted from the `last` one: a late sample skips the ticks it missed.
func tickAfter(_ last: UInt64, period: UInt64, now: UInt64) -> UInt64 {
    now < last + period ? last + period : last + ((now - last) / period + 1) * period
}
// EXACT-WAIT end

func cpuMs() -> Double {
    var usage = rusage()
    getrusage(RUSAGE_SELF, &usage)
    func ms(_ t: timeval) -> Double { Double(t.tv_sec) * 1000 + Double(t.tv_usec) / 1000 }
    return ms(usage.ru_utime) + ms(usage.ru_stime)
}

func frames(pid: Int, seconds: Double, out: String, name: String) {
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
    // Said to macOS as well: these samples are for timing (waitUntil).
    let activity = ProcessInfo.processInfo.beginActivity(options: [.userInitiated, .latencyCritical], reason: "timed samples")
    defer { ProcessInfo.processInfo.endActivity(activity) }
    pthread_set_qos_class_self_np(QOS_CLASS_USER_INTERACTIVE, 0)
    var timebase = mach_timebase_info_data_t()
    mach_timebase_info(&timebase)
    let start = DispatchTime.now().uptimeNanoseconds
    put("# clock \(Int64(Date().timeIntervalSince1970 * 1000))")
    put(String(format: "# uptime %.1f", Double(start) / 1e6))
    let cpuStart = cpuMs()
    var ids = find(pid, name, hidden: true)
    var missing = true
    // The full list is slow (tens of ms on the runner): a missing window is looked for at most
    // every 100 ms, so it does not stall the samples while the panel is not open. Its number is kept
    // meanwhile: the same window back on screen is seen at the next sample.
    let lookEvery: UInt64 = 100_000_000
    var looked = start
    var samples = 0
    var next = start
    while next - start < UInt64(seconds * 1e9) {
        waitUntil(next, now: { DispatchTime.now().uptimeNanoseconds }, sleep: { ns in
            _ = mach_wait_until(mach_absolute_time() + ns * UInt64(timebase.denom) / UInt64(timebase.numer))
        })
        if missing,
           DispatchTime.now().uptimeNanoseconds - looked >= lookEvery {
            let found = find(pid, name)
            ids = (found.hyper ?? ids.hyper, found.panel ?? ids.panel)
            looked = DispatchTime.now().uptimeNanoseconds
        }
        let known = [ids.hyper, ids.panel].compactMap { $0 }
        let b = bounds(known)
        let hyper = ids.hyper.flatMap { b[$0] }
        let panel = ids.panel.flatMap { b[$0] }
        // A window gone may come back as another one: it is looked for again.
        missing = hyper == nil || panel == nil
        let t = Double(DispatchTime.now().uptimeNanoseconds - start) / 1e6
        put(String(format: "%.1f", t) + "\t" + cells(hyper) + "\t" + cells(panel))
        samples += 1
        // A late sample skips the ticks it missed rather than taking them back to back: a burst
        // records the same frame several times and hides the gap.
        next = tickAfter(next, period: period, now: DispatchTime.now().uptimeNanoseconds)
    }
    let wall = Double(DispatchTime.now().uptimeNanoseconds - start) / 1e9
    let cpu = cpuMs() - cpuStart
    let cost = String(format: "# cost samples=%d seconds=%.1f cpu_ms=%.0f per_second_ms=%.1f", samples, wall, cpu, cpu / wall)
    put(cost)
    print(cost)
}

let arguments = CommandLine.arguments
switch arguments.count > 1 ? arguments[1] : "" {
case "list": list()
case "screens":
    let main = NSScreen.screens.first?.frame.height ?? 0
    for f in NSScreen.screens.map(\.frame) {
        print("\(Int(f.minX)),\(Int(main - f.maxY)),\(Int(f.width))x\(Int(f.height))")
    }
case "pointer": pointer()
case "motion": print(NSWorkspace.shared.accessibilityDisplayShouldReduceMotion ? "reduced" : "full")
case "frames" where (5...6).contains(arguments.count):
    guard let pid = Int(arguments[2]), let seconds = Double(arguments[3]), seconds > 0 else {
        FileHandle.standardError.write("frames needs a pid and a number of seconds\n".data(using: .utf8)!)
        exit(2)
    }
    frames(pid: pid, seconds: seconds, out: arguments[4], name: arguments.count == 6 ? arguments[5] : "Quick panel")
case "colours" where arguments.count == 3: colours(arguments[2], skipTop: 0)
case "colours" where arguments.count == 7 && arguments[3] == "beside":
    let rows = arguments[4...].compactMap { Int($0) }
    guard rows.count == 3, rows[0] > 0 else { exit(2) }
    colours(arguments[2], skipTop: 0, beside: (rows[0], rows[1], rows[2]))
case "colours" where arguments.count == 4: colours(arguments[2], skipTop: Int(arguments[3]) ?? 0)
case "reds" where arguments.count == 3: reds(arguments[2])
case "words" where arguments.count >= 3: arguments.dropFirst(2).forEach(words)
case "compare" where arguments.count == 4: compare(arguments[2], arguments[3])
case "compare" where arguments.count > 5:
    let rects = arguments[5...].map { $0.split(separator: ",").compactMap { Double($0) } }
    guard let width = Double(arguments[4]), width > 0, rects.allSatisfy({ $0.count == 4 }) else { exit(2) }
    compare(arguments[2], arguments[3], width: width, ignored: rects.map { CGRect(x: $0[0], y: $0[1], width: $0[2], height: $0[3]) })
default:
    FileHandle.standardError.write("usage: rig-windows.swift list | screens | pointer | motion | reds FILE.png | words FILE.png… | colours FILE.png [SKIP_TOP | beside HEIGHT FROM TO] | compare CAPTURE.png APPROVED.png [WIDTH X,Y,W,H ...] | frames PID SECONDS OUT.tsv [NAME]\n".data(using: .utf8)!)
    exit(2)
}
