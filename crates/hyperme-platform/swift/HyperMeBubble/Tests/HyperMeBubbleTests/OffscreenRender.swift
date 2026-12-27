// Offscreen renders for the reference-image tests (spec 391, AC-20): Hyper on its own
// (HyperRenderTests) and the bubble's drawing (BubbleRenderTests). The renders go through
// CARenderer on a Metal texture, the same compositor path the screen uses: CALayer.render(in:)
// would flatten the face's perspective.
//
// References live in Tests/HyperReferences (outside the test target, so SwiftPM does not bundle
// them). `HYPER_RECORD=1` writes them again after a deliberate change of look, on the CI runner
// only (the "Approve images" workflow, spec 671 R-25);
// `HYPER_RENDER_OUT=/some/folder` also writes every render there for a person to look at.
import AppKit
import Metal
import QuartzCore
import XCTest

enum Backdrop: String, CaseIterable {
    case light, dark
    var color: CGColor {
        self == .light
            ? CGColor(srgbRed: 0.93, green: 0.93, blue: 0.95, alpha: 1)
            : CGColor(srgbRed: 0.12, green: 0.12, blue: 0.14, alpha: 1)
    }
}

@MainActor
enum OffscreenRender {
    static let referenceFolder = URL(fileURLWithPath: #filePath)
        .deletingLastPathComponent().deletingLastPathComponent().appendingPathComponent("HyperReferences")

    static var record: Bool { ProcessInfo.processInfo.environment["HYPER_RECORD"] == "1" }
    static var out: URL? {
        ProcessInfo.processInfo.environment["HYPER_RENDER_OUT"].flatMap {
            $0.isEmpty ? nil : URL(fileURLWithPath: $0)
        }
    }

    /// One Metal device and queue for every render.
    private static let device = MTLCreateSystemDefaultDevice()
    private static let queue = device?.makeCommandQueue()

    /// Drawn at 2x, as on a Retina screen.
    static let scale: CGFloat = 2

    /// Pixels may differ by up to this many levels in a channel (GPUs blend gradients and
    /// shadows slightly differently) ...
    static let channelTolerance = 16
    /// ... and no more than this share of pixels may differ by more. See
    /// `HyperRenderTests.testFaceChangesAreSeen` for why: the smallest face change under test is
    /// several times larger.
    static let pixelTolerance = 0.001

    /// Renders `layer`, framed at `size` points from the corner, over a backdrop. The caller has
    /// put the layer in its state and removed its animations; the layer is taken out of its
    /// superlayer for the render and left in the render's tree.
    static func render(_ layer: CALayer, size: CGFloat, on backdrop: Backdrop) throws -> CGImage {
        let device = try XCTUnwrap(device, "no Metal device")
        let px = Int(size * scale)
        let root = CALayer()
        root.frame = CGRect(x: 0, y: 0, width: size, height: size)
        root.backgroundColor = backdrop.color
        root.isGeometryFlipped = true
        layer.removeFromSuperlayer()
        layer.frame = root.bounds
        root.addSublayer(layer)
        // The renderer draws in pixels: the root scales the points up.
        let host = CALayer()
        host.frame = CGRect(x: 0, y: 0, width: px, height: px)
        root.position = CGPoint(x: CGFloat(px) / 2, y: CGFloat(px) / 2)
        root.transform = CATransform3DMakeScale(scale, scale, 1)
        host.addSublayer(root)
        [host, root].forEach { $0.contentsScale = scale }

        let descriptor = MTLTextureDescriptor.texture2DDescriptor(
            pixelFormat: .rgba8Unorm, width: px, height: px, mipmapped: false)
        descriptor.usage = [.renderTarget, .shaderRead]
        descriptor.storageMode = .shared
        let texture = try XCTUnwrap(device.makeTexture(descriptor: descriptor))
        let queue = try XCTUnwrap(queue)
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

    static func png(_ image: CGImage) -> Data {
        NSBitmapImageRep(cgImage: image).representation(using: .png, properties: [:])!
    }

    static func pixels(_ image: CGImage) -> [UInt8] {
        let space = CGColorSpace(name: CGColorSpace.sRGB)!
        var data = [UInt8](repeating: 0, count: image.width * image.height * 4)
        let context = CGContext(
            data: &data, width: image.width, height: image.height, bitsPerComponent: 8,
            bytesPerRow: image.width * 4, space: space, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
        context.draw(image, in: CGRect(x: 0, y: 0, width: image.width, height: image.height))
        return data
    }

    /// The share of pixels where any channel differs by more than `channel` (out of 255).
    static func difference(_ a: CGImage, _ b: CGImage, channel: Int = channelTolerance) -> Double {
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

    /// One line per render compared, its name, the reference file it was compared with and the
    /// measured difference (`difference`, a share of pixels), for scripts/look-renders.sh (spec 671,
    /// AC-24: XCTest reports methods, not renders) and for the sheet, which marks a render changed
    /// by this measure rather than by its bytes (CARenderer's bytes vary from run to run).
    static func compared(_ render: String, with reference: String, difference: Double) {
        print("look-render: \(render) \(reference) \(difference)")
        // At once, line by line: into a pipe the output leaves 16,384 bytes at a time, in the middle of a
        // line, where XCTest's own messages then come in, and look-renders.sh takes that render as not
        // made. `nil` is every stream: naming `stdout` is an error in Swift 6 with older SDKs.
        fflush(nil)
    }

    static func reference(_ name: String) throws -> CGImage {
        let file = referenceFolder.appendingPathComponent(name)
        return try XCTUnwrap(
            NSImage(contentsOf: file)?.cgImage(forProposedRect: nil, context: nil, hints: nil),
            "missing reference \(name): record with HYPER_RECORD=1")
    }

    static func write(_ image: CGImage, reference name: String) throws {
        try FileManager.default.createDirectory(at: referenceFolder, withIntermediateDirectories: true)
        try png(image).write(to: referenceFolder.appendingPathComponent(name))
    }

    static func writeOut(_ image: CGImage, _ name: String) throws {
        guard let out else { return }
        try FileManager.default.createDirectory(at: out, withIntermediateDirectories: true)
        try png(image).write(to: out.appendingPathComponent(name))
    }
}
