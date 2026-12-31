// Spec 1364: the black dictation pill over Hyper, with its look passed in, so these hold whichever
// look the constant chooses. Every window is far off every screen.
import AppKit
import QuartzCore
import XCTest

@testable import HyperMeBubble

@MainActor
final class DictationPillTests: XCTestCase {
    private var events: [BubbleEvent] = []
    private let origin = NSPoint(x: -20_000, y: -20_000)
    private let held = NSRect(x: -12, y: 32, width: 120, height: 32)
    private let free = NSRect(x: -22, y: 32, width: 140, height: 32)
    private let cancel = CGPoint(x: 18, y: 16)
    private let finish = CGPoint(x: 122, y: 16)
    private let middle = CGPoint(x: 70, y: 16)

    private func makeController(_ look: DictationLook = .black) -> BubbleController {
        _ = NSApplication.shared
        events = []
        let controller = kept(BubbleController(look: look, emit: { [unowned self] in self.events.append($0) }))
        controller.view.reduceMotion = { false }
        controller.apply(.place(x: origin.x, y: origin.y, glideMs: 0))
        controller.apply(.show(true))
        controller.pill?.buttonDown = { false }
        return controller
    }

    private var kinds: [BubbleEventKind] { events.map(\.kind) }

    private func click(_ pill: DictationPill, _ point: CGPoint) {
        pill.pressBegan(at: point)
        pill.pressEnded(at: point)
    }

    /// Exactly one of Hyper and the pill is drawn.
    private func assertOnlyOne(_ controller: BubbleController, pill shows: Bool, line: UInt = #line) throws {
        let pill = try XCTUnwrap(controller.pill)
        XCTAssertEqual(pill.view.look.opacity, shows ? 1 : 0, "the pill", line: line)
        XCTAssertEqual(controller.view.drawing.opacity, shows ? 0 : 1, "Hyper", line: line)
    }

    /// AC-6, R-13: after hands-free ends, by a button or without one, the window stays and drops
    /// every press for 0.4 s, which each press starts again; its alpha is never touched.
    func testStaysToDropPresses() throws {
        let controller = makeController()
        let pill = try XCTUnwrap(controller.pill)
        for ends in [BubbleActivity.working, .error, .idle] {
            controller.apply(.activity(.listening, pill: held))
            controller.apply(.activity(.handsFree, pill: free))
            XCTAssertNil(pill.goes, "no timer while it records (R-18)")
            events = []
            // Down on ✓ just before the end, up after it.
            pill.pressBegan(at: finish)
            controller.apply(.activity(ends))
            let first = try XCTUnwrap(pill.goes)
            XCTAssertEqual(first.fireDate.timeIntervalSinceNow, afterButtonQuiet, accuracy: 0.1)
            pill.pressEnded(at: finish)
            click(pill, finish)
            XCTAssertEqual(kinds, [], "every press dropped, after \(ends)")
            XCTAssertFalse(first.isValid, "a press starts the 0.4 s again")
            XCTAssertTrue(pill.panel.isVisible)
            XCTAssertFalse(pill.panel.ignoresMouseEvents)
            XCTAssertFalse(pill.panel.hasShadow)
            XCTAssertEqual(pill.panel.alphaValue, 1)
            // Not from under a press that is still down.
            pill.buttonDown = { true }
            pill.due()
            XCTAssertTrue(pill.panel.isVisible)
            pill.buttonDown = { false }
            pill.due()
            XCTAssertFalse(pill.panel.isVisible)
            XCTAssertNil(pill.goes)
            controller.apply(.activity(.idle))
        }
        // A held dictation leaves none: the window goes with its fade.
        controller.apply(.activity(.listening, pill: held))
        controller.apply(.activity(.working))
        XCTAssertEqual(try XCTUnwrap(pill.goes).fireDate.timeIntervalSinceNow, PillLook.fade, accuracy: 0.1)
        pill.buttonDown = { true }
        pill.due()
        XCTAssertTrue(pill.panel.isVisible, "nor a held one's from under a press")
        pill.buttonDown = { false }
        // A new recording takes the window over and stops the timer.
        controller.apply(.activity(.handsFree, pill: free))
        controller.apply(.activity(.working))
        let last = try XCTUnwrap(pill.goes)
        controller.apply(.activity(.listening, pill: held))
        XCTAssertFalse(last.isValid)
        XCTAssertNil(pill.goes)
        XCTAssertTrue(pill.panel.isVisible)
        XCTAssertTrue(pill.recording)
    }

    /// R-10 to R-12: ✕ and ✓ report once each, a press away from them is a click on Hyper, which
    /// Rust decides, and one that ends off the button it began on is no button.
    func testPressesMeanWhatHypersDo() throws {
        let controller = makeController()
        let pill = try XCTUnwrap(controller.pill)
        var now = 100.0
        controller.clock = { now }
        controller.apply(.activity(.listening, pill: held))
        events = []
        click(pill, cancel)
        XCTAssertEqual(kinds, [.click], "held: no buttons")
        controller.apply(.activity(.handsFree, pill: free))
        for (point, kind) in [(cancel, BubbleEventKind.cancel), (finish, .finish)] {
            events = []
            now += 1
            click(pill, point)
            click(pill, point)
            XCTAssertEqual(kinds, [kind], "a double click is one press")
        }
        events = []
        now += 1
        click(pill, middle)
        pill.pressBegan(at: finish)
        pill.pressEnded(at: middle)
        XCTAssertEqual(kinds, [.click, .click])
        XCTAssertFalse(pill.panel.canBecomeKey)
        XCTAssertFalse(pill.panel.canBecomeMain)
        XCTAssertFalse(pill.panel.isMovable)
    }

    /// AC-7: the same activity with another place keeps the level and the countdown.
    func testAnActivitySentAgainKeepsTheCountdown() throws {
        let controller = makeController()
        let pill = try XCTUnwrap(controller.pill)
        controller.apply(.activity(.listening, pill: held))
        controller.apply(.level(0.7))
        controller.apply(.countdown(9))
        let moved = NSRect(x: -24, y: 32, width: 120, height: 32)
        controller.apply(.activity(.listening, pill: moved))
        XCTAssertEqual(controller.state.countdown, 9)
        XCTAssertEqual(controller.state.level, 0.7)
        XCTAssertEqual(pill.view.look.countdown, 9)
        XCTAssertEqual(pill.panel.frame.minX, origin.x - 24)
        controller.apply(.activity(.handsFree, pill: free))
        XCTAssertEqual(pill.view.look.countdown, 9, "held to hands-free goes on")
        // The next recording starts without them.
        controller.apply(.activity(.working))
        controller.apply(.activity(.listening, pill: held))
        XCTAssertEqual(pill.view.look.countdown, 0)
        XCTAssertEqual(pill.view.look.bars.map(\.frame.height).max(), 3)
    }

    private func assertAtItsOffset(_ controller: BubbleController, _ offset: NSRect, line: UInt = #line) throws {
        let (pill, hyper) = (try XCTUnwrap(controller.pill).panel.frame, controller.panel.frame)
        XCTAssertEqual(pill.minX - hyper.minX, offset.minX, accuracy: 0.01, line: line)
        XCTAssertEqual(pill.minY - hyper.minY, offset.minY, accuracy: 0.01, line: line)
        XCTAssertEqual(pill.size, offset.size, line: line)
    }

    /// AC-9: a recording that starts while Hyper is dragged shows its pill at once, on the Hyper
    /// being dragged, and again where Rust puts him back.
    func testStartsDuringADrag() throws {
        let controller = makeController()
        controller.pressBegan(at: NSPoint(x: origin.x + 40, y: origin.y + 40))
        controller.pressMoved(to: NSPoint(x: origin.x + 140, y: origin.y + 90))
        XCTAssertTrue(controller.dragging)
        controller.apply(.activity(.listening, pill: held))
        try assertOnlyOne(controller, pill: true)
        try assertAtItsOffset(controller, held)
        XCTAssertTrue(controller.pill?.panel.parent === controller.panel, "the window server moves both")
        controller.pressMoved(to: NSPoint(x: origin.x + 240, y: origin.y + 90))
        controller.pressEnded(at: NSPoint(x: origin.x + 240, y: origin.y + 90))
        try assertAtItsOffset(controller, held)
        controller.apply(.place(x: origin.x, y: origin.y, glideMs: 0))
        XCTAssertEqual(controller.panel.frame.origin, origin)
        try assertAtItsOffset(controller, held)
    }

    /// AC-9: a recording that starts while Hyper glides sits at its offset, and again at the end.
    func testStartsDuringAGlide() throws {
        let controller = makeController()
        let token = controller.startGlide()
        controller.panel.setFrameOrigin(NSPoint(x: origin.x + 30, y: origin.y))
        controller.apply(.activity(.listening, pill: held))
        try assertAtItsOffset(controller, held)
        controller.panel.setFrameOrigin(origin)
        controller.pill?.panel.setFrameOrigin(NSPoint(x: origin.x + 3, y: origin.y))
        controller.glideEnded(token)
        try assertAtItsOffset(controller, held)
    }

    /// AC-10, R-9: only opacity is animated, and a change cut short ends with exactly one of them.
    func testCutShort() throws {
        let controller = makeController()
        let pill = try XCTUnwrap(controller.pill)
        for wait in [0.04, 0.09] {
            controller.apply(.activity(.listening, pill: held))
            for layer in [pill.view.look, controller.view.drawing] {
                XCTAssertEqual(layer.animationKeys(), [PillLook.fadeKey])
                let fade = try XCTUnwrap(layer.animation(forKey: PillLook.fadeKey) as? CABasicAnimation)
                XCTAssertEqual(fade.keyPath, "opacity")
                XCTAssertEqual(fade.duration, 0.12)
            }
            XCTAssertTrue(layerTree(pill.view.look).dropFirst().allSatisfy { ($0.animationKeys() ?? []).isEmpty })
            RunLoop.main.run(until: Date(timeIntervalSinceNow: wait))
            controller.apply(.activity(.idle))
            try assertOnlyOne(controller, pill: false)
            controller.apply(.activity(.listening, pill: held))
            try assertOnlyOne(controller, pill: true)
            RunLoop.main.run(until: Date(timeIntervalSinceNow: wait))
            controller.apply(.activity(.working))
            try assertOnlyOne(controller, pill: false)
            RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.3))
            XCTAssertFalse(pill.panel.isVisible, "nothing left on screen (R-18)")
            XCTAssertNil(pill.goes)
        }
        // Hidden mid-recording, and shown again.
        controller.apply(.activity(.listening, pill: held))
        controller.apply(.show(false))
        XCTAssertFalse(pill.panel.isVisible)
        controller.apply(.show(true))
        try assertOnlyOne(controller, pill: true)
        XCTAssertTrue(pill.panel.isVisible)
        // Over while hidden: the window does not come back with Hyper.
        controller.apply(.show(false))
        XCTAssertNil(pill.panel.parent)
        controller.apply(.activity(.idle))
        controller.apply(.show(true))
        XCTAssertFalse(pill.panel.isVisible)
        try assertOnlyOne(controller, pill: false)
    }

    /// AC-10, R-9: a fade cut short goes on from the opacity on screen, not from either end.
    func testAFadeGoesOnFromWhatShows() throws {
        let layer = HalfShown()
        for end in [Float(0), 1] {
            PillLook.fade(layer, to: end)
            let fade = try XCTUnwrap(layer.animation(forKey: PillLook.fadeKey) as? CABasicAnimation)
            XCTAssertEqual(fade.fromValue as? Float, 0.4)
            XCTAssertEqual(fade.toValue as? Float, end)
            XCTAssertEqual(layer.opacity, end)
        }
    }

    /// The window's shadow comes from what it shows, so it is taken again once the pill is all
    /// there, and not when the recording ended before that.
    func testTheShadowIsTakenOnceThePillIsIn() throws {
        let controller = makeController()
        let pill = try XCTUnwrap(controller.pill)
        controller.apply(.activity(.listening, pill: held))
        let placed = pill.shadowsTaken
        RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.4))
        XCTAssertEqual(pill.shadowsTaken, placed + 1)
        XCTAssertTrue(pill.panel.hasShadow)
        controller.apply(.activity(.idle))
        RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.4))
        // The same place again: only a fade that ends could take it.
        controller.apply(.activity(.listening, pill: held))
        controller.apply(.activity(.idle))
        RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.4))
        XCTAssertEqual(pill.shadowsTaken, placed + 1)
    }

    /// AC-10: under the pill Hyper has no animation, no timer and no buttons, and hears neither the
    /// level nor the countdown; what else comes starts nothing and shows when he is back.
    func testHyperIsCovered() throws {
        let controller = makeController()
        let hyper = controller.view.hyper
        XCTAssertTrue(hyper.gestureScheduled)
        controller.apply(.activity(.listening, pill: held))
        controller.apply(.activity(.handsFree, pill: free))
        controller.apply(.level(0.8))
        controller.apply(.countdown(5))
        controller.apply(.sheetOpen(true, side: 1))
        controller.apply(.waitingKind(.task))
        controller.apply(.ring(on: true, breathe: true))
        XCTAssertTrue(hyper.allSublayers().allSatisfy { ($0.animationKeys() ?? []).isEmpty })
        XCTAssertFalse(hyper.gestureScheduled)
        XCTAssertFalse(hyper.buttonsShown)
        XCTAssertEqual(hyper.countdown, 0)
        XCTAssertEqual(controller.view.levelsDrawn, 0)
        XCTAssertEqual(try XCTUnwrap(controller.pill).view.look.levelsDrawn, 1)
        XCTAssertTrue(controller.view.handsFreeElements.isEmpty)
        controller.apply(.activity(.working))
        XCTAssertEqual(hyper.mode, .working)
        XCTAssertEqual(hyper.panel, .upLeft)
        XCTAssertEqual(hyper.waitingMark, .task)
        XCTAssertNil(hyper.mark.animation(forKey: HyperEffect.markKey), "the mark is still")
    }

    /// AC-12, R-15: VoiceOver finds the two buttons where they are drawn, only while hands-free.
    func testVoiceOver() throws {
        let controller = makeController()
        let pill = try XCTUnwrap(controller.pill)
        controller.apply(.activity(.listening, pill: held))
        XCTAssertTrue(pill.view.handsFreeElements.isEmpty)
        controller.apply(.activity(.handsFree, pill: free))
        let elements = (pill.view.accessibilityChildren() ?? []).compactMap { $0 as? HandsFreeElement }
        XCTAssertEqual(elements.map { $0.accessibilityLabel() }, ["Cancel dictation", "Done, paste"])
        let frame = pill.panel.frame
        XCTAssertEqual(
            elements.map { $0.accessibilityFrame() },
            [
                NSRect(x: frame.minX + 8, y: frame.minY + 6, width: 20, height: 20),
                NSRect(x: frame.maxX - 28, y: frame.minY + 6, width: 20, height: 20),
            ])
        events = []
        XCTAssertTrue(elements[1].accessibilityPerformPress())
        XCTAssertEqual(kinds, [.finish])
        controller.apply(.activity(.working))
        XCTAssertTrue(pill.view.handsFreeElements.isEmpty)
        XCTAssertFalse(elements[0].accessibilityPerformPress())
    }

    /// AC-12, R-16: no entry is reported under the pill, nor when it goes, until the pointer moves.
    func testNoEntryUntilThePointerMoves() throws {
        let controller = makeController()
        let view = controller.view
        var at = NSPoint(x: 10, y: 10)
        view.pointer = { at }
        let event = try XCTUnwrap(
            NSEvent.mouseEvent(
                with: .mouseMoved, location: .zero, modifierFlags: [], timestamp: 0,
                windowNumber: controller.panel.windowNumber, context: nil, eventNumber: 0, clickCount: 0,
                pressure: 0))
        controller.apply(.activity(.handsFree, pill: free))
        events = []
        view.mouseEntered(with: event)
        view.mouseExited(with: event)
        controller.apply(.activity(.working))
        view.mouseEntered(with: event)
        view.mouseExited(with: event)
        // The pointer went on over the empty window, which then goes from under it.
        at.x = 20
        controller.pill?.due()
        view.mouseEntered(with: event)
        XCTAssertEqual(kinds, [])
        at.x = 21
        view.mouseMoved(with: event)
        XCTAssertEqual(kinds, [.entered])
        view.mouseMoved(with: event)
        view.mouseExited(with: event)
        view.mouseEntered(with: event)
        XCTAssertEqual(kinds, [.entered, .left, .entered], "as ever after that")
    }

    /// AC-14, R-19: with the glass look there is no pill window and Hyper draws the dictation,
    /// whatever rectangle comes; and so he does with the black one when none comes.
    func testGlassMakesNoWindow() {
        for (look, offset) in [(DictationLook.glass, held), (.black, nil)] as [(DictationLook, NSRect?)] {
            let controller = makeController(look)
            XCTAssertEqual(controller.pill == nil, look == .glass)
            controller.apply(.activity(.listening, pill: offset))
            controller.apply(.level(0.5))
            XCTAssertEqual(controller.view.hyper.mode, .listening)
            XCTAssertEqual(controller.view.levelsDrawn, 1)
            XCTAssertEqual(controller.view.drawing.opacity, 1)
            XCTAssertNotEqual(controller.pill?.panel.isVisible, true)
        }
    }
}

/// A layer whose fade is under way: 0.4 of it is on screen, whatever it was last told.
private final class HalfShown: CALayer {
    override func presentation() -> Self? {
        let shown = HalfShown()
        shown.opacity = 0.4
        return shown as? Self
    }
}
