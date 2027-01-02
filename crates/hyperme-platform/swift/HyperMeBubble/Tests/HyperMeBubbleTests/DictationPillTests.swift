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
        XCTAssertEqual(try XCTUnwrap(pill.goes).fireDate.timeIntervalSinceNow, VisorChange.duration, accuracy: 0.1)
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
        // The next recording starts without them, once the pill has gone back.
        controller.apply(.activity(.working))
        pill.due()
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

    /// AC-10; #1435 AC-3, AC-8: a change cut short ends with exactly one of them, and nothing left.
    func testCutShort() throws {
        let controller = makeController()
        let pill = try XCTUnwrap(controller.pill)
        for wait in [0.04, 0.09] {
            controller.apply(.activity(.listening, pill: held))
            for layer in [pill.view.look, controller.view.drawing] {
                let change = try XCTUnwrap(layer.animation(forKey: PillLook.fadeKey))
                XCTAssertEqual(change.duration, 0.18)
            }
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
            XCTAssertTrue(layerTree(pill.view.look).allSatisfy { ($0.animationKeys() ?? []).isEmpty })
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

    /// #1435 AC-2: every part sets out from Hyper's visor and eyes and ends as the pill, in the
    /// design's time and curve; the way back is the same from the other end.
    func testTheVisorBecomesThePill() throws {
        let look = PillLayer()
        look.draw(size: held.size, handsFree: false)
        let spot = VisorSpot(.base)
        // Hyper's visor in his cell: 35.2 by 24 pt, its middle at (48, 47.2).
        XCTAssertEqual(spot.centre.x, 48, accuracy: 0.001)
        XCTAssertEqual(spot.centre.y, 47.2, accuracy: 0.001)
        XCTAssertEqual(spot.eyes.map(\.x), [-7.2, 7.2])
        XCTAssertEqual(spot.eyeHeight, 8.8, accuracy: 0.001)
        XCTAssertNotEqual(VisorSpot(.working).tilt, 0, "he leans while he works")
        let capsule = look.capsule
        look.change(open: true, spot: spot)
        let size = try XCTUnwrap(capsule.animation(forKey: "visor.bounds.size") as? CAKeyframeAnimation)
        XCTAssertTrue(size.isAdditive)
        XCTAssertEqual(size.duration, 0.18)
        let steps = try XCTUnwrap(size.values as? [NSValue]).map(\.sizeValue)
        XCTAssertEqual(try XCTUnwrap(steps.first).width, 35.2 - 120, accuracy: 0.001)
        XCTAssertEqual(try XCTUnwrap(steps.first).height, -8, accuracy: 0.001)
        XCTAssertEqual(steps.last, .zero)
        let times = try XCTUnwrap(size.keyTimes).map(\.doubleValue)
        XCTAssertEqual(times, times.sorted())
        XCTAssertEqual([times.first, times.last], [0, 1])
        // The two bars beside the middle one are the eyes.
        XCTAssertEqual(look.bars.indices.filter { look.bars[$0].animation(forKey: "visor.bounds.size") != nil }, [4, 6])
        XCTAssertEqual(capsule.bounds.size, held.size, "the layer itself is the finished pill at once")
        look.change(open: false, spot: spot)
        let back = try XCTUnwrap(capsule.animation(forKey: "visor.bounds.size") as? CAKeyframeAnimation)
        XCTAssertEqual(try XCTUnwrap(back.values?.last as? NSValue).sizeValue.height, -8, accuracy: 0.001)
    }

    /// #1435 AC-3: cut short, it goes on from how open it is on screen, and keeps its bars.
    func testAChangeGoesOnFromWhatShows() throws {
        let look = PillLayer()
        look.draw(size: held.size, handsFree: false)
        look.change(open: true, spot: VisorSpot(.base))
        // The capsule is 27.2 pt high on screen: 0.4 of the way.
        let shown = CALayer()
        shown.bounds.size.height = 27.2
        look.capsuleShown = { shown }
        XCTAssertEqual(look.openShown, 0.4, accuracy: 0.001)
        look.change(open: false, spot: VisorSpot(.base))
        let back = try XCTUnwrap(look.capsule.animation(forKey: "visor.bounds.size") as? CAKeyframeAnimation)
        XCTAssertEqual(try XCTUnwrap(back.values?.first as? NSValue).sizeValue.height, -8 * 0.6, accuracy: 0.001)
        // Never drawn yet: from where it set out, not whole.
        look.capsuleShown = { nil }
        XCTAssertEqual(look.openShown, 0.4, accuracy: 0.001)

        let controller = makeController()
        let pill = try XCTUnwrap(controller.pill)
        controller.apply(.activity(.listening, pill: held))
        controller.apply(.level(1))
        let tall = pill.view.look.bars[5].bounds.height
        pill.view.look.capsuleShown = { shown }
        controller.apply(.activity(.idle))
        controller.apply(.activity(.listening, pill: held))
        XCTAssertEqual(pill.view.look.bars[5].bounds.height, tall, "no jump to silence")
    }

    /// #1435 AC-5: with Reduce motion only opacity changes, in 120 ms, and hands-free comes at once.
    func testReduceMotionIsThePlainFade() throws {
        let controller = makeController()
        controller.view.reduceMotion = { true }
        let pill = try XCTUnwrap(controller.pill)
        controller.apply(.activity(.listening, pill: held))
        controller.apply(.countdown(3))
        for layer in [pill.view.look, controller.view.drawing] {
            XCTAssertEqual(layer.animationKeys(), [PillLook.fadeKey])
            let fade = try XCTUnwrap(layer.animation(forKey: PillLook.fadeKey) as? CABasicAnimation)
            XCTAssertEqual(fade.keyPath, "opacity")
            XCTAssertEqual(fade.duration, 0.12)
        }
        controller.apply(.activity(.handsFree, pill: free))
        XCTAssertTrue(layerTree(pill.view.look).dropFirst().allSatisfy { ($0.animationKeys() ?? []).isEmpty })
        controller.apply(.activity(.idle))
        XCTAssertTrue(layerTree(pill.view.look).dropFirst().allSatisfy { ($0.animationKeys() ?? []).isEmpty })
        XCTAssertTrue(pill.view.look.bars.allSatisfy(\.isHidden), "the digits fade alone")
        controller.apply(.activity(.listening, pill: held))
        controller.apply(.activity(.idle))
        XCTAssertEqual(try XCTUnwrap(pill.goes).fireDate.timeIntervalSinceNow, 0.12, accuracy: 0.05)
    }

    /// #1435 AC-4: held to hands-free opens the last 20 pt from the old middle; beside a window, where
    /// both are 96 pt, nothing grows.
    func testHandsFreeOpensTheRest() throws {
        let controller = makeController()
        let look = try XCTUnwrap(controller.pill).view.look
        let edge = NSRect(x: -44, y: 32, width: 140, height: 32)
        controller.apply(.activity(.listening, pill: NSRect(x: -24, y: 32, width: 120, height: 32)))
        controller.apply(.activity(.handsFree, pill: edge))
        func first(_ layer: CALayer, _ key: String) throws -> NSValue {
            let animation = try XCTUnwrap(layer.animation(forKey: key) as? CAKeyframeAnimation)
            return try XCTUnwrap(animation.values?.first as? NSValue)
        }
        XCTAssertEqual(try first(look.capsule, "visorFree.bounds.size").sizeValue, NSSize(width: -20, height: 0))
        let body = try XCTUnwrap(look.capsule.superlayer)
        XCTAssertEqual(try first(body, "visorFree.position").pointValue, NSPoint(x: 10, y: 0), "its right end stays")
        // The dot keeps its place from the left end, so it never stands outside the capsule.
        let dot = try XCTUnwrap(look.sublayers?.first { $0.animation(forKey: "visorFree.opacity") != nil })
        XCTAssertEqual(try first(dot, "visorFree.position").pointValue, NSPoint(x: 20, y: 0))
        controller.apply(.activity(.idle))
        controller.pill?.due()
        let narrow = NSRect(x: 0, y: 32, width: 96, height: 32)
        controller.apply(.activity(.listening, pill: narrow))
        controller.apply(.activity(.handsFree, pill: narrow))
        XCTAssertEqual(try first(look.capsule, "visorFree.bounds.size").sizeValue, .zero)
    }

    /// #1435: a press that came after the double tap's window takes hands-free back at once, before it opened:
    /// the pill is a held one again, with no change left running and no buttons, and ends as one.
    func testHandsFreeTakenBackAtOnce() throws {
        let controller = makeController()
        let pill = try XCTUnwrap(controller.pill)
        controller.apply(.activity(.listening, pill: held))
        controller.apply(.activity(.handsFree, pill: free))
        controller.apply(.activity(.listening, pill: held))
        XCTAssertFalse(pill.view.look.handsFree)
        XCTAssertEqual(pill.view.look.capsule.bounds.size, held.size)
        let left = layerTree(pill.view.look).flatMap { $0.animationKeys() ?? [] }
        XCTAssertFalse(left.contains { $0.hasPrefix("visorFree") }, "nothing of its opening goes on")
        events = []
        click(pill, cancel)
        XCTAssertEqual(kinds, [.click], "no buttons")
        controller.apply(.activity(.idle))
        let goes = try XCTUnwrap(pill.goes).fireDate.timeIntervalSinceNow
        XCTAssertEqual(goes, VisorChange.duration, accuracy: 0.05, "the window does not stay as after hands-free")
    }

    /// #1435 AC-4: ✕ and ✓ take a press at their final place with their change just begun.
    func testButtonsActFromTheFirstFrame() throws {
        for (point, kind) in [(cancel, BubbleEventKind.cancel), (finish, .finish)] {
            let controller = makeController()
            let pill = try XCTUnwrap(controller.pill)
            controller.apply(.activity(.listening, pill: held))
            controller.apply(.activity(.handsFree, pill: free))
            events = []
            click(pill, point)
            XCTAssertEqual(kinds, [kind])
        }
    }

    /// #1435 AC-6.
    func testBarsRiseAtOnceAndFallSoftly() {
        let look = PillLayer()
        look.draw(size: held.size, handsFree: false)
        look.setLevel(1)
        XCTAssertEqual(look.bars[5].bounds.height, 3 + 17 * 0.9, accuracy: 0.001)
        look.setLevel(0)
        XCTAssertEqual(look.bars[5].bounds.height, 3 + 17 * 0.756, accuracy: 0.001)
    }

    /// #1435 AC-6: one loud level is at the middle bar at once and at the edge ten levels later:
    /// half as fast as the 0.4's.
    func testTheVoiceRunsOutwardsTwoLevelsABar() {
        let look = PillLayer()
        look.draw(size: held.size, handsFree: false)
        var arrived: [Int: Int] = [:]
        for n in 0...10 {
            look.setLevel(n == 0 ? 1 : 0)
            for out in 0...5 where arrived[out] == nil && look.bars[5 + out].bounds.height > 3 { arrived[out] = n }
            for out in 1...5 { XCTAssertEqual(look.bars[5 - out].bounds.height, look.bars[5 + out].bounds.height) }
        }
        XCTAssertEqual(arrived, [0: 0, 1: 2, 2: 4, 3: 6, 4: 8, 5: 10])
    }

    /// #1435 AC-7: from the last seconds, the eyes' two bars come back in the digits' place.
    func testTheWayBackFromTheDigits() throws {
        let controller = makeController()
        let look = try XCTUnwrap(controller.pill).view.look
        controller.apply(.activity(.listening, pill: held))
        // Open on screen first: before that there is no way back to look at.
        let limit = Date(timeIntervalSinceNow: 5)
        while look.openShown != 1, Date() < limit { RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.01)) }
        XCTAssertEqual(look.openShown, 1, "the pill never opened")
        controller.apply(.countdown(3))
        XCTAssertTrue(look.bars.allSatisfy(\.isHidden))
        controller.apply(.activity(.working))
        XCTAssertEqual(look.bars.indices.filter { !look.bars[$0].isHidden }, [4, 6])
        let eye = try XCTUnwrap(look.bars[4].animation(forKey: "visor.opacity") as? CAKeyframeAnimation)
        XCTAssertEqual(eye.values as? [CGFloat], eye.values.flatMap { ($0 as? [CGFloat])?.sorted() }, "they come in")
        XCTAssertEqual((eye.values as? [CGFloat])?.first, 0, "a way back was seen")
        XCTAssertEqual((eye.values as? [CGFloat])?.last, 1)
        // The digits go as the eyes come, in the same time and never both whole.
        let digits = try XCTUnwrap(look.sublayers?.first { $0.bounds.height == PillLook.digits && $0 is CAShapeLayer })
        let going = try XCTUnwrap(digits.animation(forKey: "visor.opacity") as? CAKeyframeAnimation)
        let (gone, seen) = try (XCTUnwrap(going.values as? [CGFloat]), XCTUnwrap(eye.values as? [CGFloat]))
        XCTAssertEqual(gone.first, 1)
        XCTAssertEqual(gone.last, 0)
        XCTAssertEqual(gone.count, seen.count)
        for (digit, bar) in zip(gone, seen) { XCTAssertEqual(digit + bar, 1, accuracy: 0.001) }
        controller.apply(.activity(.listening, pill: held))
        XCTAssertTrue(look.bars.allSatisfy { !$0.isHidden }, "a new recording has its bars")
    }

    /// #1435 AC-8: once it is in, nothing runs while it listens.
    func testNothingRunsOnceItIsIn() throws {
        let controller = makeController()
        let pill = try XCTUnwrap(controller.pill)
        controller.apply(.activity(.listening, pill: held))
        RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.5))
        controller.apply(.level(0.8))
        for layer in [pill.view.look, controller.view.drawing] {
            XCTAssertTrue(layerTree(layer).allSatisfy { ($0.animationKeys() ?? []).isEmpty })
        }
        XCTAssertNil(pill.goes)
    }

    /// #1435 AC-9, #1659: a level changes the bars' heights and nothing else of the bubble.
    func testALevelTouchesOnlyTheBars() throws {
        let controller = makeController()
        let look = try XCTUnwrap(controller.pill).view.look
        controller.apply(.activity(.listening, pill: held))
        let (drawn, places) = (controller.view.draws, look.bars.map(\.position))
        controller.apply(.level(0.8))
        controller.apply(.level(0.2))
        XCTAssertEqual(controller.view.draws, drawn)
        XCTAssertEqual(look.levelsDrawn, 2)
        XCTAssertEqual(look.bars.map(\.position), places)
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

    /// #1435: hands-free opens over 180 ms, so its shadow is taken again once it is open; with Reduce
    /// motion once its drawing is there.
    func testTheShadowIsTakenOnceHandsFreeIsOpen() throws {
        for reduced in [false, true] {
            let controller = makeController()
            controller.view.reduceMotion = { reduced }
            let pill = try XCTUnwrap(controller.pill)
            controller.apply(.activity(.listening, pill: held))
            RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.4))
            let before = pill.shadowsTaken
            controller.apply(.activity(.handsFree, pill: free))
            RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.4))
            XCTAssertEqual(pill.shadowsTaken, before + 2, "at its new place, and once open; reduced: \(reduced)")
        }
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
