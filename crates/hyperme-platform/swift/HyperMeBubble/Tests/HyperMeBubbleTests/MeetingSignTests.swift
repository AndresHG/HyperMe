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

    private func model(
        _ line: String, _ acts: [String], _ serial: UInt32, above: Bool = true
    ) -> SignModel {
        SignModel(red: true, above: above, line: line, text: "", acts: acts, serial: serial)
    }

    /// A click in the middle of `view`, as macOS sends it: through the panel, which finds what is
    /// under the pointer.
    private func click(_ view: NSView, of sign: SignController) throws {
        let middle = view.convert(NSPoint(x: view.bounds.midX, y: view.bounds.midY), to: nil)
        func mouse(_ type: NSEvent.EventType) throws -> NSEvent {
            try XCTUnwrap(NSEvent.mouseEvent(
                with: type, location: middle, modifierFlags: [], timestamp: 0,
                windowNumber: sign.panel.windowNumber, context: nil, eventNumber: 0, clickCount: 1,
                pressure: 1))
        }
        let up = try mouse(.leftMouseUp)
        let hit = sign.view.hitTest(middle)
        // A button waits for the mouse-up inside its mouse-down; the sign gets it from the panel.
        if hit is NSButton { NSApp.postEvent(up, atStart: true) }
        sign.panel.sendEvent(try mouse(.leftMouseDown))
        if !(hit is NSButton) { sign.panel.sendEvent(up) }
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
        XCTAssertFalse(sign.panel.canHide, "⌘H leaves it")
        XCTAssertFalse(sign.panel.isVisible)
        XCTAssertFalse(sign.shows)
        // scripts/rig-e2e-lib.sh looks for it by this name.
        XCTAssertEqual(sign.panel.title, "Meeting sign")
    }

    /// AC-5: while Rust says so it is above full-screen windows and slide shows, and under the menus of
    /// the menu bar; otherwise it is as low as beside Hyper, under what macOS asks.
    func testItIsAboveFullScreenAndUnderTheMenus() {
        let sign = makeSign()
        _ = sign.draw(model("0:07", [], 1))
        XCTAssertGreaterThan(sign.panel.level.rawValue, NSWindow.Level.statusBar.rawValue)
        XCTAssertLessThan(sign.panel.level.rawValue, NSWindow.Level.popUpMenu.rawValue)
        _ = sign.draw(model("0:08", [], 1, above: false))
        XCTAssertGreaterThan(sign.panel.level.rawValue, bubbleLevel.rawValue)
        XCTAssertLessThan(sign.panel.level.rawValue, NSWindow.Level.mainMenu.rawValue)
    }

    /// AC-5, R-8: real clicks on the time, on the text and on a button arrive, though the time and the
    /// text are views of their own over the sign.
    func testARealClickArrives() throws {
        let sign = makeSign()
        var asked = model("0:07", ["Keep going", "Stop now"], 4)
        asked.text = "Call ended. Stopping in 29 s"
        let size = sign.draw(asked)
        // On the screen, so that its events carry its number.
        sign.place(NSRect(origin: .zero, size: size))
        defer { sign.hide() }
        sign.view.layoutSubtreeIfNeeded()
        let labels = fields(sign.view).filter { !$0.stringValue.isEmpty }
        XCTAssertEqual(labels.count, 2)
        for label in labels { try click(label, of: sign) }
        XCTAssertEqual(clicks, [[255, 4], [255, 4]])
        try click(sign.buttons[1], of: sign)
        XCTAssertEqual(clicks.last, [1, 4])
        XCTAssertEqual(clicks.count, 3)
    }

    /// AC-30 (6.2b, L-10): new words, short, long or none, change neither the size nor a button, and are
    /// in the value and not in the label.
    func testNewWordsMoveNothing() {
        let sign = makeSign()
        var open = model("0:07", ["Stop", "Stop and delete", "Open the page"], 2)
        open.boxed = true
        open.live = "Listening…"
        let size = sign.draw(open)
        sign.view.frame = NSRect(origin: .zero, size: size)
        sign.view.layoutSubtreeIfNeeded()
        let stop = sign.buttons[0].convert(sign.buttons[0].bounds, to: sign.view)
        let long = "Others: " + String(repeating: "mañana hablamos ", count: 9)
        for words in ["Me: yes", long + "\n" + long, ""] {
            sign.say(words)
            open.live = words
            XCTAssertEqual(sign.draw(open), size, words)
            sign.view.layoutSubtreeIfNeeded()
            XCTAssertEqual(sign.buttons[0].convert(sign.buttons[0].bounds, to: sign.view), stop)
            XCTAssertEqual(sign.view.accessibilityValue() as? String ?? "", words)
            XCTAssertEqual(sign.view.accessibilityLabel(), "Recording. 0:07")
        }
        open.text = "Call ended. Stopping in 29 s"
        XCTAssertEqual(sign.draw(open), size)
        sign.say("Me: late words")
        XCTAssertTrue(fields(sign.view).contains { $0.stringValue == open.text })
        open.text = ""
        open.live = "Me: yes"
        _ = sign.draw(open)
        sign.hide()
        XCTAssertFalse(fields(sign.view).contains { $0.stringValue == "Me: yes" })
        XCTAssertNil(sign.view.accessibilityValue())
    }

    /// L-10: what the sign may hold at most (`words` in meeting_live.rs) fits in the box, so the newest
    /// words, which come last, are never the ones cut off.
    func testTheLongestWordsFit() throws {
        let sign = makeSign()
        var open = model("0:07", ["Stop", "Stop and delete", "Open the page"], 2)
        open.boxed = true
        let words = String("we will talk about the garden and the maps tomorrow morning at the office ".prefix(70))
        let line = "Others: …" + words
        let note = "The recognizer for this language is not on this Mac. The recording goes on."
        for live in [line + "\n" + line, note + "\n" + line] {
            open.live = live
            sign.view.frame = NSRect(origin: .zero, size: sign.draw(open))
            sign.view.layoutSubtreeIfNeeded()
            let field = try XCTUnwrap(fields(sign.view).first { $0.stringValue == live })
            let whole = NSTextField(wrappingLabelWithString: live)
            whole.font = field.font
            whole.preferredMaxLayoutWidth = field.frame.width
            XCTAssertLessThanOrEqual(whole.intrinsicContentSize.height, field.frame.height, live)
        }
    }

    private func fields(_ view: NSView) -> [NSTextField] {
        view.subviews.filter { !($0 is NSButton) }.flatMap { ($0 as? NSTextField).map { [$0] } ?? fields($0) }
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
