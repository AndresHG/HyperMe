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
        hyper.setMode(.alive, animated: false)
        let all = hyper.allSublayers().flatMap { layer in
            (layer.animationKeys() ?? []).compactMap { layer.animation(forKey: $0) }
        }
        XCTAssertGreaterThanOrEqual(all.count, 5)
        XCTAssertTrue(all.allSatisfy { $0.repeatCount == .infinity })
        XCTAssertFalse(hyper.levelTimerRunning)
    }

    /// Dictating (owner, 3 December 2026): the recording pill in Hyper's glass, the violet dot on
    /// the left, no trails, no face, the waves showing.
    func testDictatingIsTheRecordingPill() {
        let hyper = makeHyper()
        hyper.setMode(.listening, animated: false)
        XCTAssertEqual(hyper.body.frame, CGRect(x: 8, y: 40, width: 104, height: 40))
        XCTAssertEqual(hyper.body.cornerRadius, 20)
        XCTAssertLessThan(hyper.dotGroup.position.x, 40)
        XCTAssertEqual(hyper.face.opacity, 0)
        XCTAssertEqual(hyper.trails.opacity, 0)
        XCTAssertEqual(hyper.hands.opacity, 0)
        XCTAssertEqual(hyper.waves.opacity, 1)
        hyper.setMode(.still, animated: false)
        XCTAssertEqual(hyper.body.frame, CGRect(x: 32, y: 28, width: 56, height: 74))
        XCTAssertEqual(hyper.waves.opacity, 0)
        XCTAssertEqual(hyper.face.opacity, 1)
    }

    /// The voice level moves the waves: louder is taller; silence is nearly flat.
    func testTheLevelMovesTheWaves() {
        let hyper = makeHyper()
        hyper.setMode(.listening, animated: false)
        hyper.setLevel(0)
        let quiet = hyper.waveLayers[2].path!.boundingBoxOfPath.height
        hyper.setLevel(1)
        let loud = hyper.waveLayers[2].path!.boundingBoxOfPath.height
        XCTAssertGreaterThan(loud, quiet * 3)
        XCTAssertLessThanOrEqual(loud, 40)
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
}
