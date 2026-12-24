// Spec 391, AC-20, R-46, R-51: the bubble's drawing (Hyper, with its mark for what waits) rendered
// offscreen in each state at the 96 pt cell (D-15), on a light and a dark desktop, against reference
// images (OffscreenRender.swift). The state is reached through the bubble's own commands, so these
// render what the bubble draws, not Hyper on its own. Each render compared prints one line,
// `look-render: <render> <reference>`, which scripts/look-renders.sh holds against
// Tests/HyperReferences/renders.txt (spec 671, AC-24). The references are made on the CI runner,
// never on a developer's Mac (spec 671, R-25): the "Approve images" workflow runs
//   HYPER_RECORD=1 swift test --filter RenderTests
// and keeps the new files as an artifact for the pull request to commit.
import AppKit
import QuartzCore
import XCTest

@testable import HyperMeBubble

@MainActor
final class BubbleRenderTests: XCTestCase {
    private static let cases: [(name: String, commands: [BubbleCommand], pointer: HyperButton?)] = [
        ("rest", [], nil),
        ("listening", [.activity(.listening), .level(0.6)], nil),
        ("working", [.activity(.listening), .activity(.working)], nil),
        ("done", [.activity(.working), .activity(.done)], nil),
        ("error", [.activity(.working), .activity(.error)], nil),
        // The sheet's side from Rust (R-54): up and to the left, and below, so both families of
        // pose (the hand raised, the hand lowered) are covered.
        ("sheet-open", [.sheetOpen(true, side: 1)], nil),
        ("sheet-below", [.sheetOpen(true, side: 5)], nil),
        // D-16: the mark for what waits (a task), as Rust sends it: the kind, then the ring.
        ("waiting", [.waitingKind(.task), .ring(on: true, breathe: true)], nil),
        // Spec 671, AC-24: the label shown. Rust sends its text when the pointer enters (R-47) and
        // Hyper waves; the render holds the wave at its highest point. The label's own panel,
        // beside the bubble, is a window and is captured in layer 6, not here.
        ("label", [.label("Hyper")], nil),
        // Spec 671, AC-24: hands-free (Locked), as Rust sends it after Recording: the pill with
        // its cancel and finish buttons and the bars between.
        ("hands-free", [.activity(.listening), .activity(.handsFree), .level(0.6)], nil),
        // #1233 AC-3: the last seconds of a dictation, held and hands-free.
        ("countdown", [.activity(.listening), .level(0.6), .countdown(9)], nil),
        ("countdown-hands-free", [.activity(.listening), .activity(.handsFree), .countdown(10)], nil),
        // Spec 671, AC-24: hover, the pointer moved over the cancel button while hands-free.
        ("hover", [.activity(.listening), .activity(.handsFree), .level(0.6)], .cancel),
    ]

    /// The bubble shown off every screen, the commands applied, then every animation removed so
    /// the image is the pose the state settles in.
    private func render(
        _ commands: [BubbleCommand], pointer: HyperButton? = nil, on backdrop: Backdrop
    ) throws -> CGImage {
        _ = NSApplication.shared
        let controller = kept(BubbleController(emit: { _ in }))
        controller.view.reduceMotion = { false }
        controller.apply(.place(x: -20_000, y: -20_000, glideMs: 0))
        controller.apply(.show(true))
        commands.forEach(controller.apply)
        if let pointer { try move(controller, over: pointer) }
        let drawing = controller.view.drawing
        controller.view.applyBackingScale(OffscreenRender.scale)
        let wave = try waveHeight(controller.view.hyper)
        controller.view.hyper.allSublayers().forEach { $0.removeAllAnimations() }
        drawing.removeAllAnimations()
        if let (hand, height) = wave {
            CATransaction.begin()
            CATransaction.setDisableActions(true)
            // The wave is additive: its height adds to where the hand already is.
            let base = (hand.value(forKeyPath: "transform.translation.y") as? Double) ?? 0
            hand.setValue(base + height, forKeyPath: "transform.translation.y")
            CATransaction.commit()
        }
        let image = try OffscreenRender.render(drawing, size: cell, on: backdrop)
        controller.apply(.show(false))
        return image
    }

    /// The pointer moved over a hands-free button, as the window delivers it to the bubble's view.
    private func move(_ controller: BubbleController, over button: HyperButton) throws {
        let view = controller.view
        let frame = try XCTUnwrap(view.hyper.buttonFrame(button), "the \(button) button does not show")
        let point = view.convert(NSPoint(x: frame.midX, y: frame.midY), to: nil)
        let event = try XCTUnwrap(
            NSEvent.mouseEvent(
                with: .mouseMoved, location: point, modifierFlags: [], timestamp: 0,
                windowNumber: controller.panel.windowNumber, context: nil, eventNumber: 0, clickCount: 0,
                pressure: 0))
        view.mouseMoved(with: event)
        XCTAssertEqual(view.hyper.hovered, button, "the pointer over \(button) is not seen as hover")
    }

    /// The wave's hand and its highest point, while a wave plays: the render holds the hand there,
    /// read from the wave the bubble attached, so a change to the wave shows in the render.
    private func waveHeight(_ hyper: HyperLayer) throws -> (CALayer, Double)? {
        for hand in hyper.handLayers {
            guard let wave = hand.animation(forKey: HyperEffect.waveKey) as? CAKeyframeAnimation else { continue }
            let heights = try XCTUnwrap(wave.values as? [NSNumber], "the wave's values are not heights").map(\.doubleValue)
            return (hand, try XCTUnwrap(heights.min()))
        }
        return nil
    }

    /// AC-20, R-46, R-51: each state of the bubble matches its reference within the tolerance.
    func testEachBubbleStateMatchesItsReference() throws {
        var worst = (0.0, "")
        defer { print("Bubble renders: largest difference \(worst.0 * 100)% of pixels (\(worst.1))") }
        for c in Self.cases {
            for backdrop in Backdrop.allCases {
                let name = "bubble-\(c.name)-\(Int(cell))-\(backdrop.rawValue).png"
                let image = try render(c.commands, pointer: c.pointer, on: backdrop)
                try OffscreenRender.writeOut(image, name)
                if OffscreenRender.record {
                    try OffscreenRender.write(image, reference: name)
                    continue
                }
                let off = OffscreenRender.difference(image, try OffscreenRender.reference(name))
                OffscreenRender.compared(name, with: name, difference: off)
                if off > worst.0 { worst = (off, name) }
                XCTAssertLessThanOrEqual(off, OffscreenRender.pixelTolerance, "\(name): \(off * 100)% of pixels differ")
            }
        }
    }

    /// AC-20: the states the bubble shows look different from each other.
    func testTheStatesLookDifferent() throws {
        let images = try Self.cases.map { try render($0.commands, pointer: $0.pointer, on: .dark) }
        for i in images.indices {
            for j in images.indices where j > i {
                XCTAssertGreaterThan(
                    OffscreenRender.difference(images[i], images[j]), OffscreenRender.pixelTolerance,
                    "\(Self.cases[i].name) and \(Self.cases[j].name)")
            }
        }
    }
}
