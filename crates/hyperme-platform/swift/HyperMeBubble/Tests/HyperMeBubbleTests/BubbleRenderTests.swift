// Spec 391, AC-20, R-46, R-51: the bubble's drawing (Hyper, with its mark for what waits) rendered
// offscreen in each state at the 96 pt cell (D-15), on a light and a dark desktop, against reference
// images (OffscreenRender.swift). The state is reached through the bubble's own commands, so these
// render what the bubble draws, not Hyper on its own. To write the references again after a
// deliberate change of look:
//   HYPER_RECORD=1 swift test --filter BubbleRenderTests
import AppKit
import QuartzCore
import XCTest

@testable import HyperMeBubble

@MainActor
final class BubbleRenderTests: XCTestCase {
    private static let cases: [(name: String, commands: [BubbleCommand])] = [
        ("rest", []),
        ("listening", [.activity(.listening), .level(0.6)]),
        ("working", [.activity(.listening), .activity(.working)]),
        ("done", [.activity(.working), .activity(.done)]),
        ("error", [.activity(.working), .activity(.error)]),
        // The sheet's side from Rust (R-54): up and to the left, and below, so both families of
        // pose (the hand raised, the hand lowered) are covered.
        ("sheet-open", [.sheetOpen(true, side: 1)]),
        ("sheet-below", [.sheetOpen(true, side: 5)]),
        // D-16: the mark for what waits (a task), as Rust sends it: the kind, then the ring.
        ("waiting", [.waitingKind(.task), .ring(on: true, breathe: true)]),
    ]

    /// The bubble shown off every screen, the commands applied, then every animation removed so
    /// the image is the pose the state settles in.
    private func render(_ commands: [BubbleCommand], on backdrop: Backdrop) throws -> CGImage {
        _ = NSApplication.shared
        let controller = BubbleController(emit: { _ in })
        controller.view.reduceMotion = { false }
        controller.apply(.place(x: -20_000, y: -20_000, glideMs: 0))
        controller.apply(.show(true))
        commands.forEach(controller.apply)
        let drawing = controller.view.drawing
        controller.view.applyBackingScale(OffscreenRender.scale)
        controller.view.hyper.allSublayers().forEach { $0.removeAllAnimations() }
        drawing.removeAllAnimations()
        let image = try OffscreenRender.render(drawing, size: cell, on: backdrop)
        controller.apply(.show(false))
        return image
    }

    /// AC-20, R-46, R-51: each state of the bubble matches its reference within the tolerance.
    func testEachBubbleStateMatchesItsReference() throws {
        var worst = (0.0, "")
        defer { print("Bubble renders: largest difference \(worst.0 * 100)% of pixels (\(worst.1))") }
        for c in Self.cases {
            for backdrop in Backdrop.allCases {
                let name = "bubble-\(c.name)-\(Int(cell))-\(backdrop.rawValue).png"
                let image = try render(c.commands, on: backdrop)
                try OffscreenRender.writeOut(image, name)
                if OffscreenRender.record {
                    try OffscreenRender.write(image, reference: name)
                    continue
                }
                let off = OffscreenRender.difference(image, try OffscreenRender.reference(name))
                if off > worst.0 { worst = (off, name) }
                XCTAssertLessThanOrEqual(off, OffscreenRender.pixelTolerance, "\(name): \(off * 100)% of pixels differ")
            }
        }
    }

    /// AC-20: the states the bubble shows look different from each other.
    func testTheStatesLookDifferent() throws {
        let images = try Self.cases.map { try render($0.commands, on: .dark) }
        for i in images.indices {
            for j in images.indices where j > i {
                XCTAssertGreaterThan(
                    OffscreenRender.difference(images[i], images[j]), OffscreenRender.pixelTolerance,
                    "\(Self.cases[i].name) and \(Self.cases[j].name)")
            }
        }
    }
}
