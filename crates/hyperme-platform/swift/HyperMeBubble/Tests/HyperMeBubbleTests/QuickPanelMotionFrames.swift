// Issue 1243, for the design pass: the quick panel's open, close and tab switch as the screen shows
// them, the window's shadow included. macOS draws the shadow and the panel's material on the real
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
    private var recording = false
    private var error: Error?

    /// Starts a take; the screen as it was last recorded.
    func start() -> ScreenFrame? {
        lock.withLock {
            let last = frames.last
            frames = []
            recording = true
            return last
        }
    }

    /// Ends the take: its frames, and why the stream stopped by itself, if it did.
    func stop() -> (frames: [ScreenFrame], error: Error?) {
        lock.withLock {
            let taken = frames
            frames = Array(taken.suffix(1))
            recording = false
            return (taken, error)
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
            if !recording { frames = [] }
            frames.append(ScreenFrame(time: time, image: image))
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
    /// 0693d8f), so a motion of 140 ms may show in 4 or 5. Each is recorded this many times.
    private static let takes = 4
    /// Under this many frames with the panel on its way, a motion's takes together, they cannot
    /// show it.
    private static let fewest = 8
    /// The same for the tab switch with Reduce motion, whose 100 ms fade is over sooner.
    private static let fewestFaint = 6

    /// A frame of a take, and how long after the command it was shown.
    private struct Shot {
        let ms: Int
        let image: CGImage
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
        let stream = SCStream(
            filter: SCContentFilter(display: display, excludingWindows: []), configuration: config, delegate: recorder)
        try stream.addStreamOutput(recorder, type: .screen, sampleHandlerQueue: DispatchQueue(label: "frames"))
        try await stream.startCapture()

        // The panel's own pixels, at the top left of the recording. Hyper, which moves by itself, is
        // outside them.
        let scale = screen.backingScaleFactor
        let panelPixels = CGRect(
            x: Self.margin * scale, y: Self.margin * scale,
            width: Self.panelSize.width * scale, height: Self.panelSize.height * scale)
        for backdrop in Backdrop.allCases {
            let behind = NSWindow(contentRect: region, styleMask: .borderless, backing: .buffered, defer: false)
            behind.isReleasedWhenClosed = false
            behind.backgroundColor = NSColor(cgColor: backdrop.color)
            _ = kept(behind)
            behind.orderFrontRegardless()
            for reduced in [false, true] {
                let c = kept(QuickPanelController(emit: { _, _ in }, geometry: nil, bubble: { bubble }))
                c.takeKey = { _ in }
                c.reduceMotion = { reduced }
                let todo = try Self.model("v1-todo.json"), chat = try Self.model("v1-chat.json")
                let opened = PanelCommand.open(model: todo, frame: frame, side: 1, parented: true)
                let motions: [(name: String, lasts: TimeInterval, command: PanelCommand)] = [
                    ("open", reduced ? QuickPanelShow.reduced : QuickPanelShow.open, opened),
                    ("tab", reduced ? QuickPanelMotion.reducedFade : Tokens.Motion.base, .update(chat)),
                    ("close", reduced ? QuickPanelShow.reduced : QuickPanelShow.close, .close(cause: 0)),
                ]
                var moving: [String: Int] = [:]
                for n in 1...Self.takes {
                    for motion in motions {
                        // At rest.
                        try await Task.sleep(for: .seconds(0.5))
                        let before = recorder.start()
                        let start = CACurrentMediaTime()
                        c.apply(motion.command)
                        c.panel?.panelView.rowList.reduceMotion = { reduced }
                        try await Task.sleep(for: .seconds(Self.recorded))
                        let (frames, error) = recorder.stop()
                        XCTAssertNil(error, "the stream stopped")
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
                        let onItsWay = try Self.moving(
                            shots, from: first, in: panelPixels, lasts: motion.lasts,
                            faint: reduced && motion.name == "tab")
                        moving[name, default: 0] += onItsWay.count
                        print("motion-frames: \(name) take \(n): \(Int(motion.lasts * 1000)) ms long, on its way at \(onItsWay), all frames at \(shots.map(\.ms))")
                        try Self.keep(shots, after: first, of: name, take: n, in: out)
                    }
                }
                for (name, count) in moving {
                    let fewest = name.hasSuffix("tab-reduced") ? Self.fewestFaint : Self.fewest
                    XCTAssertGreaterThanOrEqual(count, fewest, "\(name): too few frames show the motion")
                }
            }
            behind.orderOut(nil)
        }
        try await stream.stopCapture()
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
