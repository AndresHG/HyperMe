// Spec 1293, AC-5: the red sign never takes the keyboard, is on every space and over full-screen
// apps, and says which button of which question was clicked. What Rust makes it read is tested in
// the core (meeting_sign.rs).
import AppKit
import XCTest

@testable import HyperMeBubble

@MainActor
final class MeetingSignTests: XCTestCase {
    private var clicks: [[UInt32]] = []

    private func makeSign() -> SignController {
        _ = NSApplication.shared
        return kept(SignController(emit: { [unowned self] in self.clicks.append([UInt32($0), $1]) }))
    }

    private func model(_ line: String, _ acts: [String], _ serial: UInt32) -> SignModel {
        SignModel(red: true, line: line, text: "", acts: acts, serial: serial)
    }

    func testItNeverTakesTheKeyboardAndIsOnEverySpace() {
        let sign = makeSign()
        XCTAssertTrue(sign.panel.styleMask.contains(.nonactivatingPanel))
        XCTAssertFalse(sign.panel.canBecomeKey)
        XCTAssertFalse(sign.panel.canBecomeMain)
        XCTAssertFalse(sign.panel.hidesOnDeactivate)
        XCTAssertTrue(sign.panel.collectionBehavior.contains(.canJoinAllSpaces))
        XCTAssertTrue(sign.panel.collectionBehavior.contains(.fullScreenAuxiliary))
        XCTAssertGreaterThan(sign.panel.level.rawValue, bubbleLevel.rawValue)
        XCTAssertLessThan(sign.panel.level.rawValue, NSWindow.Level.mainMenu.rawValue)
        XCTAssertFalse(sign.panel.isVisible)
        XCTAssertFalse(sign.shows)
        // scripts/rig-e2e-lib.sh looks for it by this name.
        XCTAssertEqual(sign.panel.title, "Meeting sign")
    }

    /// The time goes on while a button is pressed: it is the same button, and the click tells the
    /// question it was drawn for.
    func testAClickTellsItsButtonAndItsQuestion() {
        let sign = makeSign()
        let small = sign.draw(model("0:07", [], 1))
        let large = sign.draw(model("0:08", ["Keep going", "Stop now"], 2))
        XCTAssertGreaterThan(large.height, small.height)
        let stop = sign.buttons[1]
        XCTAssertTrue(stop.acceptsFirstMouse(for: nil))
        _ = sign.draw(model("0:09", ["Keep going", "Stop now"], 2))
        XCTAssertTrue(sign.buttons[1] === stop)
        stop.performClick(nil)
        XCTAssertTrue(sign.view.accessibilityPerformPress())
        XCTAssertEqual(clicks, [[1, 2], [255, 2]])
        _ = sign.draw(model("0:10", ["Keep going", "Stop now"], 3))
        XCTAssertFalse(sign.buttons[1] === stop)
        XCTAssertEqual(sign.buttons.count, 2)
    }
}
