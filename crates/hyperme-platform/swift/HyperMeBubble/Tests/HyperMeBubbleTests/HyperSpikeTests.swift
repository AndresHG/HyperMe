// Spec 391, the measuring build (`HYPER_SPIKE`, cargo feature gate391): the spike's phases drive
// the same Hyper the bubble owns, and the owner's size test sets the panel's and Hyper's side.
// Compiled only with `HYPERME_SWIFT_HYPER_SPIKE=1 swift test` (or in a gate391 build).
#if HYPER_SPIKE
import AppKit
import XCTest

@testable import HyperMeBubble

@MainActor
final class HyperSpikeTests: XCTestCase {
    /// The owner's size test: `HYPERME_HYPER_SIZE` in points sets the side; without it a spike
    /// run keeps the gate's 120 pt and a plain run the 60 pt cell. Nonsense is ignored.
    func testTheSideComesFromTheEnvironment() {
        XCTAssertEqual(HyperSpike.side(environment: [:]), 60)
        XCTAssertEqual(HyperSpike.side(environment: ["HYPERME_HYPER_SPIKE": "/tmp/x"]), 120)
        XCTAssertEqual(HyperSpike.side(environment: ["HYPERME_HYPER_SIZE": "72"]), 72)
        XCTAssertEqual(
            HyperSpike.side(environment: ["HYPERME_HYPER_SIZE": "96", "HYPERME_HYPER_SPIKE": "/tmp/x"]), 96)
        for nonsense in ["", "big", "0", "-5", "10000"] {
            XCTAssertEqual(HyperSpike.side(environment: ["HYPERME_HYPER_SIZE": nonsense]), 60, nonsense)
        }
    }

    /// The spike's phases set the bubble's waiting mode; its listening phase plays the made-up
    /// voice only while no real dictation runs, and a real one takes over and gives it back.
    func testThePhasesDriveTheBubblesHyper() {
        _ = NSApplication.shared
        let controller = BubbleController(emit: { _ in })
        let view = controller.view
        view.reduceMotion = { false }
        controller.apply(.place(x: -20_000, y: -20_000, glideMs: 0))
        controller.apply(.show(true))
        view.setWaiting(.still)
        XCTAssertEqual(view.hyper.mode, .still)
        view.fakeLevel = true
        view.setWaiting(.listening)
        XCTAssertEqual(view.hyper.mode, .listening)
        XCTAssertTrue(view.hyper.levelTimerRunning)
        controller.apply(.activity(.listening))
        XCTAssertFalse(view.hyper.levelTimerRunning, "a real dictation: Rust's level, not the made-up one")
        controller.apply(.activity(.working))
        XCTAssertEqual(view.hyper.mode, .working)
        controller.apply(.activity(.idle))
        XCTAssertEqual(view.hyper.mode, .listening)
        XCTAssertTrue(view.hyper.levelTimerRunning)
        view.fakeLevel = false
        view.setWaiting(.alive)
        XCTAssertFalse(view.hyper.levelTimerRunning)
        controller.apply(.show(false))
    }

    /// The default plan's first phase shows the bubble without Hyper: nothing drawn, nothing run.
    func testABlankBubbleRunsNothing() {
        _ = NSApplication.shared
        let controller = BubbleController(emit: { _ in })
        let view = controller.view
        view.reduceMotion = { false }
        controller.apply(.place(x: -20_000, y: -20_000, glideMs: 0))
        view.blank = true
        controller.apply(.show(true))
        XCTAssertTrue(view.hyper.isHidden)
        XCTAssertFalse(view.hyper.gestureScheduled)
        XCTAssertTrue(view.hyper.allSublayers().allSatisfy { ($0.animationKeys() ?? []).isEmpty })
        view.blank = false
        XCTAssertFalse(view.hyper.isHidden)
        XCTAssertEqual(view.hyper.mode, .alive)
        controller.apply(.show(false))
    }
}
#endif
