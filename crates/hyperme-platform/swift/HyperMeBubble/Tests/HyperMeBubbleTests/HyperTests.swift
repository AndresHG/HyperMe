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

    /// R-46: the setting is listened to only while something depends on it (alive's loops,
    /// working's orbit, the small movements' timer): still and dictating without small movements
    /// neither attach loops nor react to it; leaving alive stops the listening.
    func testTheSettingIsHeardOnlyWhileSomethingDependsOnIt() {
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
        hyper.reduceMotion = { false }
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

    /// R-51, the owner on 4 December 2026 ("when we are dictating, we should change the purple
    /// ball to red one"): the dot is red, the recording red, while Hyper is the recording pill, and
    /// violet in every other mode; its core and glow both change.
    func testTheDotIsRedOnlyWhileDictating() {
        let hyper = makeHyper()
        for mode in [HyperMode.still, .alive, .listening, .working, .done, .error, .still] {
            hyper.setMode(mode, animated: false)
            let red = mode == .listening
            XCTAssertEqual(hyper.dotCore.colors as? [CGColor], red ? HyperLayer.redDot : HyperLayer.violetDot, "\(mode)")
            XCTAssertEqual(hyper.dotGlow.colors as? [CGColor], red ? HyperLayer.redGlow : HyperLayer.violetGlow, "\(mode)")
        }
        XCTAssertEqual(HyperLayer.redDot[2], CGColor(srgbRed: 1, green: 0x4d / 255.0, blue: 0x4f / 255.0, alpha: 1),
                       "the pill's recording red, --color-recording #ff4d4f")
    }

    /// R-51: the dot's colour blends during the morph into and out of the pill, finite, from the
    /// colours it leaves to the ones it takes, and nothing of it stays attached; a pose change
    /// that keeps the colour (the panel, working) blends nothing; with Reduce motion the colour
    /// changes at once under the fade. What cannot be read off screen is the in-flight case: a
    /// second change replacing a blend under way, which starts from the presentation layer's
    /// colours (none on no screen, and Core Animation drops a second animated change's
    /// animations there at once). It is covered by `dotColourBlend`, which takes the start
    /// colours, tested with colours part-way between the two; each case below uses a fresh Hyper.
    func testTheDotsColourBlendsOnlyDuringTheMorph() {
        func blends(from start: HyperMode, to next: HyperMode, panel: HyperPanel? = nil) -> [CABasicAnimation] {
            let hyper = makeHyper()
            hyper.reduceMotion = { false }
            hyper.setMode(start, animated: false)
            hyper.setPanel(panel, animated: false)
            hyper.setMode(next, animated: true)
            let found = [hyper.dotCore, hyper.dotGlow].compactMap {
                $0.animation(forKey: HyperLayer.dotColourKey) as? CABasicAnimation
            }
            XCTAssertTrue(turnRunLoop { hyper.dotCore.animation(forKey: HyperLayer.dotColourKey) == nil
                && hyper.dotGlow.animation(forKey: HyperLayer.dotColourKey) == nil }, "nothing stays attached")
            return found
        }
        let cases: [(HyperMode, HyperMode, [[CGColor]], [[CGColor]])] = [
            (.still, .listening, [HyperLayer.violetDot, HyperLayer.violetGlow], [HyperLayer.redDot, HyperLayer.redGlow]),
            (.listening, .alive, [HyperLayer.redDot, HyperLayer.redGlow], [HyperLayer.violetDot, HyperLayer.violetGlow]),
            (.listening, .working, [HyperLayer.redDot, HyperLayer.redGlow], [HyperLayer.violetDot, HyperLayer.violetGlow]),
        ]
        for (start, next, from, to) in cases {
            let found = blends(from: start, to: next)
            XCTAssertEqual(found.count, 2, "\(start) to \(next): core and glow")
            for (i, blend) in found.enumerated() {
                XCTAssertEqual(blend.repeatCount, 0)
                XCTAssertEqual(blend.duration, 0.35, accuracy: 0.001, "the morph's length")
                XCTAssertEqual(blend.fromValue as? [CGColor], from[i], "\(start) to \(next): from")
                XCTAssertEqual(blend.toValue as? [CGColor], to[i], "\(start) to \(next): to")
            }
        }
        XCTAssertTrue(blends(from: .alive, to: .working).isEmpty, "violet to violet: no blend")
        XCTAssertTrue(blends(from: .still, to: .alive, panel: .above).isEmpty, "with the panel: no blend")

        // In flight: the blend starts from whatever colours it is given (on screen, the
        // presentation layer's), not from a fixed palette.
        let between = zip(HyperLayer.violetDot, HyperLayer.redDot).map { a, b in
            CGColor(srgbRed: (a.components![0] + b.components![0]) / 2, green: (a.components![1] + b.components![1]) / 2,
                    blue: (a.components![2] + b.components![2]) / 2, alpha: 1)
        }
        let blend = HyperLayer.dotColourBlend(from: between, to: HyperLayer.violetDot)
        XCTAssertEqual(blend.fromValue as? [CGColor], between)
        XCTAssertEqual(blend.toValue as? [CGColor], HyperLayer.violetDot)
        XCTAssertEqual(blend.keyPath, "colors")

        // A change without the morph ends a blend under way.
        let cut = makeHyper()
        cut.reduceMotion = { false }
        cut.setMode(.listening, animated: true)
        XCTAssertNotNil(cut.dotCore.animation(forKey: HyperLayer.dotColourKey))
        cut.setMode(.alive, animated: false)
        XCTAssertNil(cut.dotCore.animation(forKey: HyperLayer.dotColourKey))
        XCTAssertNil(cut.dotGlow.animation(forKey: HyperLayer.dotColourKey))
        XCTAssertEqual(cut.dotCore.colors as? [CGColor], HyperLayer.violetDot)

        let reduced = makeHyper()
        reduced.reduceMotion = { true }
        reduced.setMode(.listening, animated: true)
        XCTAssertNil(reduced.dotCore.animation(forKey: HyperLayer.dotColourKey))
        XCTAssertEqual(reduced.dotCore.colors as? [CGColor], HyperLayer.redDot)
        XCTAssertNotNil(reduced.animation(forKey: HyperEffect.fadeKey), "the colour comes with the fade")
    }

    /// R-46, R-51, AC-22: each activity from Rust has its own mode; idle is the waiting mode,
    /// `bubbleWaitingMode` in the bubble, for either value the owner may choose (alive or still).
    func testEachActivityHasItsMode() {
        XCTAssertEqual(HyperActivity().base, bubbleWaitingMode)
        let expected: [(BubbleActivity, HyperMode)] = [
            (.listening, .listening), (.working, .working), (.done, .done), (.error, .error),
        ]
        for waiting in [HyperMode.alive, .still] {
            for (activity, mode) in expected {
                var modes = HyperActivity(base: waiting)
                XCTAssertEqual(modes.shown, waiting)
                XCTAssertEqual(modes.activity(activity), mode, "\(activity)")
                XCTAssertEqual(modes.shown, mode)
                XCTAssertEqual(modes.activity(.idle), waiting, "back to waiting after \(activity)")
            }
        }
    }

    /// R-51, AC-22: a dictation in the order Rust sends it: Recording then Locked (listening
    /// once), working, done or error, then idle back to waiting. Swift only follows.
    func testADictationInRustsOrder() {
        for end in [BubbleActivity.done, .error] {
            var modes = HyperActivity(base: .alive)
            XCTAssertEqual(modes.activity(.listening), .listening, "Recording")
            XCTAssertNil(modes.activity(.listening), "Locked changes nothing")
            XCTAssertEqual(modes.activity(.working), .working)
            XCTAssertEqual(modes.activity(end), end == .done ? .done : .error)
            XCTAssertEqual(modes.activity(.idle), .alive)
            XCTAssertNil(modes.activity(.idle), "idle twice changes nothing")
        }
        // A cancelled dictation goes straight back to waiting.
        var modes = HyperActivity(base: .alive)
        _ = modes.activity(.listening)
        XCTAssertEqual(modes.activity(.idle), .alive)
    }

    /// A waiting mode set mid-dictation (the spike's phases) is kept and shown at the next idle.
    func testAWaitingModeMidDictationWaitsForIdle() {
        var modes = HyperActivity()
        XCTAssertEqual(modes.wait(.still), .still)
        _ = modes.activity(.listening)
        XCTAssertNil(modes.wait(.alive))
        XCTAssertEqual(modes.shown, .listening)
        XCTAssertEqual(modes.activity(.working), .working)
        XCTAssertNil(modes.wait(.still))
        XCTAssertEqual(modes.activity(.idle), .still)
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
        hyper.reduceMotion = { false }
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

    /// R-46, issue 464: with Reduce motion no movement timer is armed at all; turning the setting
    /// off arms one, and turning it on again disarms it. The timers are fired by hand (a 1000 s
    /// interval never fires on its own), so no test depends on how fast the machine is (CI's macOS
    /// runner, 4 December 2026).
    func testReduceMotionArmsNoMovementTimer() {
        let hyper = makeHyper()
        var reduce = true
        hyper.reduceMotion = { reduce }
        hyper.setMode(.still, animated: false)
        hyper.gestureInterval = 1000...1000
        hyper.idleGestures = true
        XCTAssertFalse(hyper.gestureScheduled)
        XCTAssertTrue(hyper.listeningForReduceMotion, "the setting is heard while movements are on")
        reduce = false
        postDisplayOptionsChanged()
        XCTAssertTrue(hyper.gestureScheduled)
        var told: [HyperGesture] = []
        hyper.onGesture = { told.append($0) }
        hyper.gestureTimer?.fire()
        XCTAssertEqual(hyper.gesturesPlayed, 1)
        XCTAssertEqual(told.count, 1, "each movement that plays is told")
        XCTAssertTrue(hyper.gestureScheduled, "the next one is scheduled")
        reduce = true
        postDisplayOptionsChanged()
        XCTAssertFalse(hyper.gestureScheduled)
        hyper.idleGestures = false
        XCTAssertFalse(hyper.listeningForReduceMotion)
    }

    /// R-46: a movement whose timer was armed before Reduce motion came on is still skipped when
    /// it falls due.
    func testAMovementDueUnderReduceMotionIsSkipped() {
        let hyper = makeHyper()
        var reduce = false
        hyper.reduceMotion = { reduce }
        hyper.gestureInterval = 1000...1000
        hyper.idleGestures = true
        let timer = hyper.gestureTimer
        reduce = true
        timer?.fire()
        XCTAssertEqual(hyper.gesturesPlayed, 0)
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
            hyper.reduceMotion = { false }
            hyper.idleGestures = true
            gone = hyper
        }
        // Core Animation's implicit transaction holds changed layers until it commits.
        CATransaction.flush()
        RunLoop.main.run(until: Date().addingTimeInterval(0.01))
        XCTAssertNil(gone)
    }

    // MARK: Round five: volume, working, done, error, the panel (owner, 4 December 2026)

    private func allAnimations(_ hyper: HyperLayer) -> [(layer: CALayer, key: String, animation: CAAnimation)] {
        hyper.allSublayers().flatMap { layer in
            (layer.animationKeys() ?? []).compactMap { key in layer.animation(forKey: key).map { (layer, key, $0) } }
        }
    }

    /// Turns the run loop until `done` holds, 3 s at most, and says whether it did. Hyper's layers
    /// are on no screen, so Core Animation removes a finished animation when the run loop turns
    /// after it ends; waiting on that, not on a fixed time, keeps a slow machine from failing.
    @discardableResult
    private func turnRunLoop(until done: () -> Bool, timeout: Double = 3) -> Bool {
        CATransaction.flush()
        let end = Date().addingTimeInterval(timeout)
        while !done(), Date() < end {
            RunLoop.main.run(until: Date().addingTimeInterval(0.02))
        }
        return done()
    }

    /// Waits until Hyper's animations are exactly `keys` (in any order).
    private func waitForAnimations(_ hyper: HyperLayer, _ keys: [String] = []) -> [String] {
        turnRunLoop { animations(hyper).sorted() == keys.sorted() }
        return animations(hyper).sorted()
    }

    /// AC-20, R-46, R-51: a snapshot of the page's pose numbers (docs/ux/hyper-round-5.html,
    /// `POSE`, `WORK.orbit`, `PANEL.above.present` and `PANEL.upleft.present`), copied and checked
    /// against the page by hand on 4 December 2026 (and again by the review of PR 469). It guards
    /// the numbers from drifting; it does not read the page.
    func testThePosesAreThePagesNumbers() {
        XCTAssertEqual(HyperPose.done, HyperPose(tilt: 4, dy: -1.5, happy: 1))
        XCTAssertEqual(
            HyperPose.error, HyperPose(dy: 3, eyeS: 0.62, ly: 2, worry: 1, mSmile: 0, mFlat: 1, dim: 1))
        XCTAssertEqual(
            HyperPose.working,
            HyperPose(tilt: -5, lx: 2.6, ly: -2.6, pitch: 0.35, browUp: 1, mSmile: 0, mFlat: 1, orbit: 1))
        XCTAssertEqual(
            HyperPose.presentAbove, HyperPose(tilt: -2, ly: -2.6, pitch: 0.9, browUp: 0.6, hrx: -4, hry: -40))
        XCTAssertEqual(
            HyperPose.presentUpLeft,
            HyperPose(tilt: -2, lx: -2.6, ly: -2, turn: -0.8, pitch: 0.55, browUp: 0.5, hlx: -5, hly: -37))
        XCTAssertEqual(HyperPose.make(.still, panel: nil), .base)
        XCTAssertEqual(HyperPose.make(.alive, panel: nil), .base)
        XCTAssertEqual(HyperPose.make(.working, panel: nil), .working)
        XCTAssertEqual(HyperPose.make(.done, panel: nil), .done)
        XCTAssertEqual(HyperPose.make(.error, panel: nil), .error)
        XCTAssertEqual(HyperPose.make(.listening, panel: nil).mSmile, 0)
    }

    /// R-46: the panel's direction is an input: up-left and above are the page's poses, up-right
    /// is up-left mirrored, and level or below turn and lift the hand on the panel's side.
    func testThePanelReactionFollowsItsDirection() {
        XCTAssertEqual(HyperPose.present(.above), .presentAbove)
        XCTAssertEqual(HyperPose.present(.upLeft), .presentUpLeft)
        let upRight = HyperPose.present(.upRight)
        XCTAssertEqual(upRight.turn, 0.8, accuracy: 1e-9)
        XCTAssertEqual(upRight.lx, 2.6, accuracy: 1e-9)
        XCTAssertEqual(upRight.tilt, 2, accuracy: 1e-9)
        XCTAssertEqual(upRight.hrx, 5, accuracy: 1e-9)
        XCTAssertEqual(upRight.hry, -37, accuracy: 1e-9)
        XCTAssertEqual(upRight.hly, 0, accuracy: 1e-9)
        // Only the direction counts, not the distance.
        XCTAssertEqual(HyperPose.present(HyperPanel(dx: -300, dy: 300)), .presentUpLeft)
        for (panel, side) in [(HyperPanel.left, CGFloat(-1)), (.right, 1)] {
            let p = HyperPose.present(panel)
            XCTAssertEqual(p.turn.sign == .minus ? -1 : 1, side, "\(panel)")
            XCTAssertLessThan(side < 0 ? p.hly : p.hry, -10, "the hand on the panel's side lifts")
            XCTAssertEqual(side < 0 ? p.hry : p.hly, 0, "the other stays down")
            XCTAssertEqual(p.pitch, 0, accuracy: 1e-9, "level: no looking up")
        }
        XCTAssertLessThan(HyperPose.present(.below).pitch, 0, "below: looks down")
        // In between, the numbers blend: a panel up and a little to the left turns less.
        let near = HyperPose.present(HyperPanel(dx: -0.3, dy: 1))
        XCTAssertLessThan(near.turn, 0)
        XCTAssertGreaterThan(near.turn, HyperPose.presentUpLeft.turn)
    }

    /// R-46: every pose's numbers reach the layers as the page draws them with volume (a sample:
    /// the hands, the face's slide and turn in depth, the highlight against the lean).
    func testThePoseReachesTheLayers() {
        let hyper = makeHyper()
        hyper.reduceMotion = { false }
        hyper.setMode(.alive, animated: false)
        hyper.setPanel(.upLeft, animated: false)
        let p = HyperPose.presentUpLeft
        XCTAssertEqual(hyper.shownPose, p)
        let left = hyper.handLayers[0], right = hyper.handLayers[1]
        XCTAssertEqual(left.position.x, 19 - 5 + p.turn * 4, accuracy: 1e-6)
        XCTAssertEqual(left.position.y, 80 - 37, accuracy: 1e-6)
        XCTAssertEqual(right.position.y, 80, accuracy: 1e-6)
        XCTAssertLessThan(left.bounds.width, right.bounds.width, "turned left, the left hand is farther")
        XCTAssertEqual(hyper.eyes.position.x, 60 + p.turn * 7.5 + p.lx, accuracy: 1e-6)
        XCTAssertLessThan(hyper.face.transform.m34, 0, "a little perspective on the face")
        XCTAssertGreaterThan(hyper.spec.position.x, 45.5, "the highlight slides against a left lean")
        hyper.setPanel(nil, animated: false)
        XCTAssertEqual(hyper.shownPose, .base)
        XCTAssertEqual(hyper.face.transform.m13, 0, "no turn in depth at turn 0")
        XCTAssertEqual(hyper.face.transform.m31, 0)
        XCTAssertEqual(hyper.handLayers[0].position, CGPoint(x: 19, y: 80))
    }

    /// AC-20, R-46: the volume look is still layers: still, after a round trip through every mode,
    /// attaches nothing.
    func testTheVolumeLookAddsNothingAtRest() {
        let hyper = makeHyper()
        hyper.reduceMotion = { false }
        for mode in [HyperMode.alive, .working, .done, .error, .listening, .still] {
            hyper.setMode(mode, animated: false)
        }
        XCTAssertEqual(animations(hyper), [])
        XCTAssertFalse(hyper.listeningForReduceMotion)
        // Parts that make the volume: a contact shadow, a rim, a highlight, the dot's light, the
        // scarf's violet edge.
        XCTAssertNotNil(hyper.rim.mask)
        XCTAssertGreaterThan(hyper.contact.bounds.width, 0)
        XCTAssertGreaterThan(hyper.dotLight.opacity, 0)
        XCTAssertTrue(hyper.trailLayers.allSatisfy { $0.borderWidth > 0 })
    }

    /// R-51: working adds one repeating animation, the dot circling the head; leaving working
    /// removes it.
    func testWorkingIsTheOrbitOnly() {
        let hyper = makeHyper()
        hyper.reduceMotion = { false }
        hyper.setMode(.still, animated: false)
        hyper.setMode(.working, animated: true)
        let repeating = allAnimations(hyper).filter { $0.animation.repeatCount == .infinity }
        XCTAssertEqual(repeating.map(\.key), [HyperEffect.orbitKey])
        XCTAssertTrue(repeating.first?.layer === hyper.dotGroup)
        XCTAssertEqual(hyper.shownPose, .working)
        XCTAssertTrue(hyper.listeningForReduceMotion)
        XCTAssertEqual(
            waitForAnimations(hyper, [HyperEffect.orbitKey]), [HyperEffect.orbitKey],
            "the pose's easing ends; the orbit lasts")
        hyper.setMode(.still, animated: false)
        XCTAssertEqual(animations(hyper), [])
    }

    /// R-51, R-46: with Reduce motion working is a still pose, looking up, the dot at rest; the
    /// orbit follows the setting while working.
    func testWorkingWithReduceMotionIsStill() {
        let hyper = makeHyper()
        var reduce = true
        hyper.reduceMotion = { reduce }
        hyper.setMode(.working, animated: false)
        XCTAssertEqual(animations(hyper), [])
        XCTAssertEqual(hyper.shownPose.pitch, 0.35)
        XCTAssertEqual(hyper.dotGroup.position, CGPoint(x: 60, y: 13))
        reduce = false
        postDisplayOptionsChanged()
        XCTAssertEqual(animations(hyper), [HyperEffect.orbitKey])
        reduce = true
        postDisplayOptionsChanged()
        XCTAssertEqual(animations(hyper), [])
        hyper.setMode(.still, animated: false)
    }

    /// R-46: done plays a hop, the shadow's answer to it and a spark, each finite; nothing is left
    /// once they end, and the pose held is done's.
    func testDoneIsFiniteAndSettles() {
        let hyper = makeHyper()
        hyper.reduceMotion = { false }
        hyper.setMode(.done, animated: true)
        let effects = allAnimations(hyper).filter {
            [HyperEffect.hopKey, HyperEffect.sparkKey].contains($0.key)
        }
        XCTAssertEqual(effects.count, 3, "hop, the shadow under it, the spark")
        XCTAssertTrue(allAnimations(hyper).allSatisfy { $0.animation.repeatCount == 0 && $0.animation.duration <= 1.5 })
        XCTAssertEqual(hyper.shownPose, .done)
        XCTAssertEqual(hyper.happyEyes.opacity, 1)
        XCTAssertEqual(waitForAnimations(hyper), [])
    }

    /// R-46: error plays a short shake and holds the worried pose; nothing is left once it ends.
    func testErrorIsFiniteAndSettles() {
        let hyper = makeHyper()
        hyper.reduceMotion = { false }
        hyper.setMode(.error, animated: true)
        XCTAssertNotNil(hyper.pose.animation(forKey: HyperEffect.shakeKey))
        XCTAssertTrue(allAnimations(hyper).allSatisfy { $0.animation.repeatCount == 0 && $0.animation.duration <= 1.5 })
        XCTAssertEqual(hyper.shownPose, .error)
        XCTAssertLessThan(hyper.dotCore.opacity, 1, "the dot dims")
        XCTAssertEqual(waitForAnimations(hyper), [])
    }

    /// R-46: with Reduce motion done and error (and every change of mode) fade in, with no hop,
    /// spark or shake, and settle into the same still pose.
    func testReduceMotionFadesTheStates() {
        for (mode, pose) in [(HyperMode.done, HyperPose.done), (.error, .error), (.working, .working)] {
            let hyper = makeHyper()
            hyper.reduceMotion = { true }
            hyper.setMode(mode, animated: true)
            XCTAssertEqual(animations(hyper), [HyperEffect.fadeKey], "\(mode)")
            XCTAssertEqual(hyper.shownPose, pose)
            XCTAssertEqual(waitForAnimations(hyper), [], "\(mode)")
            hyper.setMode(.still, animated: false)
        }
    }

    /// R-46: opening the panel up-left turns Hyper to it and lifts the left hand with one finite
    /// flourish; above lifts the right hand; up-right the right hand. Closing eases back.
    func testThePanelOpensWithOneFlourish() {
        for (panel, raised) in [(HyperPanel.upLeft, 0), (.above, 1), (.upRight, 1)] {
            let hyper = makeHyper()
            hyper.reduceMotion = { false }
            hyper.setMode(.alive, animated: false)
            hyper.setPanel(panel)
            let flourishes = hyper.handLayers.map { $0.animation(forKey: HyperEffect.flourishKey) }
            XCTAssertNotNil(flourishes[raised], "\(panel)")
            XCTAssertNil(flourishes[1 - raised], "\(panel)")
            XCTAssertEqual(flourishes[raised]?.repeatCount, 0)
            XCTAssertEqual(hyper.shownPose, HyperPose.present(panel))
            // Moving the open panel (Hyper dragged) turns again, with no second flourish.
            hyper.handLayers.forEach { $0.removeAllAnimations() }
            hyper.setPanel(HyperPanel(dx: panel.dx, dy: panel.dy * 2 + 0.1))
            XCTAssertTrue(hyper.handLayers.allSatisfy { $0.animation(forKey: HyperEffect.flourishKey) == nil })
            hyper.setPanel(nil)
            XCTAssertEqual(hyper.shownPose, .base)
            let loops = ["breath", "blink", "float", "sway", "hands"]
            XCTAssertEqual(waitForAnimations(hyper, loops), loops.sorted(), "only alive's loops are left")
            hyper.setMode(.still, animated: false)
        }
    }

    /// R-46, R-51: no reaction while dictating; the panel is remembered and Hyper turns to it
    /// when the dictation ends, without a flourish.
    func testNoPanelReactionWhileDictating() {
        let hyper = makeHyper()
        hyper.reduceMotion = { false }
        hyper.setMode(.listening, animated: false)
        hyper.setPanel(.upLeft)
        XCTAssertEqual(hyper.panel, .upLeft)
        XCTAssertEqual(hyper.shownPose, .listening)
        XCTAssertEqual(hyper.body.frame, CGRect(x: 8, y: 40, width: 104, height: 40))
        XCTAssertEqual(animations(hyper), [])
        hyper.setMode(.alive, animated: false)
        XCTAssertEqual(hyper.shownPose, .presentUpLeft)
        XCTAssertTrue(hyper.handLayers.allSatisfy { $0.animation(forKey: HyperEffect.flourishKey) == nil })
        // Dictating again while the panel is open lies down into the pill as always.
        hyper.setMode(.listening, animated: false)
        XCTAssertEqual(hyper.shownPose, .listening)
        XCTAssertEqual(hyper.face.opacity, 0)
        hyper.setMode(.still, animated: false)
    }

    /// R-46: a mode change while the panel is open keeps Hyper turned to it: working looks up at
    /// its dot with the head turned, done keeps presenting, error turns to it with hands down.
    func testModesKeepLookingAtTheOpenPanel() {
        let hyper = makeHyper()
        hyper.reduceMotion = { false }
        hyper.setMode(.alive, animated: false)
        hyper.setPanel(.upLeft, animated: false)
        hyper.setMode(.working, animated: false)
        XCTAssertEqual(hyper.shownPose.turn, -0.8)
        XCTAssertEqual(hyper.shownPose.orbit, 1)
        XCTAssertEqual(hyper.shownPose.hly, 0)
        hyper.setMode(.done, animated: false)
        XCTAssertEqual(hyper.shownPose.turn, -0.8)
        XCTAssertEqual(hyper.shownPose.happy, 1)
        XCTAssertEqual(hyper.shownPose.hly, -37, "done keeps presenting")
        hyper.setMode(.error, animated: false)
        XCTAssertEqual(hyper.shownPose.turn, -0.8)
        XCTAssertEqual(hyper.shownPose.worry, 1)
        XCTAssertEqual(hyper.shownPose.hly, 0)
        hyper.setMode(.still, animated: false)
        XCTAssertEqual(hyper.shownPose, .presentUpLeft)
    }

    /// R-46: with Reduce motion the panel's pose is held without the flourish or any movement.
    func testThePanelWithReduceMotionHoldsThePose() {
        let hyper = makeHyper()
        hyper.reduceMotion = { true }
        hyper.setMode(.still, animated: false)
        hyper.setPanel(.upLeft)
        XCTAssertEqual(hyper.shownPose, .presentUpLeft)
        XCTAssertEqual(animations(hyper), [])
        hyper.setPanel(nil)
        XCTAssertEqual(hyper.shownPose, .base)
        XCTAssertEqual(animations(hyper), [])
    }

    /// R-46, issue 464: with Reduce motion the hover wave plays nothing; with it off, it waves.
    /// Nor does Hyper wave while presenting the panel.
    func testTheWaveFollowsReduceMotion() {
        let hyper = makeHyper()
        var reduce = true
        hyper.reduceMotion = { reduce }
        hyper.setMode(.still, animated: false)
        hyper.wave()
        XCTAssertEqual(animations(hyper), [])
        reduce = false
        hyper.wave()
        XCTAssertEqual(animations(hyper), ["wave"])
        hyper.handLayers.forEach { $0.removeAllAnimations() }
        hyper.setPanel(.upLeft, animated: false)
        hyper.wave()
        XCTAssertEqual(animations(hyper), [])
    }

    /// R-46: small movements only while waiting: none is armed while presenting the panel or in
    /// working, done or error; waiting again arms the next.
    func testMovementsOnlyWhileWaiting() {
        let hyper = makeHyper()
        hyper.reduceMotion = { false }
        hyper.gestureInterval = 1000...1000
        hyper.idleGestures = true
        XCTAssertTrue(hyper.gestureScheduled)
        hyper.setPanel(.above, animated: false)
        XCTAssertFalse(hyper.gestureScheduled)
        hyper.gesture(.hop)
        XCTAssertNil(hyper.pose.animation(forKey: "gesture"))
        hyper.setPanel(nil, animated: false)
        XCTAssertTrue(hyper.gestureScheduled)
        for mode in [HyperMode.working, .done, .error] {
            hyper.setMode(mode, animated: false)
            XCTAssertFalse(hyper.gestureScheduled, "\(mode)")
        }
        hyper.setMode(.alive, animated: false)
        XCTAssertTrue(hyper.gestureScheduled)
        hyper.idleGestures = false
    }

    /// Dictating stays as it was (owner, 4 December 2026, "I think I like the current ones"): an
    /// entering spark or flourish is cleared, and the pill shows no panel pose.
    func testDictatingClearsEffects() {
        let effects = [
            HyperEffect.hopKey, HyperEffect.sparkKey, HyperEffect.flourishKey, HyperEffect.gestureKey,
            HyperEffect.waveKey,
        ]
        let hyper = makeHyper()
        hyper.reduceMotion = { false }
        hyper.setMode(.done, animated: true)
        hyper.setMode(.listening, animated: false)
        XCTAssertEqual(allAnimations(hyper).map(\.key).filter(effects.contains), [])
        XCTAssertEqual(hyper.bars.opacity, 1)
        // Review of PR 469: a lean or a wave under way when a dictation starts does not tilt or
        // lift anything in the pill.
        hyper.setMode(.alive, animated: false)
        hyper.gesture(.leanLeft)
        hyper.wave()
        XCTAssertNotNil(hyper.pose.animation(forKey: HyperEffect.gestureKey))
        XCTAssertNotNil(hyper.handLayers[0].animation(forKey: HyperEffect.waveKey))
        hyper.setMode(.listening, animated: true)
        XCTAssertEqual(allAnimations(hyper).map(\.key).filter(effects.contains), [])
    }

    /// R-51, review of PR 469: leaving working eases the dot back to rest from where the orbit
    /// had it, with one finite animation, instead of a jump in one frame.
    func testLeavingWorkingEasesTheDotHome() {
        for next in [HyperMode.done, .alive, .listening] {
            let hyper = makeHyper()
            hyper.reduceMotion = { false }
            hyper.setMode(.working, animated: false)
            hyper.setMode(next, animated: true)
            let settle = hyper.dotGroup.animation(forKey: HyperEffect.settleKey)
            XCTAssertNotNil(settle, "\(next)")
            XCTAssertEqual(settle?.repeatCount, 0)
            XCTAssertLessThanOrEqual(settle?.duration ?? 9, 0.5)
            XCTAssertNil(hyper.dotGroup.animation(forKey: HyperEffect.orbitKey))
            hyper.setMode(.still, animated: false)
        }
        // Without an orbit (Reduce motion, or not from working) there is nothing to ease.
        let hyper = makeHyper()
        hyper.reduceMotion = { false }
        hyper.setMode(.alive, animated: false)
        hyper.setMode(.done, animated: true)
        XCTAssertNil(hyper.dotGroup.animation(forKey: HyperEffect.settleKey))
    }

    /// R-46, review of PR 469: a panel nudged across straight up keeps the hand that was raised;
    /// only past the vertical band does the other hand take over.
    func testAPanelNearStraightUpKeepsItsHand() {
        XCTAssertEqual(HyperPose.hand(for: .above, keeping: nil), .right)
        XCTAssertEqual(HyperPose.hand(for: HyperPanel(dx: -0.001, dy: 1), keeping: .right), .right)
        XCTAssertEqual(HyperPose.hand(for: HyperPanel(dx: 0.001, dy: 1), keeping: .left), .left)
        XCTAssertEqual(HyperPose.hand(for: HyperPanel(dx: -0.3, dy: 1), keeping: .right), .left)
        XCTAssertEqual(HyperPose.hand(for: HyperPanel(dx: 0.1, dy: -1), keeping: .left), .left)
        XCTAssertEqual(HyperPose.present(HyperPanel(dx: -0.001, dy: 1), hand: .right), .presentAbove)
        let hyper = makeHyper()
        hyper.reduceMotion = { false }
        hyper.setMode(.alive, animated: false)
        hyper.setPanel(HyperPanel(dx: 0.05, dy: 1), animated: false)
        XCTAssertEqual(hyper.panelHand, .right)
        hyper.setPanel(HyperPanel(dx: -0.05, dy: 1), animated: false)
        XCTAssertEqual(hyper.panelHand, .right, "no swap across the middle")
        XCTAssertEqual(hyper.shownPose, .presentAbove)
        hyper.setPanel(HyperPanel(dx: -1, dy: 1), animated: false)
        XCTAssertEqual(hyper.panelHand, .left)
        hyper.setPanel(HyperPanel(dx: 0.05, dy: 1), animated: false)
        XCTAssertEqual(hyper.panelHand, .left, "kept again on the way back")
        // Just outside the band the pose is barely turned: no jump at the band's edge.
        let edge = HyperPose.present(HyperPanel(dx: -0.21, dy: 1))
        XCTAssertLessThan(abs(edge.turn), 0.05)
    }

    /// Owner, 4 December 2026: the panel also opens down and to the side (Hyper near a top
    /// corner) and straight down. Hyper looks down at it and holds out the hand on that side,
    /// lowered towards it, with the flourish. These poses are the builder's, not yet seen by the
    /// owner.
    func testThePanelBelowIsPresentedDownwards() {
        for (panel, hand) in [(HyperPanel.downLeft, 0), (.downRight, 1), (.below, 1)] {
            let p = HyperPose.present(panel)
            XCTAssertLessThan(p.pitch, 0, "\(panel): looks down")
            XCTAssertGreaterThan(p.ly, 0, "\(panel): eyes down")
            let (hx, hy) = hand == 0 ? (p.hlx, p.hly) : (p.hrx, p.hry)
            XCTAssertGreaterThan(hy, 0, "\(panel): the hand lowered towards it")
            if panel.dx != 0 { XCTAssertEqual(hx.sign, panel.dx.sign, "\(panel): held out on its side") }
            XCTAssertEqual(hand == 0 ? p.hry : p.hly, 0, "\(panel): the other hand rests")
            let hyper = makeHyper()
            hyper.reduceMotion = { false }
            hyper.setMode(.alive, animated: false)
            hyper.setPanel(panel)
            XCTAssertNotNil(hyper.handLayers[hand].animation(forKey: HyperEffect.flourishKey), "\(panel)")
            XCTAssertNil(hyper.handLayers[1 - hand].animation(forKey: HyperEffect.flourishKey), "\(panel)")
            hyper.setMode(.still, animated: false)
        }
        XCTAssertEqual(HyperPose.present(.downRight), HyperPose.present(.downLeft).mirrored)
    }

    /// R-46, review of PR 469: a Hyper released while working is freed (its listening to Reduce
    /// motion holds it only weakly), and a later notification reaches nobody.
    func testListeningWhileWorkingDoesNotKeepHyperAlive() {
        weak var gone: HyperLayer?
        autoreleasepool {
            let hyper = makeHyper()
            hyper.reduceMotion = { false }
            hyper.setMode(.working, animated: false)
            XCTAssertTrue(hyper.listeningForReduceMotion)
            gone = hyper
        }
        CATransaction.flush()
        RunLoop.main.run(until: Date().addingTimeInterval(0.01))
        XCTAssertNil(gone)
        postDisplayOptionsChanged()  // finds Hyper gone and stops listening; must not crash
        postDisplayOptionsChanged()
    }

    /// Hyper at 72 or 96 pt is the same drawing scaled from the corner, centred in its square
    /// (it was shifted off centre at every size but 120 before round five).
    func testEverySizeIsCentred() {
        for size in [CGFloat(72), 96, 120] {
            let hyper = makeHyper(size: size)
            let t = HyperLayer.drawingScale(size: size)
            // A sublayer transform applies around the middle of the square.
            func mapped(_ p: CGPoint) -> CGPoint {
                let m = size / 2
                return CGPoint(x: m + (p.x - m) * t.m11 + t.m41, y: m + (p.y - m) * t.m22 + t.m42)
            }
            XCTAssertEqual(mapped(CGPoint(x: 60, y: 60)).x, size / 2, accuracy: 1e-9)
            XCTAssertEqual(mapped(CGPoint(x: 120, y: 120)).y, size, accuracy: 1e-9)
            XCTAssertEqual(mapped(.zero).x, 0, accuracy: 1e-9)
            XCTAssertTrue(CATransform3DEqualToTransform(hyper.sublayerTransform, t))
        }
    }
}

