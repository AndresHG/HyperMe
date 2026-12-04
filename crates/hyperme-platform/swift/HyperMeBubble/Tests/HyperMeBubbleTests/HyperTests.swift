// Spec 391, the Hyper spike (docs/research/2026-12-03-companion-avatar.md, "How Hyper is built"):
// Hyper's Core Animation layers and its three measured modes. R-46 and AC-20: nothing animates at
// rest when still; alive is repeating animations only; dictating morphs into the recording pill
// and follows the voice level.
import AppKit
import XCTest

@testable import HyperMeBubble

@MainActor
final class HyperTests: XCTestCase {
    private func makeHyper(size: CGFloat = 120) -> HyperLayer {
        let hyper = HyperLayer(size: size)
        hyper.frame = CGRect(x: 0, y: 0, width: size, height: size)
        return hyper
    }

    private func animations(_ layer: CALayer) -> [String] {
        var keys = layer.animationKeys() ?? []
        layer.sublayers?.forEach { keys += animations($0) }
        return keys
    }

    /// R-46, AC-20: still, nothing animates, before or after a mode round trip.
    func testStillAnimatesNothing() {
        let hyper = makeHyper()
        hyper.setMode(.still, animated: false)
        XCTAssertEqual(animations(hyper), [])
        hyper.setMode(.alive, animated: false)
        hyper.setMode(.still, animated: false)
        XCTAssertEqual(animations(hyper), [])
    }

    /// Alive: only repeating animations (breath, blink, the dot, scarf, hands), run by Core
    /// Animation, so HyperMe does no work per frame.
    func testAliveIsRepeatingAnimationsOnly() {
        let hyper = makeHyper()
        hyper.reduceMotion = { false }
        hyper.setMode(.alive, animated: false)
        let all = hyper.allSublayers().flatMap { layer in
            (layer.animationKeys() ?? []).compactMap { layer.animation(forKey: $0) }
        }
        XCTAssertGreaterThanOrEqual(all.count, 5)
        XCTAssertTrue(all.allSatisfy { $0.repeatCount == .infinity })
        XCTAssertFalse(hyper.levelTimerRunning)
    }

    /// The system tells the workspace's notification center that an accessibility display option
    /// changed (the notification Hyper listens to while alive). Hyper hears it on the main queue,
    /// so this waits for a block queued after it: the observers' blocks have run by then.
    private func postDisplayOptionsChanged(fromBackground: Bool = false) {
        let post: @Sendable () -> Void = {
            NSWorkspace.shared.notificationCenter.post(
                name: NSWorkspace.accessibilityDisplayOptionsDidChangeNotification,
                object: NSWorkspace.shared)
        }
        if fromBackground {
            let done = expectation(description: "posted")
            let t = Thread { post(); done.fulfill() }
            t.start()
            wait(for: [done], timeout: 5)
        } else {
            post()
        }
        let flushed = expectation(description: "main queue flushed")
        DispatchQueue.main.async { flushed.fulfill() }
        wait(for: [flushed], timeout: 5)
    }

    private let aliveKeys = ["breath", "blink", "float", "sway", "hands"]

    /// R-46, AC-20 (issue 447): with Reduce motion on, alive attaches no repeating animation:
    /// Hyper looks as in still.
    func testAliveWithReduceMotionAttachesNothing() {
        let hyper = makeHyper()
        hyper.reduceMotion = { true }
        hyper.setMode(.alive, animated: false)
        XCTAssertEqual(animations(hyper), [])
    }

    /// R-46, AC-20: turning Reduce motion off while alive attaches the loops; turning it on
    /// again removes them, and a second change to the same state changes nothing.
    func testReduceMotionChangesWhileAlive() {
        let hyper = makeHyper()
        var reduce = true
        hyper.reduceMotion = { reduce }
        hyper.setMode(.alive, animated: false)
        XCTAssertEqual(animations(hyper), [])
        reduce = false
        postDisplayOptionsChanged()
        XCTAssertEqual(animations(hyper).sorted(), aliveKeys.sorted())
        postDisplayOptionsChanged()
        XCTAssertEqual(animations(hyper).sorted(), aliveKeys.sorted(), "no copy is added")
        reduce = true
        postDisplayOptionsChanged()
        XCTAssertEqual(animations(hyper), [])
        hyper.setMode(.still, animated: false)
    }

    /// R-46: turning Reduce motion on removes only the loops: a movement under way finishes.
    func testReduceMotionKeepsAMovementUnderWay() {
        let hyper = makeHyper()
        var reduce = false
        hyper.reduceMotion = { reduce }
        hyper.setMode(.alive, animated: false)
        // A movement under way. Kept on completion, because Core Animation drops a finished
        // animation on a layer that is on no screen as soon as the run loop turns.
        let movement = CABasicAnimation(keyPath: "transform.rotation.z")
        movement.toValue = 0.1
        movement.duration = 100
        movement.isRemovedOnCompletion = false
        hyper.pose.add(movement, forKey: "gesture")
        reduce = true
        postDisplayOptionsChanged()
        XCTAssertEqual(animations(hyper), ["gesture"])
        hyper.setMode(.still, animated: false)
    }

    /// R-46: the setting is listened to only while alive: still, dictating and the other modes
    /// neither attach loops nor react to it; leaving alive stops the listening.
    func testTheSettingMattersOnlyWhileAlive() {
        let hyper = makeHyper()
        var reduce = true
        hyper.reduceMotion = { reduce }
        for mode in [HyperMode.still, .listening] {
            hyper.setMode(mode, animated: false)
            reduce = false
            postDisplayOptionsChanged()
            XCTAssertEqual(animations(hyper), [], "\(mode)")
            reduce = true
        }
        reduce = false
        hyper.setMode(.alive, animated: false)
        XCTAssertEqual(animations(hyper).count, 5)
        hyper.setMode(.listening, animated: false)
        XCTAssertEqual(animations(hyper), [])
        postDisplayOptionsChanged()
        XCTAssertEqual(animations(hyper), [], "no longer listening once not alive")
        hyper.setMode(.still, animated: false)
        postDisplayOptionsChanged()
        XCTAssertEqual(animations(hyper), [])
    }

    /// R-46: dictating and the mode changes work as before with Reduce motion on.
    func testModesStillWorkWithReduceMotion() {
        let hyper = makeHyper()
        hyper.reduceMotion = { true }
        hyper.setMode(.alive, animated: false)
        hyper.setMode(.listening, animated: false)
        XCTAssertEqual(hyper.bars.opacity, 1)
        XCTAssertEqual(hyper.face.opacity, 0)
        hyper.setMode(.alive, animated: false)
        XCTAssertEqual(hyper.face.opacity, 1)
        XCTAssertEqual(animations(hyper), [])
    }

    /// R-46: the system may post the notification from any thread; Hyper changes on the main one.
    func testAPostFromAnotherThreadIsHandledOnMain() {
        let hyper = makeHyper()
        var reduce = true
        hyper.reduceMotion = { reduce }
        hyper.setMode(.alive, animated: false)
        reduce = false
        postDisplayOptionsChanged(fromBackground: true)
        XCTAssertEqual(animations(hyper).count, 5)
        hyper.setMode(.still, animated: false)
    }

    /// R-46: a Hyper that is gone while alive is not kept alive by its listening to the setting.
    func testListeningDoesNotKeepHyperAlive() {
        weak var gone: HyperLayer?
        autoreleasepool {
            let hyper = makeHyper()
            hyper.reduceMotion = { false }
            hyper.setMode(.alive, animated: false)
            gone = hyper
        }
        CATransaction.flush()
        RunLoop.main.run(until: Date().addingTimeInterval(0.01))
        XCTAssertNil(gone)
        postDisplayOptionsChanged()  // delivered to nobody; must not crash
    }

    /// Dictating (owner, 3 December 2026): the recording pill in Hyper's glass, the violet dot on
    /// the left, no trails, no face, the bars showing.
    func testDictatingIsTheRecordingPill() {
        let hyper = makeHyper()
        hyper.setMode(.listening, animated: false)
        XCTAssertEqual(hyper.body.frame, CGRect(x: 8, y: 40, width: 104, height: 40))
        XCTAssertEqual(hyper.body.cornerRadius, 20)
        XCTAssertLessThan(hyper.dotGroup.position.x, 40)
        XCTAssertEqual(hyper.face.opacity, 0)
        XCTAssertEqual(hyper.trails.opacity, 0)
        XCTAssertEqual(hyper.hands.opacity, 0)
        XCTAssertEqual(hyper.bars.opacity, 1)
        hyper.setMode(.still, animated: false)
        XCTAssertEqual(hyper.body.frame, CGRect(x: 32, y: 28, width: 56, height: 74))
        XCTAssertEqual(hyper.bars.opacity, 0)
        XCTAssertEqual(hyper.face.opacity, 1)
    }

    /// Dictating is bars (owner, 4 December 2026, "B. Bars"): eleven rounded bars beside the dot;
    /// louder is taller, silence is short, and the dot pulses with the voice.
    func testTheLevelMovesTheBars() {
        let hyper = makeHyper()
        hyper.setMode(.listening, animated: false)
        XCTAssertEqual(hyper.barLayers.count, 11)
        hyper.setLevel(0)
        let quiet = hyper.barLayers.map(\.bounds.height).max()!
        let quietDot = hyper.dotGroup.transform.m11
        hyper.setLevel(1)
        let loud = hyper.barLayers.map(\.bounds.height).max()!
        XCTAssertGreaterThan(loud, quiet * 2.5)
        XCTAssertLessThanOrEqual(loud, 30)
        XCTAssertGreaterThan(hyper.dotGroup.transform.m11, quietDot)
        // Every bar sits right of the dot, inside the pill, centred on its middle line.
        for bar in hyper.barLayers {
            XCTAssertGreaterThan(bar.frame.minX, 40)
            XCTAssertLessThan(bar.frame.maxX, 104)
            XCTAssertEqual(bar.frame.midY, 60, accuracy: 0.01)
        }
    }

    /// Leaving dictation stops everything that ran for it.
    func testLeavingDictationStopsTheLevel() {
        let hyper = makeHyper()
        hyper.setMode(.listening, animated: false)
        hyper.startFakeLevel()
        XCTAssertTrue(hyper.levelTimerRunning)
        hyper.setMode(.still, animated: false)
        XCTAssertFalse(hyper.levelTimerRunning)
        XCTAssertEqual(animations(hyper), [])
    }

    /// Hover waves once: a finite animation, and none while dictating.
    func testHoverWavesOnce() {
        let hyper = makeHyper()
        hyper.setMode(.still, animated: false)
        hyper.wave()
        let waves = hyper.allSublayers().compactMap { $0.animation(forKey: "wave") }
        XCTAssertEqual(waves.count, 1)
        XCTAssertEqual(waves.first?.repeatCount, 0)
        hyper.setMode(.listening, animated: false)
        hyper.allSublayers().forEach { $0.removeAllAnimations() }
        hyper.wave()
        XCTAssertEqual(animations(hyper), [])
    }

    /// Review of PR 429: a dictation's activity against the waiting mode, as the spike follows it.
    func testListeningThenWorkingOrIdleReturnsToTheBase() {
        for end in [BubbleActivity.working, .idle] {
            var modes = HyperActivity()
            XCTAssertEqual(modes.wait(.alive), .alive)
            XCTAssertEqual(modes.activity(.listening), .listening)
            XCTAssertEqual(modes.activity(end), .alive)
            XCTAssertEqual(modes.activity(.idle), nil, "idle after working changes nothing")
        }
    }

    /// Recording then Locked (hands-free) enters listening once.
    func testRecordingThenLockedEntersOnce() {
        var modes = HyperActivity()
        XCTAssertEqual(modes.activity(.listening), .listening)
        XCTAssertEqual(modes.activity(.listening), nil)
        XCTAssertEqual(modes.shown, .listening)
    }

    /// Working or idle with no dictation listening changes nothing.
    func testWorkingOrIdleWithoutListeningChangesNothing() {
        var modes = HyperActivity()
        XCTAssertEqual(modes.activity(.working), nil)
        XCTAssertEqual(modes.activity(.idle), nil)
        XCTAssertEqual(modes.shown, .still)
    }

    /// A phase that starts mid-dictation is kept, and shown when the dictation ends.
    func testAPhaseMidDictationWaitsForItsEnd() {
        var modes = HyperActivity()
        _ = modes.activity(.listening)
        XCTAssertEqual(modes.wait(.alive), nil)
        XCTAssertEqual(modes.shown, .listening)
        XCTAssertEqual(modes.activity(.working), .alive)
        XCTAssertEqual(modes.shown, .alive)
    }

    /// Every part is drawn at the screen's scale, and follows a change of scale.
    func testEveryPartFollowsTheScale() {
        let hyper = makeHyper()
        hyper.setContentsScale(3)
        XCTAssertTrue(hyper.allSublayers().allSatisfy { $0.contentsScale == 3 })
    }

    /// The copies Core Animation makes for drawing carry no parts of their own.
    func testACopyBuildsNoParts() {
        let hyper = makeHyper()
        let copy = HyperLayer(layer: hyper)
        XCTAssertNil(copy.sublayers)
    }

    /// Waiting (owner, 4 December 2026): now and then one small movement, finite and additive.
    func testEachSmallMovementIsOneShort() {
        for kind in HyperGesture.allCases {
            let hyper = makeHyper()
            hyper.setMode(.still, animated: false)
            hyper.gesture(kind)
            let a = hyper.pose.animation(forKey: "gesture")
            XCTAssertNotNil(a, "\(kind)")
            XCTAssertEqual(a?.repeatCount, 0)
            XCTAssertLessThanOrEqual(a?.duration ?? 9, 1.5)
            XCTAssertTrue((a as? CAPropertyAnimation)?.isAdditive ?? false)
        }
    }

    /// Between movements nothing is attached: one timer that fires once, and still stays still.
    func testBetweenMovementsNothingRuns() {
        let hyper = makeHyper()
        hyper.setMode(.still, animated: false)
        hyper.idleGestures = true
        XCTAssertTrue(hyper.gestureScheduled)
        XCTAssertEqual(animations(hyper), [])
        hyper.idleGestures = false
        XCTAssertFalse(hyper.gestureScheduled)
    }

    /// Never while dictating; waiting again schedules the next one.
    func testNoMovementWhileDictating() {
        let hyper = makeHyper()
        hyper.reduceMotion = { false }
        hyper.idleGestures = true
        hyper.setMode(.listening, animated: false)
        XCTAssertFalse(hyper.gestureScheduled)
        hyper.gesture(.hop)
        XCTAssertNil(hyper.pose.animation(forKey: "gesture"))
        hyper.setMode(.alive, animated: false)
        XCTAssertTrue(hyper.gestureScheduled)
        hyper.idleGestures = false
    }

    /// With Reduce motion the movement is skipped when it falls due, and the next is scheduled.
    /// The timers are fired by hand (a 1000 s interval never fires on its own), so no test
    /// depends on how fast the machine is (CI's macOS runner, 4 December 2026).
    func testReduceMotionSkipsTheMovement() {
        let hyper = makeHyper()
        hyper.setMode(.still, animated: false)
        hyper.reduceMotion = { true }
        hyper.gestureInterval = 1000...1000
        hyper.idleGestures = true
        hyper.gestureTimer?.fire()
        XCTAssertEqual(hyper.gesturesPlayed, 0)
        XCTAssertTrue(hyper.gestureScheduled)
        var told: [HyperGesture] = []
        hyper.onGesture = { told.append($0) }
        hyper.reduceMotion = { false }
        hyper.gestureTimer?.fire()
        XCTAssertEqual(hyper.gesturesPlayed, 1)
        XCTAssertEqual(told.count, 1, "each movement that plays is told")
        XCTAssertTrue(hyper.gestureScheduled, "the next one is scheduled")
        hyper.idleGestures = false
    }

    /// Review of PR 440: mode changes in quick succession leave one live timer, so one movement:
    /// every timer replaced is invalidated, and firing them all plays exactly one.
    func testQuickModeChangesPlayOneMovement() {
        let hyper = makeHyper()
        hyper.reduceMotion = { false }
        hyper.gestureInterval = 1000...1000
        hyper.idleGestures = true
        var timers: [Timer] = []
        for mode in [HyperMode.alive, .still, .alive, .still, .alive] {
            hyper.setMode(mode, animated: false)
            if let timer = hyper.gestureTimer { timers.append(timer) }
        }
        XCTAssertEqual(timers.count, 5)
        XCTAssertEqual(timers.filter(\.isValid).count, 1, "only the last timer is live")
        XCTAssertTrue(timers.last!.isValid)
        let live = timers.last!
        timers.forEach { $0.fire() }
        XCTAssertEqual(hyper.gesturesPlayed, 1)
        XCTAssertFalse(live.isValid)
        hyper.idleGestures = false
    }

    /// Review of PR 440: a hidden Hyper makes no movement, and keeps the next one scheduled.
    func testNoMovementWhileHidden() {
        let hyper = makeHyper()
        hyper.isHidden = true
        hyper.reduceMotion = { false }
        hyper.gestureInterval = 1000...1000
        hyper.idleGestures = true
        hyper.gestureTimer?.fire()
        XCTAssertEqual(hyper.gesturesPlayed, 0)
        XCTAssertTrue(hyper.gestureScheduled)
        hyper.idleGestures = false
    }

    /// Hyper leans and shakes on its feet: the pose pivots at y 102 of 120, where it stands.
    func testMovementsPivotOnTheFeet() {
        let hyper = makeHyper()
        XCTAssertEqual(hyper.pose.anchorPoint.y, 102.0 / 120, accuracy: 0.0001)
        XCTAssertEqual(hyper.pose.anchorPoint.x, 0.5)
        XCTAssertEqual(hyper.pose.frame.minY, 0, accuracy: 0.0001)
        XCTAssertEqual(hyper.pose.frame.height, 120, accuracy: 0.0001)
        XCTAssertEqual(hyper.body.frame.maxY, 102)
    }

    /// Review of PR 440: a new dictation starts from silence, not the last one's level.
    func testANewDictationStartsQuiet() {
        let hyper = makeHyper()
        hyper.setMode(.listening, animated: false)
        hyper.setLevel(0)
        let quiet = hyper.barLayers.map(\.bounds.height).max()!
        hyper.setLevel(1)
        hyper.setMode(.still, animated: false)
        hyper.setMode(.listening, animated: false)
        XCTAssertLessThanOrEqual(hyper.barLayers.map(\.bounds.height).max()!, quiet + 0.001)
    }

    /// Review of PR 440: a Hyper that is gone is not kept alive by its movement timer.
    func testTheTimerDoesNotKeepHyperAlive() {
        weak var gone: HyperLayer?
        autoreleasepool {
            let hyper = makeHyper()
            hyper.idleGestures = true
            gone = hyper
        }
        // Core Animation's implicit transaction holds changed layers until it commits.
        CATransaction.flush()
        RunLoop.main.run(until: Date().addingTimeInterval(0.01))
        XCTAssertNil(gone)
    }
}
