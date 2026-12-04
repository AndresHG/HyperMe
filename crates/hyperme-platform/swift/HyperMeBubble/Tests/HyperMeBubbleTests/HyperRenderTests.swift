// Spec 391, AC-20: Hyper rendered offscreen in each state, against reference images with a
// tolerance (R-46, R-51). The renders go through CARenderer on a Metal texture, the same compositor
// path the screen uses: CALayer.render(in:) would flatten the face's perspective. Looks under
// test are shapes, gradients, masks and shadows only, which this renders.
//
// References live in Tests/HyperReferences (outside the test target, so SwiftPM does not bundle
// them). To write them again after a deliberate change of look:
//   HYPER_RECORD=1 swift test --filter HyperRenderTests
// To also write every render, at both sizes on both backdrops, as PNG files for a person to look
// at (a folder outside the repository):
//   HYPER_RENDER_OUT=/some/folder swift test --filter HyperRenderTests
import AppKit
import Metal
import QuartzCore
import XCTest

@testable import HyperMeBubble

@MainActor
final class HyperRenderTests: XCTestCase {
    /// One state to render: how to put Hyper in it.
    private struct Case {
        let name: String
        let reduceMotion: Bool
        /// A Reduce motion case settles in the same still pose as this one: it is compared with
        /// that case's reference rather than keeping an identical copy.
        var sameAs: String? = nil
        let setUp: (HyperLayer) -> Void
    }

    private static let cases: [Case] = [
        Case(name: "rest", reduceMotion: false) { $0.setMode(.still, animated: false) },
        Case(name: "working", reduceMotion: false) { $0.setMode(.working, animated: false) },
        Case(name: "done", reduceMotion: false) { $0.setMode(.done, animated: false) },
        Case(name: "error", reduceMotion: false) { $0.setMode(.error, animated: false) },
        Case(name: "panel-upleft", reduceMotion: false) {
            $0.setMode(.alive, animated: false)
            $0.setPanel(.upLeft, animated: false)
        },
        Case(name: "panel-above", reduceMotion: false) {
            $0.setMode(.alive, animated: false)
            $0.setPanel(.above, animated: false)
        },
        Case(name: "panel-upright", reduceMotion: false) {
            $0.setMode(.alive, animated: false)
            $0.setPanel(.upRight, animated: false)
        },
        // Down and to the side, and straight down (owner, 4 December 2026, where the panel opens).
        Case(name: "panel-downleft", reduceMotion: false) {
            $0.setMode(.alive, animated: false)
            $0.setPanel(.downLeft, animated: false)
        },
        Case(name: "panel-downright", reduceMotion: false) {
            $0.setMode(.alive, animated: false)
            $0.setPanel(.downRight, animated: false)
        },
        Case(name: "panel-below", reduceMotion: false) {
            $0.setMode(.alive, animated: false)
            $0.setPanel(.below, animated: false)
        },
        Case(name: "dictating", reduceMotion: false) {
            $0.setMode(.listening, animated: false)
            $0.setLevel(0.6)
        },
        // Reduce motion: the same states arrive by a fade and hold still poses.
        Case(name: "reduce-working", reduceMotion: true, sameAs: "working") { $0.setMode(.working, animated: true) },
        Case(name: "reduce-done", reduceMotion: true, sameAs: "done") { $0.setMode(.done, animated: true) },
        Case(name: "reduce-panel-upleft", reduceMotion: true, sameAs: "panel-upleft") {
            $0.setMode(.alive, animated: true)
            $0.setPanel(.upLeft, animated: true)
        },
    ]

    private enum Backdrop: String, CaseIterable {
        case light, dark
        var color: CGColor {
            self == .light
                ? CGColor(srgbRed: 0.93, green: 0.93, blue: 0.95, alpha: 1)
                : CGColor(srgbRed: 0.12, green: 0.12, blue: 0.14, alpha: 1)
        }
    }

    private static let referenceFolder = URL(fileURLWithPath: #filePath)
        .deletingLastPathComponent().deletingLastPathComponent().appendingPathComponent("HyperReferences")

    /// One Metal device and queue for every render.
    private static let device = MTLCreateSystemDefaultDevice()
    private static let queue = device?.makeCommandQueue()

    /// Drawn at 2x, as on a Retina screen.
    private static let scale: CGFloat = 2

    /// Renders Hyper at `size` points in a state over a backdrop, with every animation removed
    /// first, so the image is the pose the state settles in.
    private func render(_ c: Case, size: CGFloat, on backdrop: Backdrop) throws -> CGImage {
        let device = try XCTUnwrap(Self.device, "no Metal device")
        let px = Int(size * Self.scale)
        let root = CALayer()
        root.frame = CGRect(x: 0, y: 0, width: size, height: size)
        root.backgroundColor = backdrop.color
        root.isGeometryFlipped = true
        let hyper = HyperLayer(size: size)
        hyper.reduceMotion = { c.reduceMotion }
        hyper.frame = root.bounds
        root.addSublayer(hyper)
        c.setUp(hyper)
        hyper.allSublayers().forEach { $0.removeAllAnimations() }
        hyper.setContentsScale(Self.scale)
        // The renderer draws in pixels: the root scales the points up.
        let host = CALayer()
        host.frame = CGRect(x: 0, y: 0, width: px, height: px)
        root.position = CGPoint(x: CGFloat(px) / 2, y: CGFloat(px) / 2)
        root.transform = CATransform3DMakeScale(Self.scale, Self.scale, 1)
        host.addSublayer(root)
        [host, root].forEach { $0.contentsScale = Self.scale }

        let descriptor = MTLTextureDescriptor.texture2DDescriptor(
            pixelFormat: .rgba8Unorm, width: px, height: px, mipmapped: false)
        descriptor.usage = [.renderTarget, .shaderRead]
        descriptor.storageMode = .shared
        let texture = try XCTUnwrap(device.makeTexture(descriptor: descriptor))
        let queue = try XCTUnwrap(Self.queue)
        let space = CGColorSpace(name: CGColorSpace.sRGB)!
        let renderer = CARenderer(
            mtlTexture: texture,
            options: [kCARendererColorSpace as String: space, kCARendererMetalCommandQueue as String: queue])
        renderer.layer = host
        renderer.bounds = host.bounds
        CATransaction.flush()
        renderer.beginFrame(atTime: CACurrentMediaTime(), timeStamp: nil)
        renderer.addUpdate(renderer.bounds)
        renderer.render()
        renderer.endFrame()
        // The renderer works on our queue: a buffer committed after it finishes after it.
        let done = try XCTUnwrap(queue.makeCommandBuffer())
        done.commit()
        done.waitUntilCompleted()

        let context = try XCTUnwrap(
            CGContext(
                data: nil, width: px, height: px, bitsPerComponent: 8, bytesPerRow: px * 4, space: space,
                bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue))
        texture.getBytes(
            context.data!, bytesPerRow: px * 4, from: MTLRegionMake2D(0, 0, px, px), mipmapLevel: 0)
        return try XCTUnwrap(context.makeImage())
    }

    private func png(_ image: CGImage) -> Data {
        NSBitmapImageRep(cgImage: image).representation(using: .png, properties: [:])!
    }

    private func pixels(_ image: CGImage) -> [UInt8] {
        let space = CGColorSpace(name: CGColorSpace.sRGB)!
        var data = [UInt8](repeating: 0, count: image.width * image.height * 4)
        let context = CGContext(
            data: &data, width: image.width, height: image.height, bitsPerComponent: 8,
            bytesPerRow: image.width * 4, space: space, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
        context.draw(image, in: CGRect(x: 0, y: 0, width: image.width, height: image.height))
        return data
    }

    /// Pixels may differ by up to this many levels in a channel (GPUs blend gradients and
    /// shadows slightly differently) ...
    private static let channelTolerance = 16
    /// ... and no more than this share of pixels may differ by more. See `testFaceChangesAreSeen`
    /// for why: the smallest face change under test is several times larger.
    private static let pixelTolerance = 0.001

    /// The share of pixels where any channel differs by more than `channel` (out of 255).
    private func difference(_ a: CGImage, _ b: CGImage, channel: Int = channelTolerance) -> Double {
        guard a.width == b.width, a.height == b.height else { return 1 }
        let pa = pixels(a), pb = pixels(b)
        var differing = 0
        for i in stride(from: 0, to: pa.count, by: 4) {
            for c in 0..<4 where abs(Int(pa[i + c]) - Int(pb[i + c])) > channel {
                differing += 1
                break
            }
        }
        return Double(differing) / Double(pa.count / 4)
    }

    /// AC-20, R-46, R-51: each state at 72 and 96 pt on a light and a dark desktop matches its
    /// reference image within the tolerance. The largest difference seen is printed, so CI's log
    /// shows how close its GPU comes.
    func testEachStateMatchesItsReference() throws {
        let env = ProcessInfo.processInfo.environment
        let record = env["HYPER_RECORD"] == "1"
        let out = env["HYPER_RENDER_OUT"].flatMap { $0.isEmpty ? nil : URL(fileURLWithPath: $0) }
        if record {
            try FileManager.default.createDirectory(at: Self.referenceFolder, withIntermediateDirectories: true)
        }
        if let out { try FileManager.default.createDirectory(at: out, withIntermediateDirectories: true) }
        var worst = (0.0, "")
        defer { print("Hyper renders: largest difference \(worst.0 * 100)% of pixels (\(worst.1))") }
        for c in Self.cases {
            for size in [CGFloat(72), 96] {
                for backdrop in Backdrop.allCases {
                    let name = "hyper-\(c.name)-\(Int(size))-\(backdrop.rawValue).png"
                    let image = try render(c, size: size, on: backdrop)
                    if let out { try png(image).write(to: out.appendingPathComponent(name)) }
                    let referenceName = "hyper-\(c.sameAs ?? c.name)-\(Int(size))-\(backdrop.rawValue).png"
                    let file = Self.referenceFolder.appendingPathComponent(referenceName)
                    if record, c.sameAs == nil {
                        try png(image).write(to: file)
                        continue
                    }
                    if record { continue }
                    let reference = try XCTUnwrap(
                        NSImage(contentsOf: file)?.cgImage(forProposedRect: nil, context: nil, hints: nil),
                        "missing reference \(name): record with HYPER_RECORD=1")
                    let off = difference(image, reference)
                    if off > worst.0 { worst = (off, name) }
                    XCTAssertLessThanOrEqual(
                        off, Self.pixelTolerance, "\(name) against \(referenceName): \(off * 100)% of pixels differ")
                }
            }
        }
    }

    /// AC-20: the comparison catches a real change of look (here, the error pose against rest).
    func testTheComparisonSeesADifferentPose() throws {
        let rest = try render(Self.cases[0], size: 96, on: .dark)
        let error = try render(Self.cases[3], size: 96, on: .dark)
        XCTAssertGreaterThan(difference(rest, error), Self.pixelTolerance)
        XCTAssertEqual(difference(rest, try render(Self.cases[0], size: 96, on: .dark)), 0)
    }

    /// AC-20, review of PR 469: changes that differ only in the face, as small as a smile swapped
    /// for a flat mouth or the catchlight-sized eyes closing a little, exceed the tolerance at
    /// the smaller size on both backdrops, by a clear margin.
    func testFaceChangesAreSeen() throws {
        let flatMouth = Case(name: "flat-mouth", reduceMotion: false) {
            $0.setMode(.still, animated: false)
            $0.smile.opacity = 0
            $0.flatMouth.opacity = 1
        }
        let narrowEyes = Case(name: "narrow-eyes", reduceMotion: false) {
            $0.setMode(.still, animated: false)
            $0.eyes.transform = CATransform3DMakeScale(1, 0.8, 1)
        }
        for backdrop in Backdrop.allCases {
            let rest = try render(Self.cases[0], size: 72, on: backdrop)
            for change in [flatMouth, narrowEyes] {
                let off = difference(rest, try render(change, size: 72, on: backdrop))
                print("Hyper renders: \(change.name) on \(backdrop) differs in \(off * 100)% of pixels")
                XCTAssertGreaterThan(off, Self.pixelTolerance * 2.5, "\(change.name) on \(backdrop)")
            }
        }
    }
}
