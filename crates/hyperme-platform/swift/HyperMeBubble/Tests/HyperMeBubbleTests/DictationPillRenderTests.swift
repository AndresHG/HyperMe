// Spec 1364, AC-1: the black pill's drawing in each state, at the widths Rust gives it, on a light
// and a dark desktop, against reference images (OffscreenRender.swift, as BubbleRenderTests).
import AppKit
import XCTest

@testable import HyperMeBubble

@MainActor
final class DictationPillRenderTests: XCTestCase {
    private struct Case {
        var name: String
        var width: CGFloat
        var handsFree = false
        var left: UInt8 = 0
        var hovered: HyperButton?
    }
    private static let cases = [
        Case(name: "held", width: 120),
        Case(name: "held-beside", width: 96),
        Case(name: "hands-free", width: 140, handsFree: true),
        Case(name: "hands-free-beside", width: 96, handsFree: true),
        Case(name: "hover-cancel", width: 140, handsFree: true, hovered: .cancel),
        Case(name: "hover-finish", width: 140, handsFree: true, hovered: .finish),
        Case(name: "countdown", width: 120, left: 9),
        Case(name: "countdown-beside", width: 96, left: 9),
        Case(name: "countdown-hands-free", width: 140, handsFree: true, left: 10),
        Case(name: "countdown-hands-free-beside", width: 96, handsFree: true, left: 10),
    ]

    /// A voice long enough to have reached the outer bars.
    private static let voice: [CGFloat] = [0.3, 0.5, 0.8, 0.6, 0.9, 0.7].flatMap { [$0, $0] }

    private func render(_ c: Case, on backdrop: Backdrop) throws -> CGImage {
        let pill = PillLayer()
        pill.draw(size: CGSize(width: c.width, height: 32), handsFree: c.handsFree)
        Self.voice.forEach(pill.setLevel)
        pill.setCountdown(c.left)
        pill.setHovered(c.hovered)
        pill.opacity = 1
        layerTree(pill).forEach { $0.contentsScale = OffscreenRender.scale }
        // The render is a square that frames its layer whole: the pill sits in the middle of one.
        let square = CALayer()
        pill.position = CGPoint(x: 80, y: 80)
        square.addSublayer(pill)
        return try OffscreenRender.render(square, size: 160, on: backdrop)
    }

    func testEachStateMatchesItsReference() throws {
        for c in Self.cases {
            for backdrop in Backdrop.allCases {
                let name = "pill-\(c.name)-\(backdrop.rawValue).png"
                let image = try render(c, on: backdrop)
                try OffscreenRender.writeOut(image, name)
                if OffscreenRender.record {
                    try OffscreenRender.write(image, reference: name)
                    continue
                }
                let off = OffscreenRender.difference(image, try OffscreenRender.reference(name))
                OffscreenRender.compared(name, with: name, difference: off)
                XCTAssertLessThanOrEqual(off, OffscreenRender.pixelTolerance, "\(name): \(off * 100)% of pixels differ")
            }
        }
    }

    /// #1435 AC-2: the visor on its way, over Hyper as he is then: each part put where its move has it
    /// at that number, the same picture every time. Opening he stands; going back he works.
    func testTheVisorsFrames() throws {
        for (way, pose, mode) in [("in", HyperPose.base, HyperMode.still), ("back", .working, .working)] {
            for open in [CGFloat(0.1), 0.35, 0.7] {
                for backdrop in Backdrop.allCases {
                    let name = "pill-visor-\(way)-\(Int(open * 100))-\(backdrop.rawValue).png"
                    let image = try visor(open, pose, mode, on: backdrop)
                    try OffscreenRender.writeOut(image, name)
                    if OffscreenRender.record {
                        try OffscreenRender.write(image, reference: name)
                        continue
                    }
                    let off = OffscreenRender.difference(image, try OffscreenRender.reference(name))
                    OffscreenRender.compared(name, with: name, difference: off)
                    XCTAssertLessThanOrEqual(off, OffscreenRender.pixelTolerance, "\(name): \(off * 100)% of pixels differ")
                }
            }
        }
    }

    /// #1435 AC-4: hands-free on its way, against the right edge of the screen, where the left end
    /// travels furthest: the dot stays inside the capsule.
    func testTheHandsFreeFrames() throws {
        for open in [CGFloat(0.1), 0.6] {
            for backdrop in Backdrop.allCases {
                let name = "pill-visor-free-\(Int(open * 100))-\(backdrop.rawValue).png"
                let pill = PillLayer()
                pill.draw(size: CGSize(width: 140, height: 32), handsFree: true)
                Self.voice.forEach(pill.setLevel)
                for move in pill.freeMoves(before: 120, slide: 10) { put(move, at: open) }
                pill.opacity = 1
                layerTree(pill).forEach { $0.contentsScale = OffscreenRender.scale }
                pill.position = CGPoint(x: 80, y: 80)
                let square = CALayer()
                square.addSublayer(pill)
                let image = try OffscreenRender.render(square, size: 160, on: backdrop)
                try OffscreenRender.writeOut(image, name)
                if OffscreenRender.record {
                    try OffscreenRender.write(image, reference: name)
                    continue
                }
                let off = OffscreenRender.difference(image, try OffscreenRender.reference(name))
                OffscreenRender.compared(name, with: name, difference: off)
                XCTAssertLessThanOrEqual(off, OffscreenRender.pixelTolerance, "\(name): \(off * 100)% of pixels differ")
            }
        }
    }

    private func visor(_ open: CGFloat, _ pose: HyperPose, _ mode: HyperMode, on backdrop: Backdrop) throws -> CGImage {
        let hyper = HyperLayer(size: 96)
        hyper.reduceMotion = { true }
        hyper.setMode(mode, animated: false)
        hyper.allSublayers().forEach { $0.removeAllAnimations() }
        hyper.frame = CGRect(x: 32, y: 32, width: 96, height: 96)
        hyper.opacity = Float(hyperShows(open))
        let pill = PillLayer()
        pill.draw(size: CGSize(width: 120, height: 32), handsFree: false)
        Self.voice.forEach(pill.setLevel)
        var spot = VisorSpot(pose)
        spot.centre.x += 12
        spot.centre.y -= 32
        for move in pill.visorMoves(spot) { put(move, at: open) }
        pill.opacity = Float(part(open, 0, 0.2))
        layerTree(pill).forEach { $0.contentsScale = OffscreenRender.scale }
        let square = CALayer()
        square.addSublayer(hyper)
        pill.position = CGPoint(x: 80, y: 80)
        square.addSublayer(pill)
        return try OffscreenRender.render(square, size: 160, on: backdrop)
    }

    /// What the change's animation shows at `open`, set on the layer itself.
    private func put(_ move: VisorMove, at open: CGFloat) {
        let (layer, path, now) = (move.layer, move.keyPath, move.value(open))
        guard move.additive else { return layer.setValue(now, forKeyPath: path) }
        switch now {
        case let more as CGPoint:
            layer.position = CGPoint(x: layer.position.x + more.x, y: layer.position.y + more.y)
        case let more as CGSize:
            layer.bounds.size = CGSize(
                width: layer.bounds.width + more.width, height: layer.bounds.height + more.height)
        case let more as CGFloat:
            layer.setValue(more + (layer.value(forKeyPath: path) as? CGFloat ?? 0), forKeyPath: path)
        default: XCTFail("\(path) is not added to")
        }
    }

    /// R-2, R-3, R-7: eleven bars at full width; seven held and five hands-free beside a window; the
    /// digits in their place.
    func testTheBarsFitTheWidth() {
        for (width, handsFree, count) in [(120, false, 11), (140, true, 11), (96, false, 7), (96, true, 5)] {
            let pill = PillLayer()
            pill.draw(size: CGSize(width: width, height: 32), handsFree: handsFree)
            pill.setLevel(1)
            let shown = pill.bars.filter { !$0.isHidden }
            XCTAssertEqual(shown.count, count)
            let edge: CGFloat = handsFree ? 28 : 22
            XCTAssertGreaterThanOrEqual(shown.map { pill.convert($0.bounds, from: $0).minX }.min() ?? 0, edge + 6)
            XCTAssertLessThanOrEqual(shown.map { pill.convert($0.bounds, from: $0).maxX }.max() ?? 0, CGFloat(width) - edge - 6)
            pill.setCountdown(9)
            XCTAssertTrue(pill.bars.allSatisfy(\.isHidden))
            pill.setCountdown(0)
            XCTAssertEqual(pill.bars.filter { !$0.isHidden }.count, count)
        }
    }
}
