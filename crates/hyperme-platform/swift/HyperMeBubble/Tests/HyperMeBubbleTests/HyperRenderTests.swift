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
        Case(name: "dictating", reduceMotion: false) {
            $0.setMode(.listening, animated: false)
            $0.setLevel(0.6)
        },
        // Reduce motion: the same states arrive by a fade and hold still poses.
        Case(name: "reduce-working", reduceMotion: true) { $0.setMode(.working, animated: true) },
        Case(name: "reduce-done", reduceMotion: true) { $0.setMode(.done, animated: true) },
        Case(name: "reduce-panel-upleft", reduceMotion: true) {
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

    /// Drawn at 2x, as on a Retina screen.
    private static let scale: CGFloat = 2

    /// Renders Hyper at `size` points in a state over a backdrop, with every animation removed
    /// first, so the image is the pose the state settles in.
    private func render(_ c: Case, size: CGFloat, on backdrop: Backdrop) throws -> CGImage {
        let device = try XCTUnwrap(MTLCreateSystemDefaultDevice(), "no Metal device")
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
        // The renderer draws in pixels: the root scales the points up.
        let host = CALayer()
        host.frame = CGRect(x: 0, y: 0, width: px, height: px)
        root.position = CGPoint(x: CGFloat(px) / 2, y: CGFloat(px) / 2)
        root.transform = CATransform3DMakeScale(Self.scale, Self.scale, 1)
        host.addSublayer(root)
        ([host, root] + hyper.allSublayers()).forEach { $0.contentsScale = Self.scale }

        let descriptor = MTLTextureDescriptor.texture2DDescriptor(
            pixelFormat: .rgba8Unorm, width: px, height: px, mipmapped: false)
        descriptor.usage = [.renderTarget, .shaderRead]
        descriptor.storageMode = .shared
        let texture = try XCTUnwrap(device.makeTexture(descriptor: descriptor))
        let queue = try XCTUnwrap(device.makeCommandQueue())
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

    /// The share of pixels where any channel differs by more than `channel` (out of 255).
    private func difference(_ a: CGImage, _ b: CGImage, channel: Int = 24) -> Double {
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
    /// reference image, with no more than 1.5% of pixels off by more than 24 levels (GPUs blend
    /// gradients and shadows slightly differently).
    func testEachStateMatchesItsReference() throws {
        let env = ProcessInfo.processInfo.environment
        let record = env["HYPER_RECORD"] == "1"
        let out = env["HYPER_RENDER_OUT"].flatMap { $0.isEmpty ? nil : URL(fileURLWithPath: $0) }
        if record {
            try FileManager.default.createDirectory(at: Self.referenceFolder, withIntermediateDirectories: true)
        }
        if let out { try FileManager.default.createDirectory(at: out, withIntermediateDirectories: true) }
        for c in Self.cases {
            for size in [CGFloat(72), 96] {
                for backdrop in Backdrop.allCases {
                    let name = "hyper-\(c.name)-\(Int(size))-\(backdrop.rawValue).png"
                    let image = try render(c, size: size, on: backdrop)
                    if let out { try png(image).write(to: out.appendingPathComponent(name)) }
                    let file = Self.referenceFolder.appendingPathComponent(name)
                    if record {
                        try png(image).write(to: file)
                        continue
                    }
                    let reference = try XCTUnwrap(
                        NSImage(contentsOf: file)?.cgImage(forProposedRect: nil, context: nil, hints: nil),
                        "missing reference \(name): record with HYPER_RECORD=1")
                    let off = difference(image, reference)
                    XCTAssertLessThanOrEqual(off, 0.015, "\(name): \(Int(off * 1000) / 10)% of pixels differ")
                }
            }
        }
    }

    /// AC-20: the comparison catches a real change of look (here, the error pose against rest).
    func testTheComparisonSeesADifferentPose() throws {
        let rest = try render(Self.cases[0], size: 96, on: .dark)
        let error = try render(Self.cases[3], size: 96, on: .dark)
        XCTAssertGreaterThan(difference(rest, error), 0.015)
        XCTAssertEqual(difference(rest, try render(Self.cases[0], size: 96, on: .dark)), 0)
    }
}
