// Spec 391, D-16, R-12, R-46, AC-20: the mark by Hyper's head when something waits. One finite
// moment when something starts to wait, nothing repeating, opacity only with Reduce motion, hidden
// while Hyper is the dictating pill, and the dot's orbit passing behind it while working.
import AppKit
import XCTest

@testable import HyperMeBubble

@MainActor
final class HyperWaitingTests: XCTestCase {
    private func makeHyper(reduceMotion: Bool = false) -> HyperLayer {
        let hyper = HyperLayer(size: 96)
        hyper.frame = CGRect(x: 0, y: 0, width: 96, height: 96)
        hyper.reduceMotion = { reduceMotion }
        return hyper
    }

    private func keys(_ layer: CALayer) -> [String] {
        layerTree(layer).flatMap { $0.animationKeys() ?? [] }.sorted()
    }

    private func animations(_ layer: CALayer) -> [CAAnimation] {
        layerTree(layer).flatMap { l in (l.animationKeys() ?? []).compactMap { l.animation(forKey: $0) } }
    }

    /// Turns the run loop until `done` holds, `timeout` seconds at most (layers on no screen lose
    /// a finished animation when the run loop turns after it ends).
    @discardableResult
    private func turnRunLoop(timeout: Double = 3, until done: () -> Bool) -> Bool {
        CATransaction.flush()
        let end = Date().addingTimeInterval(timeout)
        while !done(), Date() < end { RunLoop.main.run(until: Date().addingTimeInterval(0.02)) }
        return done()
    }

    /// D-16: the raw values are those of `hm_bubble_set_waiting(kind)`, agreed with the behaviour
    /// side on 5 December 2026 (PR 535).
    func testTheKindsAreTheProposedBytes() {
        XCTAssertEqual(HyperWaiting.allCases.map(\.rawValue), [0, 1, 2, 3, 4])
        XCTAssertEqual(HyperWaiting(rawValue: 3), .connector)
        XCTAssertNil(HyperWaiting(rawValue: 5))
    }

    /// R-46: with nothing waiting there is no mark and nothing is attached for it.
    func testNoMarkUntilSomethingWaits() {
        let hyper = makeHyper()
        hyper.setMode(.still, animated: false)
        XCTAssertEqual(hyper.waitingMark, .none)
        XCTAssertEqual(hyper.mark.opacity, 0)
        XCTAssertEqual(keys(hyper), [])
    }

    /// D-16: the mark sits by the head, above the dot, so the orbit while working passes behind
    /// it; its shadow has a path.
    func testTheMarkSitsAboveTheDot() throws {
        let hyper = makeHyper()
        let layers = try XCTUnwrap(hyper.pose.sublayers)
        let markIndex = try XCTUnwrap(layers.firstIndex { $0 === hyper.mark })
        let dotIndex = try XCTUnwrap(layers.firstIndex { $0 === hyper.dotGroup })
        XCTAssertGreaterThan(markIndex, dotIndex)
        XCTAssertEqual(hyper.mark.position, CGPoint(x: 89, y: 22))
        XCTAssertNotNil(hyper.mark.shadowPath)
        XCTAssertEqual(hyper.mark.zPosition, hyper.dotGroup.zPosition)
    }

    /// Each kind has its own icon; the plain dot for anything else is filled, the others stroked. (D-16)
    func testEachKindHasItsIcon() {
        let kinds: [HyperWaiting] = [.task, .meeting, .connector, .other]
        let paths = kinds.map { HyperLayer.markIcon($0).path }
        XCTAssertTrue(paths.allSatisfy { !$0.isEmpty })
        XCTAssertEqual(Set(paths.map { $0.boundingBoxOfPath.debugDescription }).count, 4)
        XCTAssertTrue(HyperLayer.markIcon(.other).filled)
        XCTAssertFalse(HyperLayer.markIcon(.task).filled)
        // Each icon fits inside the disc with room for its edge.
        for path in paths {
            let box = path.boundingBoxOfPath
            XCTAssertLessThanOrEqual(max(abs(box.minX), abs(box.maxX), abs(box.minY), abs(box.maxY)), 5)
        }
    }

    /// R-12: setting what waits never plays the moment. What already waits at start shows at
    /// once and still, with nothing attached. (R-12)
    func testSettingAKindShowsTheMarkStill() {
        let hyper = makeHyper()
        hyper.setMode(.still, animated: false)
        hyper.setWaitingMark(.meeting)
        XCTAssertEqual(keys(hyper), [])
        XCTAssertEqual(hyper.mark.opacity, 1)
        XCTAssertEqual(hyper.markIcon.path, HyperLayer.markIcon(.meeting).path)
    }

    /// R-12, R-46, AC-20: something arriving (Rust's breathe) plays one moment on the mark,
    /// finite and three breaths long; once it ends nothing is left and the mark stays shown.
    func testArrivingPlaysOneFiniteMoment() throws {
        let hyper = makeHyper()
        hyper.setMode(.still, animated: false)
        hyper.setWaitingMark(.meeting)
        hyper.playWaitingMoment()
        XCTAssertEqual(keys(hyper), [HyperEffect.markKey])
        let moment = try XCTUnwrap(hyper.mark.animation(forKey: HyperEffect.markKey))
        XCTAssertEqual(moment.repeatCount, 0)
        XCTAssertTrue(moment.isRemovedOnCompletion)
        XCTAssertEqual(moment.duration, 9.6, accuracy: 0.001)
        // Played fast, the moment ends and removes itself.
        hyper.speed = 100
        XCTAssertTrue(turnRunLoop { keys(hyper).isEmpty }, "left: \(keys(hyper))")
        XCTAssertEqual(hyper.mark.opacity, 1)
    }

    /// The bubble calls both inside a transaction with actions disabled, on every draw: the
    /// moment and the fade out still play (explicit animations), and a repeat changes nothing. (R-12, R-47)
    func testBothWorkWithActionsDisabled() {
        let hyper = makeHyper()
        hyper.setMode(.still, animated: false)
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        hyper.setWaitingMark(.task)
        hyper.playWaitingMoment()
        CATransaction.commit()
        XCTAssertNotNil(hyper.mark.animation(forKey: HyperEffect.markKey) as? CAAnimationGroup, "the moment")
        hyper.mark.removeAllAnimations()
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        hyper.setWaitingMark(.task)
        CATransaction.commit()
        XCTAssertEqual(keys(hyper), [], "the same kind again attaches nothing")
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        hyper.setWaitingMark(.none)
        CATransaction.commit()
        let fade = hyper.mark.animation(forKey: HyperEffect.markKey) as? CABasicAnimation
        XCTAssertEqual(fade?.keyPath, "opacity", "the fade out")
        XCTAssertEqual(hyper.mark.opacity, 0)
        XCTAssertTrue(turnRunLoop { keys(hyper).isEmpty })
    }

    /// The moment needs a mark to play on, and plays nothing while hidden or dictating. (R-12, R-46)
    func testNoMomentWithoutAMarkOrWhileHiddenOrDictating() {
        let hyper = makeHyper()
        hyper.setMode(.still, animated: false)
        hyper.playWaitingMoment()
        XCTAssertEqual(keys(hyper), [], "no mark")
        hyper.setWaitingMark(.task)
        hyper.setMode(.listening, animated: false)
        hyper.playWaitingMoment()
        XCTAssertNil(hyper.mark.animation(forKey: HyperEffect.markKey), "dictating")
        hyper.setMode(.still, animated: false)
        hyper.isHidden = true
        hyper.playWaitingMoment()
        XCTAssertEqual(keys(hyper), [], "hidden")
    }

    /// The moment pops and pulses: its scale goes above 1 and ends at 1; its opacity starts at 0. (R-12)
    func testTheMomentPopsAndSettles() throws {
        let group = HyperEffect.markMoment()
        let scale = try XCTUnwrap(group.animations?.first as? CAKeyframeAnimation)
        let opacity = try XCTUnwrap(group.animations?.last as? CAKeyframeAnimation)
        XCTAssertEqual(scale.keyPath, "transform.scale")
        let values = try XCTUnwrap(scale.values as? [CGFloat])
        XCTAssertEqual(values.first ?? 1, 0, accuracy: 0.001)
        XCTAssertGreaterThan(values.max() ?? 0, 1.1)
        XCTAssertEqual(values.last ?? 0, 1, accuracy: 0.001)
        let shown = try XCTUnwrap(opacity.values as? [CGFloat])
        XCTAssertEqual(shown.first ?? 1, 0, accuracy: 0.001, "it starts unseen")
        XCTAssertEqual(shown.last, 1)
        // Held at exactly 1 once it is all but there: no value just short of it.
        XCTAssertFalse(shown.contains { $0 > 0.99 && $0 < 1 })
    }

    /// From one kind to another the icon changes at once, with no moment; the same kind again
    /// changes nothing. (D-16)
    func testAChangeOfKindSwapsTheIconOnly() {
        let hyper = makeHyper()
        hyper.setMode(.still, animated: false)
        hyper.setWaitingMark(.task)
        hyper.playWaitingMoment()
        hyper.mark.removeAllAnimations()
        hyper.setWaitingMark(.connector)
        XCTAssertEqual(keys(hyper), [], "a change of kind plays no moment")
        XCTAssertEqual(hyper.markIcon.path, HyperLayer.markIcon(.connector).path)
        hyper.setWaitingMark(.connector)
        XCTAssertEqual(keys(hyper), [])
        hyper.setWaitingMark(.other)
        XCTAssertEqual(hyper.markIcon.fillColor, CGColor(srgbRed: 1, green: 1, blue: 1, alpha: 1))
    }

    /// To nothing, the mark fades out (finite) and nothing is left. (R-13, R-46)
    func testNothingWaitingFadesTheMarkOut() {
        let hyper = makeHyper()
        hyper.setMode(.still, animated: false)
        hyper.setWaitingMark(.task)
        hyper.setWaitingMark(.none)
        XCTAssertEqual(hyper.waitingMark, .none)
        XCTAssertEqual(hyper.mark.opacity, 0)
        XCTAssertTrue(animations(hyper).allSatisfy { $0.repeatCount == 0 && $0.duration <= 0.5 })
        XCTAssertTrue(turnRunLoop { keys(hyper).isEmpty })
    }

    /// R-46: with Reduce motion the mark only fades in: no scale, no pulses; then nothing is left.
    func testReduceMotionOnlyFades() throws {
        let hyper = makeHyper(reduceMotion: true)
        hyper.setMode(.still, animated: false)
        hyper.setWaitingMark(.meeting)
        hyper.playWaitingMoment()
        let fade = try XCTUnwrap(hyper.mark.animation(forKey: HyperEffect.markKey) as? CABasicAnimation)
        XCTAssertEqual(fade.keyPath, "opacity")
        XCTAssertEqual(keys(hyper), [HyperEffect.markKey])
        XCTAssertTrue(CATransform3DIsIdentity(hyper.mark.transform))
        XCTAssertTrue(turnRunLoop { keys(hyper).isEmpty })
    }

    /// AC-20: waiting alive with the mark adds no repeating animation: exactly alive's loops
    /// remain once the moment ends.
    func testTheMarkAddsNoRepeatingAnimation() {
        let hyper = makeHyper()
        hyper.setMode(.alive, animated: false)
        hyper.setWaitingMark(.task)
        hyper.playWaitingMoment()
        let repeating = animations(hyper).filter { $0.repeatCount == .infinity }
        XCTAssertEqual(repeating.count, 5, "alive's breath, blink, float, sway and hands only")
        XCTAssertEqual(hyper.mark.animation(forKey: HyperEffect.markKey)?.repeatCount, 0)
        hyper.setMode(.still, animated: false)
    }

    /// While Hyper is the dictating pill the mark is hidden, and a moment under way is cleared;
    /// it is back when Hyper stands up to work, stays while working (the orbit passes behind it),
    /// and stays for done and error.
    func testTheMarkFollowsTheModes() {
        let hyper = makeHyper()
        hyper.setMode(.alive, animated: false)
        hyper.setWaitingMark(.meeting)
        hyper.playWaitingMoment()
        hyper.setMode(.listening, animated: true)
        XCTAssertNil(hyper.mark.animation(forKey: HyperEffect.markKey), "the pill clears the moment")
        XCTAssertEqual(hyper.mark.opacity, 0)
        hyper.setMode(.working, animated: false)
        XCTAssertEqual(hyper.mark.opacity, 1)
        XCTAssertNotNil(hyper.dotGroup.animation(forKey: HyperEffect.orbitKey))
        for mode in [HyperMode.done, .error, .still] {
            hyper.setMode(mode, animated: false)
            XCTAssertEqual(hyper.mark.opacity, 1, "\(mode)")
        }
        hyper.setMode(.still, animated: false)
    }

    /// What waits, set while Hyper is the pill or hidden, is kept: the mark shows when Hyper
    /// stands up (or is shown) again, with nothing attached for it; going to nothing while hidden
    /// attaches no fade. (R-46, D-16)
    func testAKindSetWhileDictatingOrHiddenIsKept() {
        let hyper = makeHyper()
        hyper.setMode(.listening, animated: false)
        hyper.setWaitingMark(.task)
        XCTAssertEqual(hyper.mark.opacity, 0)
        hyper.setMode(.still, animated: false)
        XCTAssertEqual(hyper.mark.opacity, 1)

        let hidden = makeHyper()
        hidden.setMode(.still, animated: false)
        hidden.isHidden = true
        hidden.setWaitingMark(.connector)
        XCTAssertEqual(hidden.mark.opacity, 1)
        hidden.setWaitingMark(.none)
        XCTAssertEqual(keys(hidden), [])
    }

    /// Review of PR 534: a kind set again while the mark fades out does not flicker: the fade is
    /// removed and the mark shows still. (D-16)
    func testAKindBackDuringTheFadeOutShowsStill() {
        let hyper = makeHyper()
        hyper.setMode(.still, animated: false)
        hyper.setWaitingMark(.task)
        hyper.setWaitingMark(.none)
        XCTAssertNotNil(hyper.mark.animation(forKey: HyperEffect.markKey), "the fade out")
        hyper.setWaitingMark(.task)
        XCTAssertEqual(keys(hyper), [])
        XCTAssertEqual(hyper.mark.opacity, 1)
    }

    /// A moment under way, then nothing waiting: only the finite fade out is left (from what is on
    /// screen), and then nothing. (R-13, R-46)
    func testNothingWaitingDuringAMomentLeavesOnlyTheFade() throws {
        let hyper = makeHyper()
        hyper.setMode(.still, animated: false)
        hyper.setWaitingMark(.meeting)
        hyper.playWaitingMoment()
        hyper.setWaitingMark(.none)
        XCTAssertEqual(keys(hyper), [HyperEffect.markKey])
        let fade = try XCTUnwrap(hyper.mark.animation(forKey: HyperEffect.markKey) as? CABasicAnimation)
        XCTAssertEqual(fade.keyPath, "opacity")
        XCTAssertEqual(fade.toValue as? Float, 0)
        XCTAssertLessThanOrEqual(fade.duration, 0.25)
        XCTAssertTrue(turnRunLoop { keys(hyper).isEmpty })
    }

    /// R-46: Reduce motion turned on in the middle of the moment ends it; the mark stays, still.
    func testReduceMotionTurnedOnEndsTheMoment() {
        let hyper = makeHyper()
        var reduce = false
        hyper.reduceMotion = { reduce }
        hyper.setMode(.alive, animated: false)
        hyper.setWaitingMark(.task)
        hyper.playWaitingMoment()
        XCTAssertNotNil(hyper.mark.animation(forKey: HyperEffect.markKey))
        reduce = true
        NSWorkspace.shared.notificationCenter.post(
            name: NSWorkspace.accessibilityDisplayOptionsDidChangeNotification, object: NSWorkspace.shared)
        let flushed = expectation(description: "main queue flushed")
        DispatchQueue.main.async { flushed.fulfill() }
        wait(for: [flushed], timeout: 5)
        XCTAssertNil(hyper.mark.animation(forKey: HyperEffect.markKey))
        XCTAssertEqual(hyper.mark.opacity, 1)
        hyper.setMode(.still, animated: false)
    }

    /// Review of PR 534 (D-16): the right hand raised for a sheet straight above clears the mark
    /// by at least 3 units in the held pose (before the alive float, which only lowers it).
    func testTheRaisedHandClearsTheMark() {
        let hyper = makeHyper()
        hyper.setMode(.alive, animated: false)
        hyper.setPanel(.above, animated: false)
        let hand = hyper.handLayers[1]
        let gap = hypot(hand.position.x - hyper.mark.position.x, hand.position.y - hyper.mark.position.y)
            - hand.bounds.width / 2 - 8.2
        XCTAssertGreaterThanOrEqual(gap, 3, "gap \(gap)")
        hyper.setMode(.still, animated: false)
    }

    /// Review of PR 534 (D-16, R-46): done's spark plays by the head on the right with no mark,
    /// and mirrored on the left while the mark shows there, so it never lands on it.
    func testTheSparkKeepsClearOfTheMark() {
        let hyper = makeHyper()
        hyper.setMode(.still, animated: false)
        hyper.setMode(.done, animated: true)
        XCTAssertEqual(hyper.spark.position, CGPoint(x: 97, y: 30))
        XCTAssertTrue(CATransform3DIsIdentity(hyper.spark.sublayerTransform))
        hyper.setMode(.still, animated: false)
        hyper.setWaitingMark(.task)
        hyper.setMode(.done, animated: true)
        XCTAssertNotNil(hyper.spark.animation(forKey: HyperEffect.sparkKey))
        XCTAssertEqual(hyper.spark.position, CGPoint(x: 23, y: 30))
        XCTAssertEqual(hyper.spark.sublayerTransform.m11, -1)
        hyper.setMode(.still, animated: false)
    }
}
