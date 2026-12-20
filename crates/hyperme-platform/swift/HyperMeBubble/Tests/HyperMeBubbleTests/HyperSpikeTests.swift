// Spec 391, the measuring build (`HYPER_SPIKE`, cargo feature gate391): the spike's phases drive
// the same Hyper the bubble owns, and the owner's size test sets the panel's and Hyper's side.
// Compiled only with `HYPERME_SWIFT_HYPER_SPIKE=1 swift test` (or in a gate391 build).
#if HYPER_SPIKE
import AppKit
import XCTest

@testable import HyperMeBubble

@MainActor
final class HyperSpikeTests: XCTestCase {
    /// The owner's size test: `HYPERME_HYPER_SIZE` in points sets the side; without it every run,
    /// a spike run too, uses the 96 pt cell (D-15). Nonsense is ignored.
    func testTheSideComesFromTheEnvironment() {
        XCTAssertEqual(HyperSpike.side(environment: [:]), 96)
        XCTAssertEqual(HyperSpike.side(environment: ["HYPERME_HYPER_SPIKE": "/tmp/x"]), 96)
        XCTAssertEqual(HyperSpike.side(environment: ["HYPERME_HYPER_SIZE": "72"]), 72)
        XCTAssertEqual(
            HyperSpike.side(environment: ["HYPERME_HYPER_SIZE": "96", "HYPERME_HYPER_SPIKE": "/tmp/x"]), 96)
        XCTAssertNil(HyperSpike.size(environment: ["HYPERME_HYPER_SIZE": "96"]).problem)
        XCTAssertNil(HyperSpike.size(environment: [:]).problem)
        for nonsense in ["", "big", "0", "-5", "10000", "72pt", "nan", "72.5", " 72", "39", "241", "+72", "-72", "７２"] {
            let choice = HyperSpike.size(environment: ["HYPERME_HYPER_SIZE": nonsense])
            XCTAssertEqual(choice.side, 96, nonsense)
            let problem = choice.problem ?? ""
            XCTAssertTrue(problem.contains("\"\(nonsense)\""), "names the bad value: \(problem)")
            XCTAssertTrue(problem.contains("using 96 pt"), "names the size used: \(problem)")
        }
        let spike = HyperSpike.size(environment: ["HYPERME_HYPER_SIZE": "72pt", "HYPERME_HYPER_SPIKE": "/tmp/x"])
        XCTAssertEqual(spike.side, 96)
        XCTAssertTrue(spike.problem?.contains("using 96 pt") ?? false)
    }

    /// The spike's log starts with the side in use as "size-<points> <seconds>" (the gate reads the
    /// first line's second field as the start time), then the ignored value, if any.
    func testTheLogStartsWithTheSideAndTheIgnoredValue() throws {
        _ = NSApplication.shared
        let controller = kept(BubbleController(emit: { _ in }))
        let path = NSTemporaryDirectory() + "hyper-spike-\(UUID().uuidString).log"
        defer { try? FileManager.default.removeItem(atPath: path) }
        let spike = HyperSpike(view: controller.view, log: path, environment: ["HYPERME_HYPER_SIZE": "72pt"])
        let lines = try String(contentsOfFile: path, encoding: .utf8).split(separator: "\n").map(String.init)
        withExtendedLifetime(spike) {}
        XCTAssertGreaterThanOrEqual(lines.count, 3)
        let first = lines[0].split(separator: " ")
        XCTAssertEqual(first.count, 2)
        XCTAssertEqual(first[0], "size-\(Int(panelSide))")
        XCTAssertNotNil(Double(first[1]), "the second field is a time")
        XCTAssertTrue(lines[1].hasPrefix("size-ignored-HYPERME_HYPER_SIZE:"))
        XCTAssertTrue(lines[1].contains("\"72pt\""))
        XCTAssertTrue(lines[2].hasPrefix("dot "))
    }

    /// The spike's phases set the bubble's waiting mode; its listening phase plays the made-up
    /// voice only while no real dictation runs, and a real one takes over and gives it back.
    func testThePhasesDriveTheBubblesHyper() {
        _ = NSApplication.shared
        let controller = kept(BubbleController(emit: { _ in }))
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
        let controller = kept(BubbleController(emit: { _ in }))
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
        XCTAssertEqual(view.hyper.mode, bubbleWaitingMode)
        controller.apply(.show(false))
    }
}
#endif
