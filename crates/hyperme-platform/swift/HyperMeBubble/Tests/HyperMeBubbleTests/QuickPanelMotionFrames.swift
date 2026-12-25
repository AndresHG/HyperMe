// Issue 1243, for the design pass: the quick panel's open, hop, close and tab switch as the screen
// shows them, the window's shadow included. macOS draws the shadow and the panel's material on the real
// screen only, so the offscreen renders (QuickPanelRenderTests) cannot show either.
//
// Compiled only with `HYPERME_SWIFT_MOTION_FRAMES=1`, which the "Approve images" workflow sets
// (`-f which=motions`), and run only on a GitHub-hosted Mac: it opens windows on the screen and
// records it. It judges no look. It is red when the recording cannot show a motion: too few frames
// with the panel on its way.
//
// Written to HYPER_FRAMES_OUT, for each take of each motion: its frames,
// `<backdrop>-<motion>-take<n>-<ms since the command>.png`, and a sheet of them in order,
// `sheet-<backdrop>-<motion>-take<n>.png`. The takes are never mixed: a motion starts when Core
// Animation commits it, a frame or more after the command and not the same in every take, so mixed
// frames would show a bounce that is not there.
//
// The stream's set-up (up to 240 frames a second, read on its own queue) follows `rig-windows pixels`
// of #1201, which measures one window without its shadow and keeps no picture.
#if MOTION_FRAMES
import AppKit
import CoreMedia
import XCTest
@preconcurrency import ScreenCaptureKit

@testable import HyperMeBubble

/// One frame of the screen, and when it was shown (seconds on `CACurrentMediaTime`'s clock).
private struct ScreenFrame: @unchecked Sendable {
    let time: TimeInterval
    let image: CGImage
}

/// Keeps each new frame of a take, and between takes only the last one: a still screen sends none.
/// The stream's callbacks come on its own queue.
private final class ScreenRecorder: NSObject, SCStreamOutput, SCStreamDelegate, @unchecked Sendable {
    private let lock = NSLock()
    private var frames: [ScreenFrame] = []
    /// The screen as last recorded, kept through a take that brings no frame.
    private var last: ScreenFrame?
    private var recording = false
    private var error: Error?

    /// Starts a take; the screen as it was last recorded.
    func start() -> ScreenFrame? {
        lock.withLock {
            frames = []
            recording = true
            return last
        }
    }

    /// Ends the take: its frames, and why the stream stopped by itself, if it did.
    func stop() -> (frames: [ScreenFrame], error: Error?) {
        lock.withLock {
            recording = false
            defer { frames = [] }
            return (frames, error)
        }
    }

    func stream(_ stream: SCStream, didStopWithError error: Error) {
        lock.withLock { self.error = error }
    }

    func stream(_ stream: SCStream, didOutputSampleBuffer sample: CMSampleBuffer, of type: SCStreamOutputType) {
        // A frame with nothing new on screen comes without pixels.
        guard type == .screen, let buffer = CMSampleBufferGetImageBuffer(sample) else { return }
        CVPixelBufferLockBaseAddress(buffer, .readOnly)
        defer { CVPixelBufferUnlockBaseAddress(buffer, .readOnly) }
        // `makeImage` copies the pixels: the stream uses its buffers again.
        guard let context = CGContext(
            data: CVPixelBufferGetBaseAddress(buffer), width: CVPixelBufferGetWidth(buffer),
            height: CVPixelBufferGetHeight(buffer), bitsPerComponent: 8,
            bytesPerRow: CVPixelBufferGetBytesPerRow(buffer), space: CGColorSpace(name: CGColorSpace.sRGB)!,
            bitmapInfo: CGImageAlphaInfo.premultipliedFirst.rawValue | CGBitmapInfo.byteOrder32Little.rawValue),
            let image = context.makeImage()
        else { return }
        let time = CMSampleBufferGetPresentationTimeStamp(sample).seconds
        lock.withLock {
            let frame = ScreenFrame(time: time, image: image)
            last = frame
            if recording { frames.append(frame) }
        }
    }
}

@MainActor
final class QuickPanelMotionFrames: XCTestCase {
    private static let panelSize = CGSize(width: 420, height: 520)
    /// Room around the panel and Hyper, wider than the shadow.
    private static let margin: CGFloat = 60
    /// How long each motion is recorded, from its command: the motion, and the shadow's return.
    private static let recorded: TimeInterval = 0.5
    /// The runner's display skips frames at times, 33 to 48 ms and more (#1201, its results at
    /// 0693d8f), so a motion of 140 ms may show in 4 or 5. Each is recorded this many times: a switch
    /// of tab showed its end first in 15 of 48 before its start was held (run 51639835146), so few
    /// clean ones prove little.
    private static let takes = 8
    /// Under this many frames with the panel on its way, a motion's takes together, they cannot
    /// show it.
    private static let fewest = 8
    /// The same for the tab switch and the hop with Reduce motion, over sooner.
    private static let fewestFaint = 6
    /// And in each take: one that shows no motion is a jump a person would see, whatever the others
    /// show. Of a 100 ms motion the skips above may leave one frame.
    private static func fewestInTake(reduced: Bool) -> Int { reduced ? 1 : 2 }
    /// A hop's longest time in ms from its first change to the first frame with the panel at its new
    /// place (#1441). In two halves it took 117 to 250 in 16 takes; the hop with Reduce motion, one
    /// step, took 0 to 34 (run 51696597885).
    private static let longestGone = 70
    /// How much lower the panel is after the hop that also makes it smaller, as on a side with less
    /// room (5.2): 520 to 400.
    private static let shrink: CGFloat = 120
    /// From this take on the main thread notes how the panel's content looks (`Look`), and asks once
    /// for a screenshot on the way.
    private static let looksFrom = 7
    /// In this take, besides, a dot by the panel changes in every frame, so the stream has one to
    /// send for each the Mac draws. A motion that shows only here does not clear the panel: the dot
    /// keeps the window server drawing, which no user's Mac has.
    private static let dotIn = 8
    /// The panel's edge, in points: the window's shadow, off while it moves, draws a rim there, so a
    /// panel already in place without it would count as on its way (run 51605181627, dark open).
    private static let edge: CGFloat = 4

    /// A frame of a take, and how long after the command it was shown.
    private struct Shot {
        let ms: Int
        let image: CGImage
    }

    /// What a take notes about the panel beside its frames.
    private struct Look {
        let ms: Int
        let opacity: Float
        let scale: CGFloat
        /// Its motion is on the layer, and the window has its shadow.
        let runs: Bool
        let shadow: Bool
    }

    /// A screenshot asked for while a motion ran, and when it was asked for and came.
    private struct Midway {
        let asked: Int
        let came: Int
        let image: CGImage
    }

    /// Chat with To do's count on its tab, as Rust sends it on every tab: without it the tabs are
    /// built again and the switch has no motion.
    private static func chat(countOf todo: [UInt8]) throws -> [UInt8] {
        func object(_ bytes: [UInt8]) throws -> NSMutableDictionary {
            try XCTUnwrap(JSONSerialization.jsonObject(with: Data(bytes), options: .mutableContainers) as? NSMutableDictionary)
        }
        let chat = try object(try model("v1-chat.json"))
        chat["tabs"] = try object(todo)["tabs"]
        return Array(try JSONSerialization.data(withJSONObject: chat))
    }

    /// A dot that changes colour all the time, drawn by the window server and not by this process.
    private static func ticker(at origin: NSPoint) -> NSWindow {
        let window = NSWindow(
            contentRect: NSRect(origin: origin, size: CGSize(width: 16, height: 16)), styleMask: .borderless,
            backing: .buffered, defer: false)
        window.isReleasedWhenClosed = false
        window.contentView?.wantsLayer = true
        let change = CABasicAnimation(keyPath: "backgroundColor")
        change.fromValue = CGColor(gray: 0, alpha: 1)
        change.toValue = CGColor(gray: 1, alpha: 1)
        change.duration = 1
        change.autoreverses = true
        change.repeatCount = .infinity
        window.contentView?.layer?.add(change, forKey: "tick")
        return window
    }

    private static func model(_ name: String) throws -> [UInt8] {
        let folder = URL(fileURLWithPath: #filePath).deletingLastPathComponent().appendingPathComponent("panel-model")
        return Array(try Data(contentsOf: folder.appendingPathComponent(name)))
    }

    func testRecordTheMotions() async throws {
        let env = ProcessInfo.processInfo.environment
        // Two independent checks, as rig/probe/guard.sh: the variables, and the machine.
        guard env["GITHUB_ACTIONS"] == "true", env["RUNNER_ENVIRONMENT"] == "github-hosted",
              NSUserName() == "runner", env["ImageOS"]?.hasPrefix("macos") == true
        else { return XCTFail("REFUSED: the motions are recorded only on a GitHub-hosted macOS runner") }
        let out = URL(fileURLWithPath: try XCTUnwrap(env["HYPER_FRAMES_OUT"], "HYPER_FRAMES_OUT is not set"))
        try FileManager.default.createDirectory(at: out, withIntermediateDirectories: true)

        // As the app itself, and the rig's own windows.
        NSApplication.shared.setActivationPolicy(.accessory)
        let screen = try XCTUnwrap(NSScreen.screens.first)
        let bubble = kept(BubbleController(emit: { _ in }))
        // Up and to the left of Hyper, 8 pt away: the panel opens from its bottom right corner. The
        // two together in the middle of the screen.
        let cell = bubble.panel.frame.size
        bubble.apply(.place(
            x: screen.frame.midX + (Self.panelSize.width + 8 - cell.width) / 2,
            y: screen.frame.midY - (Self.panelSize.height + 8 + cell.height) / 2, glideMs: 0))
        bubble.apply(.show(true))
        let hyper = bubble.panel.frame
        let frame = NSRect(
            origin: NSPoint(x: hyper.minX - 8 - Self.panelSize.width, y: hyper.maxY + 8), size: Self.panelSize)
        let region = frame.union(hyper).insetBy(dx: -Self.margin, dy: -Self.margin)
        XCTAssertTrue(screen.frame.contains(region), "\(region) does not fit the screen, \(screen.frame)")

        let content = try await SCShareableContent.excludingDesktopWindows(false, onScreenWindowsOnly: true)
        let number = screen.deviceDescription[NSDeviceDescriptionKey("NSScreenNumber")] as? CGDirectDisplayID
        let display = try XCTUnwrap(content.displays.first { $0.displayID == number }, "the screen cannot be recorded")
        let config = SCStreamConfiguration()
        // The stream's points start at the display's top left.
        config.sourceRect = CGRect(
            x: region.minX - screen.frame.minX, y: screen.frame.maxY - region.maxY,
            width: region.width, height: region.height)
        config.width = Int(region.width * screen.backingScaleFactor)
        config.height = Int(region.height * screen.backingScaleFactor)
        config.pixelFormat = kCVPixelFormatType_32BGRA
        config.colorSpaceName = CGColorSpace.sRGB
        config.showsCursor = false
        config.queueDepth = 8
        // Faster than the runner's display, so no frame is held back.
        config.minimumFrameInterval = CMTime(value: 1, timescale: 240)
        let recorder = ScreenRecorder()
        let filter = SCContentFilter(display: display, excludingWindows: [])
        let stream = SCStream(filter: filter, configuration: config, delegate: recorder)
        try stream.addStreamOutput(recorder, type: .screen, sampleHandlerQueue: DispatchQueue(label: "frames"))
        try await stream.startCapture()

        // The panel's own pixels but its edge, at the top left of the recording. Hyper, which moves by itself, is
        // outside them.
        let scale = screen.backingScaleFactor
        let panelPixels = CGRect(
            x: Self.margin * scale, y: Self.margin * scale,
            width: Self.panelSize.width * scale, height: Self.panelSize.height * scale
        ).insetBy(dx: Self.edge * scale, dy: Self.edge * scale)
        // How far a hop goes, inside the room around the panel, and the pixels it brings the panel to.
        let shift = Self.margin * 2 / 3
        let newPixels = CGRect(
            x: panelPixels.maxX - (shift - Self.edge) * scale, y: panelPixels.minY,
            width: (shift - Self.edge) * scale, height: panelPixels.height)
        // The same for the hop to a smaller size, whose top is lower; and where only the old, taller
        // panel was, clear of the new one's shadow.
        let smallerPixels = CGRect(
            x: newPixels.minX, y: newPixels.minY + Self.shrink * scale,
            width: newPixels.width, height: newPixels.height - Self.shrink * scale)
        let oldPixels = CGRect(
            x: panelPixels.minX - shift * scale, y: panelPixels.minY,
            width: panelPixels.width, height: (Self.shrink - Self.margin) * scale)
        for backdrop in Backdrop.allCases {
            let behind = NSWindow(contentRect: region, styleMask: .borderless, backing: .buffered, defer: false)
            behind.isReleasedWhenClosed = false
            behind.backgroundColor = NSColor(cgColor: backdrop.color)
            _ = kept(behind)
            behind.orderFrontRegardless()
            // In the region's corner, clear of the panel, its shadow and Hyper.
            let ticker = kept(Self.ticker(at: NSPoint(x: region.minX + 4, y: region.minY + 4)))
            for reduced in [false, true] {
                let c = kept(QuickPanelController(emit: { _, _ in }, geometry: nil, bubble: { bubble }))
                c.takeKey = { _ in }
                c.reduceMotion = { reduced }
                let todo = try Self.model("v1-todo.json"), chat = try Self.chat(countOf: todo)
                let opened = PanelCommand.open(model: todo, frame: frame, side: 1, parented: true)
                // Where a hop starts: away from Hyper.
                let aside = frame.offsetBy(dx: -shift, dy: 0)
                let motions: [(name: String, lasts: TimeInterval, command: PanelCommand)] = [
                    ("open", reduced ? QuickPanelShow.reduced : QuickPanelShow.open, opened),
                    // From `aside`, so the window moves as in any hop, inside what is recorded. First
                    // the hop that also changes the size, as the later motions need the whole size.
                    ("hop-smaller", reduced ? QuickPanelHop.reduced : QuickPanelHop.into,
                     .place(
                        frame: NSRect(
                            x: frame.minX, y: frame.minY, width: frame.width, height: frame.height - Self.shrink),
                        side: 1, hop: true)),
                    ("hop", reduced ? QuickPanelHop.reduced : QuickPanelHop.into,
                     .place(frame: frame, side: 1, hop: true)),
                    ("tab", reduced ? QuickPanelMotion.reducedFade : Tokens.Motion.base, .update(chat)),
                    ("close", reduced ? QuickPanelShow.reduced : QuickPanelShow.close, .close(cause: 0)),
                ]
                var moving: [String: Int] = [:], wentBack: [String: Int] = [:]
                // The screen without the panel, for the hop.
                var empty: CGImage?
                for n in 1...Self.takes {
                    if n == Self.dotIn { ticker.orderFrontRegardless() } else { ticker.orderOut(nil) }
                    for motion in motions {
                        let hops = motion.name.hasPrefix("hop")
                        if hops {
                            c.apply(.place(frame: aside, side: 1, hop: false))
                        }
                        // At rest.
                        try await Task.sleep(for: .seconds(0.5))
                        let before = recorder.start()
                        let start = CACurrentMediaTime()
                        c.apply(motion.command)
                        c.panel?.panelView.rowList.reduceMotion = { reduced }
                        func sinceStart() -> Int { Int(((CACurrentMediaTime() - start) * 1000).rounded()) }
                        let applied = sinceStart()
                        var looks: [Look] = []
                        var midway: Task<Midway, Error>?
                        if n >= Self.looksFrom {
                            while CACurrentMediaTime() - start < Self.recorded {
                                if let panel = c.panel, let layer = panel.panelView.layer {
                                    let shown = layer.presentation() ?? layer
                                    let runs = motion.name == "tab"
                                        ? panel.panelView.tabFill.layer?.animation(forKey: QuickPanelView.segmentKey) != nil
                                        : layer.animation(forKey: hops ? QuickPanelHop.key : QuickPanelShow.key) != nil
                                    looks.append(Look(
                                        ms: sinceStart(), opacity: shown.opacity, scale: shown.transform.m11,
                                        runs: runs, shadow: panel.hasShadow))
                                    if runs, midway == nil, let seen = looks.first(where: \.runs), sinceStart() - seen.ms >= 40 {
                                        let asked = sinceStart()
                                        midway = Task {
                                            let image = try await SCScreenshotManager.captureImage(contentFilter: filter, configuration: config)
                                            return Midway(asked: asked, came: sinceStart(), image: image)
                                        }
                                    }
                                }
                                try await Task.sleep(for: .milliseconds(8))
                            }
                        } else {
                            try await Task.sleep(for: .seconds(Self.recorded))
                        }
                        let (frames, error) = recorder.stop()
                        XCTAssertNil(error, "the stream stopped")
                        // Whether the stream's last frame is what the screen shows.
                        let screenNow = try await SCScreenshotManager.captureImage(contentFilter: filter, configuration: config)
                        let shots = frames.map {
                            Shot(ms: Int((($0.time - start) * 1000).rounded()), image: $0.image)
                        }.filter { $0.ms >= 0 }
                        let name = "\(backdrop.rawValue)-\(motion.name)\(reduced ? "-reduced" : "")"
                        guard let first = before?.image ?? shots.first?.image else {
                            XCTFail("\(name) take \(n): no frame at all")
                            continue
                        }
                        // With Reduce motion a tab's content changes at once. What fades is the tab
                        // bar's fill, 11 to 12 of 255 from its track, so it takes a finer comparison.
                        if motion.name == "open" { empty = first }
                        // A hop only arrives (#1243, #1441): read from its first change, and only
                        // where the panel was not before, so its old place losing the shadow or the
                        // panel is no motion, and whole at once is a flash.
                        let part = !hops ? panelPixels : motion.name == "hop" ? newPixels : smallerPixels
                        let half = hops ? try Self.changed(shots, from: first, in: part) : shots
                        let onItsWay = hops
                            ? try Self.arriving(half, empty: try XCTUnwrap(empty), in: part)
                            : try Self.moving(
                                shots, from: first, in: part, lasts: motion.lasts,
                                faint: reduced && motion.name == "tab")
                        moving[name, default: 0] += onItsWay.count
                        XCTAssertGreaterThanOrEqual(
                            onItsWay.count, Self.fewestInTake(reduced: reduced), "\(name) take \(n): it shows no motion")
                        // The panel gone from its old place and not yet at the new one is a blink.
                        if hops, let left = try Self.changed(shots, from: first, in: panelPixels).first?.ms,
                           let arrived = onItsWay.first {
                            XCTAssertLessThanOrEqual(
                                arrived - left, Self.longestGone, "\(name) take \(n): the panel was gone")
                        }
                        // Laying out the new size must not leave the panel on the old side, whole or faint.
                        if motion.name == "hop-smaller" {
                            let bare = try XCTUnwrap(empty?.cropping(to: oldPixels))
                            let gone = try Self.changed(shots, from: first, in: oldPixels)
                            let still = try gone.filter {
                                OffscreenRender.difference(
                                    bare, try XCTUnwrap($0.image.cropping(to: oldPixels)), channel: 2) > 0.001
                            }.map(\.ms)
                            print("motion-old: \(name) take \(n): first change there at \(gone.first?.ms ?? -1), still something there at \(still)")
                            XCTAssertFalse(gone.isEmpty, "\(name) take \(n): the old place never changed")
                            if let from = gone.first?.ms, let last = still.last {
                                XCTAssertLessThanOrEqual(
                                    last - from, Self.longestGone, "\(name) take \(n): the panel stayed on the old side")
                            }
                        }
                        // The finer measure for every switch: the fill alone may flash.
                        let back = try Self.goingBack(half, in: part, faint: motion.name == "tab")
                        XCTAssertEqual(back, [], "\(name) take \(n): it shows its end, then goes back")
                        if !back.isEmpty { wentBack[name, default: 0] += 1 }
                        print("motion-frames: \(name) take \(n): \(Int(motion.lasts * 1000)) ms long, on its way at \(onItsWay), all frames at \(shots.map(\.ms)), the command took \(applied) ms")
                        if !looks.isEmpty {
                            // Milliseconds, opacity, scale; m: its motion is on the layer, s: the shadow is.
                            print("motion-looks: \(name) take \(n): " + looks.map {
                                String(format: "%d:%.2f/%.3f", $0.ms, $0.opacity, $0.scale)
                                    + ($0.runs ? "m" : "") + ($0.shadow ? "s" : "")
                            }.joined(separator: " "))
                        }
                        // Part-way here with no such frame in the take: the stream did not send it.
                        // Settled or empty proves nothing, as a screenshot can be late.
                        if case .failure(let error)? = await midway?.result {
                            print("motion-midway: \(name) take \(n): no screenshot: \(error)")
                        }
                        if let shot = try? await midway?.value {
                            let image = try XCTUnwrap(shot.image.cropping(to: panelPixels))
                            let fromBefore = OffscreenRender.difference(image, try XCTUnwrap(first.cropping(to: panelPixels)))
                            let fromAfter = OffscreenRender.difference(image, try XCTUnwrap(screenNow.cropping(to: panelPixels)))
                            print("motion-midway: \(name) take \(n): asked at \(shot.asked), came at \(shot.came), differs by \(fromBefore) from before and by \(fromAfter) from after")
                            try OffscreenRender.png(shot.image).write(to: out.appendingPathComponent("midway-\(name)-take\(n).png"))
                        }
                        let lastSeen = try XCTUnwrap((shots.last?.image ?? first).cropping(to: panelPixels))
                        let behindBy = OffscreenRender.difference(
                            lastSeen, try XCTUnwrap(screenNow.cropping(to: panelPixels)))
                        if behindBy > 0.001 {
                            print("motion-stale: \(name) take \(n): the screen differs from the stream's last frame by \(behindBy)")
                            try OffscreenRender.png(screenNow).write(to: out.appendingPathComponent("screen-\(name)-take\(n).png"))
                        }
                        try Self.keep(shots, after: first, of: name, take: n, in: out)
                    }
                }
                for (name, count) in moving {
                    print("motion-back: \(name): \(wentBack[name] ?? 0) of \(Self.takes) went back")
                    let fewest = name.hasSuffix("tab-reduced") || (name.contains("-hop") && name.hasSuffix("-reduced")) ? Self.fewestFaint : Self.fewest
                    XCTAssertGreaterThanOrEqual(count, fewest, "\(name): too few frames show the motion")
                }
            }
            ticker.orderOut(nil)
            behind.orderOut(nil)
        }
        try await stream.stopCapture()
    }

    /// The frames from the first one unlike the screen before the command.
    private static func changed(_ shots: [Shot], from first: CGImage, in panel: CGRect) throws -> [Shot] {
        let before = try XCTUnwrap(first.cropping(to: panel))
        return Array(try shots.drop {
            OffscreenRender.difference(before, try XCTUnwrap($0.image.cropping(to: panel)), channel: 2) <= 0.001
        })
    }

    /// When the frames were shown that have the panel on its way: unlike before the command and unlike
    /// where it settled (by a finer measure when what moves is `faint`); no later than the motion
    /// `lasts` after the first change.
    private static func moving(
        _ shots: [Shot], from first: CGImage, in panel: CGRect, lasts: TimeInterval, faint: Bool
    ) throws -> [Int] {
        guard let last = shots.last else { return [] }
        let before = try XCTUnwrap(first.cropping(to: panel)), settled = try XCTUnwrap(last.image.cropping(to: panel))
        var from: Int?, found: [Int] = []
        for shot in shots {
            if let from, Double(shot.ms - from) > lasts * 1000 { break }
            let image = try XCTUnwrap(shot.image.cropping(to: panel))
            guard OffscreenRender.difference(before, image) > 0.001 else { continue }
            from = from ?? shot.ms
            let channel = faint ? 2 : OffscreenRender.channelTolerance
            if OffscreenRender.difference(settled, image, channel: channel) > 0.001 { found.append(shot.ms) }
        }
        return found
    }

    /// When the frames were shown that differ from where the panel settled after one that already had
    /// it settled: the motion's end flashed before the motion.
    private static func goingBack(_ shots: [Shot], in panel: CGRect, faint: Bool) throws -> [Int] {
        guard let last = shots.last else { return [] }
        let settled = try XCTUnwrap(last.image.cropping(to: panel))
        let channel = faint ? 2 : OffscreenRender.channelTolerance
        var seen = false, found: [Int] = []
        for shot in shots {
            let there = OffscreenRender.difference(
                settled, try XCTUnwrap(shot.image.cropping(to: panel)), channel: channel) <= 0.001
            if seen, !there { found.append(shot.ms) }
            seen = seen || there
        }
        return found
    }

    /// When the frames of a hop were shown that have the panel part-way in: unlike the
    /// `empty` screen and unlike where it settled.
    private static func arriving(_ half: [Shot], empty: CGImage, in panel: CGRect) throws -> [Int] {
        guard let last = half.last else { return [] }
        let empty = try XCTUnwrap(empty.cropping(to: panel)), settled = try XCTUnwrap(last.image.cropping(to: panel))
        return try half.filter {
            let image = try XCTUnwrap($0.image.cropping(to: panel))
            return OffscreenRender.difference(settled, image, channel: 2) > 0.001
                && OffscreenRender.difference(empty, image, channel: 2) > 0.001
        }.map(\.ms)
    }

    /// Writes a take's frames and their sheet, the screen before the command first.
    private static func keep(_ shots: [Shot], after first: CGImage, of name: String, take: Int, in out: URL) throws {
        for s in shots {
            let file = String(format: "%@-take%d-%03d.png", name, take, s.ms)
            try OffscreenRender.png(s.image).write(to: out.appendingPathComponent(file))
        }
        let sheet = try Self.sheet([("before the command, which the times count from", first)] + shots.map { ("\($0.ms) ms", $0.image) })
        try OffscreenRender.png(sheet).write(to: out.appendingPathComponent("sheet-\(name)-take\(take).png"))
    }

    /// The frames side by side, five to a row, each under its time.
    private static func sheet(_ frames: [(label: String, image: CGImage)]) throws -> CGImage {
        let columns = 5, label = 24, gap = 8
        let (w, h) = (frames[0].image.width, frames[0].image.height)
        let rows = (frames.count + columns - 1) / columns
        let size = CGSize(width: columns * (w + gap), height: rows * (h + label + gap))
        let context = try XCTUnwrap(CGContext(
            data: nil, width: Int(size.width), height: Int(size.height), bitsPerComponent: 8, bytesPerRow: 0,
            space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue))
        context.setFillColor(CGColor(gray: 0.5, alpha: 1))
        context.fill(CGRect(origin: .zero, size: size))
        NSGraphicsContext.saveGraphicsState()
        defer { NSGraphicsContext.restoreGraphicsState() }
        NSGraphicsContext.current = NSGraphicsContext(cgContext: context, flipped: false)
        for (i, f) in frames.enumerated() {
            let x = (i % columns) * (w + gap), top = Int(size.height) - (i / columns) * (h + label + gap)
            (f.label as NSString).draw(
                at: NSPoint(x: x + 4, y: top - label + 4),
                withAttributes: [.font: NSFont.systemFont(ofSize: 14), .foregroundColor: NSColor.white])
            context.draw(f.image, in: CGRect(x: x, y: top - label - h, width: w, height: h))
        }
        return try XCTUnwrap(context.makeImage())
    }
}
#endif
