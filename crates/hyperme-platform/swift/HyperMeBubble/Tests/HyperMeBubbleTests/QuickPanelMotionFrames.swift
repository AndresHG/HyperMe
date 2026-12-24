// Issue 1243, for the design pass: the quick panel's open, close and tab switch as the screen shows
// them, the window's shadow included. macOS draws the shadow and the panel's material on the real
// screen only, so the offscreen renders (QuickPanelRenderTests) cannot show either.
//
// Compiled only with `HYPERME_SWIFT_MOTION_FRAMES=1`, which the "Approve images" workflow sets
// (`-f which=motions`), and run only on a GitHub-hosted Mac: it opens windows on the screen and
// records it. It judges no look. It is red when the recording cannot show a motion: too few frames,
// or no panel in them.
//
// Written to HYPER_FRAMES_OUT: every frame, `<backdrop>-<motion>-<ms since the command>.png`, and a
// sheet of them for each motion, `sheet-<backdrop>-<motion>.png`.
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

/// Keeps each new frame of the stream; its callbacks come on the stream's own queue.
private final class ScreenRecorder: NSObject, SCStreamOutput, SCStreamDelegate, @unchecked Sendable {
    private let lock = NSLock()
    private var frames: [ScreenFrame] = []
    private var error: Error?

    /// The frames since the last call, and why the stream stopped by itself, if it did.
    func take() -> (frames: [ScreenFrame], error: Error?) {
        lock.withLock {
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
        lock.withLock { frames.append(ScreenFrame(time: time, image: image)) }
    }
}

@MainActor
final class QuickPanelMotionFrames: XCTestCase {
    private static let panelSize = CGSize(width: 420, height: 520)
    /// Room around the panel and Hyper, wider than the shadow.
    private static let margin: CGFloat = 60
    /// How long each motion is recorded, from its command: the motion, and the shadow's return.
    private static let recorded: TimeInterval = 0.5
    /// Under this many new frames while a motion runs, the pictures cannot show it.
    private static let fewest = 5
    /// The runner's display skips frames at times (docs/results/2026-12-21-pill-setframe-spike.md,
    /// 33 to 48 ms), so each motion is recorded this many times and the take with the most frames
    /// is kept. Every take's count is printed.
    private static let takes = 4

    /// One recording of a motion: the last frame before it, and those since its command.
    private struct Take {
        let before: ScreenFrame?
        let shown: [(ms: Int, image: CGImage)]
        /// How many came while the motion ran.
        let during: Int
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

        _ = NSApplication.shared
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

        // The screen as last recorded: a still screen sends no frame.
        var seen: ScreenFrame?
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
                var best: [String: Take] = [:]
                for n in 1...Self.takes {
                    for motion in motions {
                        // At rest, and the frames of what came before are done with.
                        try await Task.sleep(for: .seconds(0.5))
                        let before = recorder.take().frames.last ?? seen
                        let start = CACurrentMediaTime()
                        c.apply(motion.command)
                        c.panel?.panelView.rowList.reduceMotion = { reduced }
                        try await Task.sleep(for: .seconds(Self.recorded))
                        let (frames, error) = recorder.take()
                        XCTAssertNil(error, "the stream stopped")
                        seen = frames.last ?? before
                        let shown = frames.map { (ms: Int((($0.time - start) * 1000).rounded()), image: $0.image) }
                            .filter { $0.ms >= 0 }
                        let during = shown.filter { Double($0.ms) <= motion.lasts * 1000 }.count
                        let name = "\(backdrop.rawValue)-\(motion.name)\(reduced ? "-reduced" : "")"
                        print("motion-frames: \(name) take \(n): \(during) in its \(Int(motion.lasts * 1000)) ms, at \(shown.map(\.ms))")
                        if during > best[name]?.during ?? -1 {
                            best[name] = Take(before: before, shown: shown, during: during)
                        }
                    }
                }
                for (name, take) in best { try keep(take, of: name, in: out) }
            }
            behind.orderOut(nil)
        }
        try await stream.stopCapture()
    }

    /// Writes a take's frames and their sheet, the last frame before the motion first, and checks
    /// that they can show it.
    private func keep(_ take: Take, of name: String, in out: URL) throws {
        for f in take.shown {
            let file = String(format: "%@-%03d.png", name, f.ms)
            try OffscreenRender.png(f.image).write(to: out.appendingPathComponent(file))
        }
        XCTAssertGreaterThanOrEqual(take.during, Self.fewest, "\(name): too few frames to show the motion")
        // The other motions are still kept.
        guard let last = take.shown.last else { return XCTFail("\(name): no frame at all") }
        let first = take.before?.image ?? take.shown[0].image
        XCTAssertGreaterThan(
            OffscreenRender.difference(first, last.image), 0.01, "\(name): the screen looks the same before and after it")
        let sheet = try Self.sheet([("before", first)] + take.shown.map { ("\($0.ms) ms", $0.image) })
        try OffscreenRender.png(sheet).write(to: out.appendingPathComponent("sheet-\(name).png"))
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
