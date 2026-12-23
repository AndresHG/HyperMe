// Spec 391, R-51 and QS-12 amended 5 December 2026 (owner: "when I do the double FN. It only
// works on the old pill. The new pill doesn't work"): Hyper's pill while hands-free (the Locked
// status) shows the web pill's ✕ at the left and ✓ at the right, and a click on each reports
// cancel and finish to Rust.
import AppKit
import XCTest

@testable import HyperMeBubble

@MainActor
final class HandsFreeTests: XCTestCase {
    private var events: [BubbleEvent] = []
    private let origin = NSPoint(x: -20_000, y: -20_000)

    /// The ✕ and ✓ centres and the pill's middle, in the bubble's view (96 pt cell, y up):
    /// Hyper's units (27, 60), (93, 60) and (60, 60) times 0.8, flipped.
    private let cancelPoint = CGPoint(x: 21.6, y: 48)
    private let finishPoint = CGPoint(x: 74.4, y: 48)
    private let middle = CGPoint(x: 48, y: 48)

    private func makeHyper(size: CGFloat = 96, reduceMotion: Bool = false) -> HyperLayer {
        let hyper = HyperLayer(size: size)
        hyper.frame = CGRect(x: 0, y: 0, width: size, height: size)
        hyper.reduceMotion = { reduceMotion }
        return hyper
    }

    private func makeController(activity: BubbleActivity) -> BubbleController {
        _ = NSApplication.shared
        events = []
        let controller = kept(BubbleController(emit: { [unowned self] event in self.events.append(event) }))
        controller.view.reduceMotion = { false }
        controller.apply(.place(x: origin.x, y: origin.y, glideMs: 0))
        controller.apply(.show(true))
        controller.apply(.activity(activity))
        return controller
    }

    private func screen(_ point: CGPoint) -> NSPoint {
        NSPoint(x: origin.x + point.x, y: origin.y + point.y)
    }

    private func click(_ controller: BubbleController, at point: CGPoint, releasedAt end: CGPoint? = nil) {
        controller.pressBegan(at: screen(point))
        controller.pressEnded(at: screen(end ?? point))
    }

    /// Hands-free while dictating: the ✕ and ✓ show, the dot (in the ✕'s place) hides, and only
    /// the middle seven bars draw, between the buttons.
    func testHandsFreeShowsTheButtonsAndKeepsTheBarsBetweenThem() {
        let hyper = makeHyper()
        hyper.setMode(.listening, animated: false)
        XCTAssertEqual(hyper.cancelButton.opacity, 0, "held: no buttons")
        XCTAssertEqual(hyper.dotGroup.opacity, 1)
        hyper.setHandsFree(true, animated: false)
        hyper.setLevel(1)
        XCTAssertEqual(hyper.cancelButton.opacity, 1)
        XCTAssertEqual(hyper.finishButton.opacity, 1)
        XCTAssertEqual(hyper.dotGroup.opacity, 0)
        XCTAssertLessThan(hyper.cancelButton.position.x, hyper.finishButton.position.x, "✕ left, ✓ right")
        let shown = hyper.barLayers.filter { $0.opacity > 0 }
        XCTAssertEqual(shown.count, 7)
        for bar in shown {
            XCTAssertGreaterThan(bar.frame.minX, hyper.cancelButton.frame.maxX)
            XCTAssertLessThan(bar.frame.maxX, hyper.finishButton.frame.minX)
        }
        hyper.setHandsFree(false, animated: false)
        hyper.setLevel(1)
        XCTAssertEqual(hyper.cancelButton.opacity, 0)
        XCTAssertEqual(hyper.dotGroup.opacity, 1)
        XCTAssertEqual(hyper.barLayers.filter { $0.opacity > 0 }.count, 11)
    }

    /// The buttons show only on the pill: hands-free set while waiting or working shows nothing.
    func testTheButtonsShowOnlyOnThePill() {
        let hyper = makeHyper()
        hyper.setHandsFree(true, animated: false)
        for mode in [HyperMode.still, .alive, .working, .done, .error] {
            hyper.setMode(mode, animated: false)
            XCTAssertEqual(hyper.cancelButton.opacity, 0, "\(mode)")
            XCTAssertEqual(hyper.finishButton.opacity, 0, "\(mode)")
            XCTAssertNil(hyper.button(at: cancelPoint), "\(mode)")
        }
        hyper.setMode(.listening, animated: false)
        XCTAssertEqual(hyper.cancelButton.opacity, 1)
    }

    /// A point on each button finds it; the pill's middle and a held (not hands-free) pill find
    /// none.
    func testEachButtonIsFoundWhereItIsDrawn() {
        let hyper = makeHyper()
        hyper.setMode(.listening, animated: false)
        XCTAssertNil(hyper.button(at: cancelPoint), "held: no buttons")
        hyper.setHandsFree(true, animated: false)
        XCTAssertEqual(hyper.button(at: cancelPoint), .cancel)
        XCTAssertEqual(hyper.button(at: finishPoint), .finish)
        XCTAssertNil(hyper.button(at: middle))
        XCTAssertNil(hyper.button(at: CGPoint(x: 21.6, y: 90)), "above the pill")
        // At 72 pt the same units scale with it.
        let small = makeHyper(size: 72)
        small.setMode(.listening, animated: false)
        small.setHandsFree(true, animated: false)
        XCTAssertEqual(small.button(at: CGPoint(x: 27 * 0.6, y: 72 - 60 * 0.6)), .cancel)
    }

    /// The web pill's hover colours: the hovered button's circle lightens (`--color-pill-pressed`)
    /// and the ✕'s symbol turns white; leaving hands-free drops the hover.
    func testHoverTakesTheWebPillsHoverColours() throws {
        let hyper = makeHyper()
        hyper.setMode(.listening, animated: false)
        hyper.setHovered(.cancel)
        XCTAssertNil(hyper.hovered, "no hover while held")
        hyper.setHandsFree(true, animated: false)
        let rest = try XCTUnwrap(hyper.glyphColour(.cancel))
        hyper.setHovered(.cancel)
        XCTAssertEqual(hyper.hovered, .cancel)
        XCTAssertEqual(hyper.glyphColour(.cancel), HyperLayer.buttonColours[.cancel]?.hoverGlyph)
        XCTAssertNotEqual(hyper.glyphColour(.cancel), rest)
        XCTAssertEqual(hyper.finishButton.backgroundColor, HyperLayer.buttonColours[.finish]?.back)
        hyper.setHovered(.finish)
        XCTAssertEqual(hyper.finishButton.backgroundColor, HyperLayer.buttonColours[.finish]?.hoverBack)
        XCTAssertEqual(hyper.glyphColour(.cancel), rest)
        hyper.setHandsFree(false, animated: false)
        XCTAssertNil(hyper.hovered)
        XCTAssertEqual(hyper.finishButton.backgroundColor, HyperLayer.buttonColours[.finish]?.back)
    }

    /// R-46: with Reduce motion the buttons come and go at once, with nothing attached; without
    /// it they fade.
    func testReduceMotionShowsTheButtonsAtOnce() {
        let reduced = makeHyper(reduceMotion: true)
        reduced.setMode(.listening, animated: false)
        reduced.setHandsFree(true)
        XCTAssertTrue(reduced.allSublayers().allSatisfy { ($0.animationKeys() ?? []).isEmpty })
        reduced.setHandsFree(false)
        XCTAssertTrue(reduced.allSublayers().allSatisfy { ($0.animationKeys() ?? []).isEmpty })
    }

    /// R-46: without Reduce motion the buttons fade with finite animations only (0.18 s, never
    /// repeating), so nothing stays attached once they end.
    func testTheFadeIsFiniteAndShort() {
        let hyper = makeHyper()
        hyper.setMode(.listening, animated: false)
        for on in [true, false] {
            hyper.setHandsFree(on)
            let attached = hyper.allSublayers().flatMap { layer in
                (layer.animationKeys() ?? []).compactMap { layer.animation(forKey: $0) }
            }
            XCTAssertTrue(attached.allSatisfy { $0.repeatCount == 0 && $0.duration <= 0.2 }, "\(on)")
            hyper.allSublayers().forEach { $0.removeAllAnimations() }
        }
    }

    /// Recording, then Locked: Hyper stays the pill (no new morph) and gets its buttons; working
    /// takes them away; the bubble is never dragged and gets the level while hands-free.
    func testTheLockedActivityIsThePillWithButtons() {
        let controller = makeController(activity: .listening)
        let hyper = controller.view.hyper
        XCTAssertEqual(hyper.mode, .listening)
        XCTAssertFalse(hyper.handsFree)
        controller.apply(.activity(.handsFree))
        XCTAssertEqual(hyper.mode, .listening)
        XCTAssertTrue(hyper.handsFree)
        XCTAssertFalse(controller.mayDrag)
        controller.apply(.level(0.5))
        XCTAssertEqual(controller.state.level, 0.5, "the voice level reaches the hands-free pill")
        controller.apply(.activity(.working))
        XCTAssertEqual(hyper.mode, .working)
        XCTAssertFalse(hyper.handsFree)
        XCTAssertEqual(hyper.cancelButton.opacity, 0)
        controller.apply(.show(false))
    }

    /// The ✕ reports cancel and the ✓ finish; a press elsewhere, or one that slides off its
    /// button, stays a click (Rust ignores clicks while hands-free).
    func testAClickOnEachButtonIsReported() {
        let controller = makeController(activity: .handsFree)
        // A second apart, past the quiet after a button.
        var now: TimeInterval = 100
        controller.clock = { now }
        for (point, end) in [
            (cancelPoint, cancelPoint), (finishPoint, finishPoint), (middle, middle), (cancelPoint, finishPoint),
        ] {
            click(controller, at: point, releasedAt: end)
            now += 1
        }
        XCTAssertEqual(events.map(\.kind), [.cancel, .finish, .click, .click])
        controller.apply(.show(false))
    }

    /// Review of PR 515: the second click of a double-click on ✕ or ✓ is dropped (the bubble is
    /// idle by then and a click would open the sheet); a click after the quiet counts again.
    func testADoubleClickOnAButtonIsOnePress() {
        let controller = makeController(activity: .handsFree)
        var now: TimeInterval = 100
        controller.clock = { now }
        click(controller, at: cancelPoint)
        controller.apply(.activity(.idle))
        now += 0.2
        click(controller, at: middle)
        XCTAssertEqual(events.map(\.kind), [.cancel])
        now += afterButtonQuiet
        click(controller, at: middle)
        XCTAssertEqual(events.map(\.kind), [.cancel, .click])
        controller.apply(.show(false))
    }

    /// Review of PR 515 (the web buttons' `aria-label`s and tooltips): VoiceOver finds the ✕ and
    /// ✓ as buttons with the web pill's labels only while hands-free shows, and pressing one
    /// reports it as a click would.
    func testVoiceOverFindsTheButtonsOnlyWhileHandsFree() throws {
        let controller = makeController(activity: .listening)
        let view = controller.view
        XCTAssertTrue(view.handsFreeElements.isEmpty, "held")
        controller.apply(.activity(.handsFree))
        let elements = view.accessibilityChildren()?.compactMap { $0 as? HandsFreeElement } ?? []
        XCTAssertEqual(elements.map(\.button), [.cancel, .finish])
        XCTAssertEqual(elements.map { $0.accessibilityRole() }, [.button, .button])
        XCTAssertEqual(elements.map { $0.accessibilityLabel() }, ["Cancel dictation", "Done, paste"])
        let frame = try XCTUnwrap(view.screenFrame(of: .cancel))
        XCTAssertEqual(frame.midX - controller.panel.frame.minX, cancelPoint.x, accuracy: 0.5)
        // R-2: the tooltips and elements never make the panel key (`testTheSourcesNeverTakeFocus`
        // checks no source calls makeKey, orderFront or activate).
        XCTAssertFalse(controller.panel.canBecomeKey)
        XCTAssertFalse(controller.panel.isKeyWindow)
        XCTAssertTrue(elements[1].accessibilityPerformPress())
        XCTAssertEqual(events.map(\.kind), [.finish])
        controller.apply(.activity(.working))
        XCTAssertTrue(view.handsFreeElements.isEmpty, "working")
        XCTAssertFalse(elements[0].accessibilityPerformPress(), "a stale element does nothing")
        controller.apply(.activity(.handsFree))
        XCTAssertEqual(view.handsFreeElements.count, 2)
        controller.apply(.show(false))
        XCTAssertTrue(view.handsFreeElements.isEmpty, "hidden")
    }

    /// Style review of PR 515: a hands-free pill entered from a held one shows seven bars at once,
    /// before any new level (no flash of eleven); after it ends (working, done, back to waiting)
    /// the next held dictation shows all eleven from its first level.
    func testTheBarsAfterAndBeforeHandsFree() {
        let controller = makeController(activity: .listening)
        let hyper = controller.view.hyper
        controller.apply(.level(0.5))
        XCTAssertEqual(hyper.barLayers.filter { $0.opacity > 0 }.count, 11, "held")
        controller.apply(.activity(.handsFree))
        XCTAssertEqual(hyper.barLayers.filter { $0.opacity > 0 }.count, 7, "hands-free, before a level")
        controller.apply(.level(0.6))
        XCTAssertEqual(hyper.barLayers.filter { $0.opacity > 0 }.count, 7)
        for activity in [BubbleActivity.working, .done, .idle] { controller.apply(.activity(activity)) }
        controller.apply(.activity(.listening))
        XCTAssertEqual(hyper.barLayers.filter { $0.opacity > 0 }.count, 11, "next held, as it shows")
        controller.apply(.level(0.4))
        XCTAssertEqual(hyper.barLayers.filter { $0.opacity > 0 }.count, 11, "next held, first level")
        controller.apply(.show(false))
    }

    /// #1233 AC-3: the last seconds stand in the bars' place, held and hands-free (the ✕ and ✓
    /// stay), the bubble's window keeps its frame, and the next dictation starts with its bars.
    func testTheCountdownStandsInTheBarsPlace() throws {
        let controller = makeController(activity: .listening)
        let hyper = controller.view.hyper
        let shown = { hyper.barLayers.filter { $0.opacity > 0 }.count }
        let frame = controller.panel.frame
        controller.apply(.countdown(10))
        controller.apply(.level(0.8))
        let ten = hyper.countdownText.path
        XCTAssertNotNil(ten)
        XCTAssertEqual(hyper.countdownText.opacity, 1)
        XCTAssertEqual(shown(), 0, "the voice does not bring the bars back")
        controller.apply(.activity(.handsFree))
        controller.apply(.countdown(9))
        XCTAssertNotEqual(hyper.countdownText.path, ten, "the next second is drawn")
        XCTAssertEqual(shown(), 0)
        let digits = try XCTUnwrap(hyper.countdownText.path).boundingBoxOfPath
        XCTAssertTrue(hyper.countdownText.bounds.contains(digits), "\(digits)")
        XCTAssertGreaterThanOrEqual(hyper.countdownText.frame.minX, hyper.cancelButton.frame.maxX)
        XCTAssertLessThanOrEqual(hyper.countdownText.frame.maxX, hyper.finishButton.frame.minX)
        XCTAssertEqual(hyper.finishButton.opacity, 1)
        XCTAssertEqual(controller.panel.frame, frame)
        let place = hyper.countdownText.frame
        controller.apply(.activity(.working))
        XCTAssertEqual(hyper.countdownText.opacity, 0)
        XCTAssertEqual(shown(), 0, "no bars flash as the digits go")
        XCTAssertEqual(hyper.countdownText.frame, place, "the digits fade where they stood")
        controller.apply(.countdown(8))
        XCTAssertEqual(controller.state.countdown, 0, "late: the dictation has ended")
        controller.apply(.activity(.listening))
        controller.apply(.level(0.4))
        XCTAssertEqual(hyper.countdownText.opacity, 0)
        XCTAssertEqual(shown(), 11)
        controller.apply(.show(false))
    }

    /// #1233 AC-3: Hyper hidden since a hands-free count and shown again on the same second of a
    /// held one: the digits stand where a held count puts them, not where the last one left them.
    func testTheCountdownIsPlacedWhenShownAgainOnTheSameSecond() {
        let held = makeController(activity: .listening)
        held.apply(.countdown(5))
        let place = held.view.hyper.countdownText.frame
        held.apply(.show(false))
        // Hidden during the hands-free count, or once it has ended.
        for ended in [false, true] {
            let controller = makeController(activity: .listening)
            let hyper = controller.view.hyper
            controller.apply(.activity(.handsFree))
            controller.apply(.countdown(5))
            XCTAssertNotEqual(hyper.countdownText.frame, place)
            if ended { controller.apply(.activity(.working)) }
            controller.apply(.show(false))
            controller.apply(.activity(.listening))
            controller.apply(.countdown(5))
            controller.apply(.show(true))
            XCTAssertEqual(hyper.countdownText.opacity, 1)
            XCTAssertEqual(hyper.countdownText.frame, place, "ended before it hid: \(ended)")
            controller.apply(.show(false))
        }
    }

    /// Held (Recording), the same points are plain clicks: there are no buttons.
    func testHeldListeningHasNoButtons() {
        let controller = makeController(activity: .listening)
        click(controller, at: cancelPoint)
        click(controller, at: finishPoint)
        XCTAssertEqual(events.map(\.kind), [.click, .click])
        controller.apply(.show(false))
    }

    /// Held and hands-free are one pill: switching between them changes no mode; leaving them
    /// does, and so does a dictation that starts while a measuring build waits in listening
    /// (review of this change: its made-up voice must stop).
    func testHeldAndHandsFreeAreOnePill() {
        var modes = HyperActivity(base: .alive)
        XCTAssertEqual(modes.activity(.listening), .listening)
        XCTAssertNil(modes.activity(.handsFree), "Locked")
        XCTAssertNil(modes.activity(.listening))
        XCTAssertEqual(modes.activity(.working), .working)
        var spike = HyperActivity(base: .listening)
        XCTAssertEqual(spike.activity(.listening), .listening, "a real dictation in the listening phase")
    }

    /// The C interface's activity byte 5 is hands-free; the event kinds 9 and 10 are what Rust
    /// reads as cancel and finish.
    func testTheBytesAcrossTheInterface() {
        XCTAssertEqual(BubbleActivity(rawValue: 5), .handsFree)
        XCTAssertTrue(BubbleActivity.handsFree.listens)
        XCTAssertEqual(BubbleEventKind.cancel.rawValue, 9)
        XCTAssertEqual(BubbleEventKind.finish.rawValue, 10)
    }
}
