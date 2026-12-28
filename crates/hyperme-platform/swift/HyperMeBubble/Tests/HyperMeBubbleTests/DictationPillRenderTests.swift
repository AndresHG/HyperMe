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

    private func render(_ c: Case, on backdrop: Backdrop) throws -> CGImage {
        let pill = PillLayer()
        pill.draw(size: CGSize(width: c.width, height: 32), handsFree: c.handsFree)
        [0.3, 0.5, 0.8, 0.6, 0.9, 0.7].forEach(pill.setLevel)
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
            XCTAssertGreaterThanOrEqual(shown.map(\.frame.minX).min() ?? 0, edge + 6)
            XCTAssertLessThanOrEqual(shown.map(\.frame.maxX).max() ?? 0, CGFloat(width) - edge - 6)
            pill.setCountdown(9)
            XCTAssertTrue(pill.bars.allSatisfy(\.isHidden))
            pill.setCountdown(0)
            XCTAssertEqual(pill.bars.filter { !$0.isHidden }.count, count)
        }
    }
}
