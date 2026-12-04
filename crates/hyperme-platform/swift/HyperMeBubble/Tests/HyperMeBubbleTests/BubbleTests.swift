// Spec 391, AC-20 (flags, events, commands, click and drag) and AC-2 (the panel's flags).
// Run by `swift test` in CI's macOS job. Presses are fed to the controller directly, so no real
// mouse or window server event is needed; the panel is created but never ordered in.
import AppKit
import XCTest

@testable import HyperMeBubble

@MainActor
final class BubbleTests: XCTestCase {
    private var events: [BubbleEvent] = []

    private func makeController() -> BubbleController {
        _ = NSApplication.shared
        events = []
        return BubbleController(emit: { [unowned self] event in self.events.append(event) })
    }

    private var kinds: [BubbleEventKind] { events.map(\.kind) }

    /// AC-2: non-activating, never key or main, not resizable, on every space and over
    /// full-screen apps (R-45).
    func testThePanelNeverTakesFocusAndIsNotResizable() {
        let panel = makeController().panel
        XCTAssertTrue(panel.styleMask.contains(.nonactivatingPanel))
        XCTAssertFalse(panel.styleMask.contains(.resizable))
        XCTAssertFalse(panel.styleMask.contains(.titled))
        XCTAssertFalse(panel.canBecomeKey)
        XCTAssertFalse(panel.canBecomeMain)
        XCTAssertTrue(panel.becomesKeyOnlyIfNeeded)
        XCTAssertTrue(panel.collectionBehavior.contains(.canJoinAllSpaces))
        XCTAssertTrue(panel.collectionBehavior.contains(.fullScreenAuxiliary))
        XCTAssertFalse(panel.hidesOnDeactivate)
        // Under a revealed Dock and the menu bar, above ordinary and floating windows.
        XCTAssertLessThan(panel.level.rawValue, Int(CGWindowLevelForKey(.dockWindow)))
        XCTAssertLessThan(panel.level.rawValue, NSWindow.Level.mainMenu.rawValue)
        XCTAssertGreaterThan(panel.level.rawValue, NSWindow.Level.floating.rawValue)
        XCTAssertTrue(panel.isMovable)
        XCTAssertFalse(panel.isMovableByWindowBackground)
        XCTAssertTrue(panel.contentView!.acceptsFirstMouse(for: nil))
    }

    /// The cell is 60 pt and the panel hidden until Rust shows it (R-45, design.md).
    func testThePanelStartsHiddenInItsCell() {
        let controller = makeController()
        XCTAssertFalse(controller.panel.isVisible)
        XCTAssertFalse(controller.state.shown)
        XCTAssertEqual(controller.panel.frame.size, NSSize(width: 60, height: 60))
    }

    /// AC-20: a press that moves 4 pt or less is one click and nothing else (R-47).
    func testAShortPressIsOneClick() {
        let controller = makeController()
        controller.pressBegan(at: NSPoint(x: 100, y: 100))
        controller.pressMoved(to: NSPoint(x: 102, y: 103))
        controller.pressMoved(to: NSPoint(x: 103, y: 102))
        controller.pressEnded(at: NSPoint(x: 103, y: 102))
        XCTAssertEqual(kinds, [.click])
    }

    /// AC-20: a press past 4 pt gives exactly one drag started and one drag ended, and the bubble
    /// is let go where the pointer let go (slice 1a; snapping is slice 6).
    func testALongPressIsOneDragEndingWhereLetGo() {
        let controller = makeController()
        controller.apply(.place(x: 500, y: 40, glideMs: 0))
        controller.pressBegan(at: NSPoint(x: 511, y: 51))
        for step in 1...20 {
            controller.pressMoved(to: NSPoint(x: 511 + Double(step) * 5, y: 51 + Double(step) * 2))
        }
        controller.pressEnded(at: NSPoint(x: 611, y: 91))
        XCTAssertEqual(kinds, [.dragStarted, .dragEnded])
        XCTAssertEqual(controller.panel.frame.origin, NSPoint(x: 600, y: 80))
        let end = events[1]
        XCTAssertEqual(end.x, 600)
        XCTAssertEqual(end.y, 80)
        XCTAssertEqual(end.width, 60)
        XCTAssertEqual(end.height, 60)
        XCTAssertEqual(controller.state.origin, NSPoint(x: 600, y: 80))
    }

    /// AC-20 (owner, 3 December 2026: the drag felt slow): past the slop the window server drags
    /// the panel; the press still gives one drag started and one ended, and the bubble stays where
    /// the window server let it go. Under the slop there is no drag to hand over.
    func testTheWindowServersDragIsOneDragEndingWhereItPutTheBubble() {
        let controller = makeController()
        controller.apply(.place(x: 500, y: 40, glideMs: 0))
        controller.pressBegan(at: NSPoint(x: 530, y: 70))
        XCTAssertFalse(controller.passesSlop(NSPoint(x: 533, y: 72)))
        XCTAssertTrue(controller.passesSlop(NSPoint(x: 535, y: 70)))
        controller.beginDrag()
        controller.beginDrag()
        // Where the window server put it.
        controller.panel.setFrameOrigin(NSPoint(x: 820, y: 300))
        controller.apply(.place(x: 0, y: 0, glideMs: 0))
        controller.windowServerDragEnded()
        controller.windowServerDragEnded()
        XCTAssertEqual(kinds, [.dragStarted, .dragEnded])
        XCTAssertEqual(events[1].x, 820)
        XCTAssertEqual(events[1].y, 300)
        // The command that came during the drag is applied after it (R-47).
        XCTAssertEqual(controller.state.origin, NSPoint(x: 0, y: 0))
    }

    /// A drag that comes back under the slop is still a drag: it started once and ends once.
    func testADragThatComesBackIsStillOneDrag() {
        let controller = makeController()
        controller.pressBegan(at: NSPoint(x: 10, y: 10))
        controller.pressMoved(to: NSPoint(x: 30, y: 10))
        controller.pressMoved(to: NSPoint(x: 10, y: 10))
        controller.pressEnded(at: NSPoint(x: 10, y: 10))
        XCTAssertEqual(kinds, [.dragStarted, .dragEnded])
    }

    /// AC-20: a command received during a drag is applied after it (R-47).
    func testACommandDuringADragIsAppliedAfterIt() {
        let controller = makeController()
        controller.pressBegan(at: NSPoint(x: 0, y: 0))
        controller.pressMoved(to: NSPoint(x: 10, y: 0))
        controller.apply(.ring(on: true, breathe: false))
        controller.apply(.place(x: 300, y: 300, glideMs: 0))
        XCTAssertFalse(controller.state.ringOn)
        XCTAssertNotEqual(controller.state.origin, NSPoint(x: 300, y: 300))
        controller.pressEnded(at: NSPoint(x: 10, y: 0))
        XCTAssertTrue(controller.state.ringOn)
        XCTAssertEqual(controller.state.origin, NSPoint(x: 300, y: 300))
        XCTAssertEqual(controller.panel.frame.origin, NSPoint(x: 300, y: 300))
    }

    /// Review of PR 429: the activity is shown at once even mid-drag, so the bubble never looks
    /// idle while a dictation records; other commands still wait for the drag's end (R-47).
    func testTheActivityIsShownAtOnceEvenMidDrag() {
        let controller = makeController()
        controller.pressBegan(at: NSPoint(x: 0, y: 0))
        controller.pressMoved(to: NSPoint(x: 10, y: 0))
        controller.apply(.activity(.listening))
        controller.apply(.ring(on: true, breathe: false))
        XCTAssertEqual(controller.state.activity, .listening)
        XCTAssertFalse(controller.state.ringOn)
        controller.pressEnded(at: NSPoint(x: 10, y: 0))
        XCTAssertTrue(controller.state.ringOn)
        XCTAssertEqual(controller.state.activity, .listening)
    }

    /// R-51, review of PR 429: idle, listening and working are three different shades.
    func testWorkingDoesNotLookLikeListening() {
        let fills = [BubbleActivity.idle, .listening, .working].map(BubbleView.fill)
        XCTAssertNotEqual(fills[0], fills[1])
        XCTAssertNotEqual(fills[1], fills[2])
        XCTAssertNotEqual(fills[0], fills[2])
    }

    /// AC-20: each command changes its own part of the drawn state and nothing else.
    func testEachCommandChangesOnlyItsOwnState() {
        let controller = makeController()
        func changed(_ command: BubbleCommand, _ expect: (inout DrawnState) -> Void) {
            var want = controller.state
            expect(&want)
            controller.apply(command)
            XCTAssertEqual(controller.state, want, "\(command)")
        }
        changed(.show(true)) { $0.shown = true }
        changed(.place(x: 40, y: 50, glideMs: 0)) { $0.origin = NSPoint(x: 40, y: 50) }
        changed(.label("Hold Fn to talk")) { $0.label = "Hold Fn to talk" }
        changed(.label(nil)) { $0.label = nil }
        changed(.ring(on: true, breathe: true)) {
            $0.ringOn = true
            $0.breathe = true
        }
        changed(.sheetOpen(true)) { $0.sheetOpen = true }
        changed(.activity(.listening)) { $0.activity = .listening }
        changed(.activity(.working)) { $0.activity = .working }
        changed(.show(false)) { $0.shown = false }
        XCTAssertTrue(events.isEmpty, "commands emit no events")
    }

    /// Show and hide order the panel in and out; neither makes it key.
    func testShowOrdersThePanelInWithoutMakingItKey() {
        let controller = makeController()
        controller.apply(.place(x: offscreen, y: offscreen, glideMs: 0))
        controller.apply(.show(true))
        XCTAssertTrue(controller.panel.isVisible)
        XCTAssertFalse(controller.panel.isKeyWindow)
        controller.apply(.show(false))
        XCTAssertFalse(controller.panel.isVisible)
    }

    /// AC-20: after the commands and a spin of the run loop, nothing animates at rest (R-46).
    func testNothingAnimatesAtRest() {
        let controller = makeController()
        let commands: [BubbleCommand] = [
            .place(x: offscreen, y: offscreen, glideMs: 0), .show(true),
            .place(x: offscreen + 40, y: offscreen, glideMs: 0), .label("x"), .label(nil),
            .ring(on: true, breathe: false), .sheetOpen(true), .sheetOpen(false),
            .activity(.listening), .activity(.idle), .show(false),
        ]
        for command in commands {
            controller.apply(command)
            RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.1))
            XCTAssertEqual(controller.runningAnimations(), [], "\(command)")
        }
        RunLoop.main.run(until: Date(timeIntervalSinceNow: 1))
        XCTAssertEqual(controller.runningAnimations(), [])
    }

    /// AC-20: pointer entry and exit, right-click and screen changes reach the callback.
    func testPointerAndScreenEventsAreReported() {
        let controller = makeController()
        controller.pointerEntered()
        controller.pointerLeft()
        controller.rightPress(at: NSPoint(x: 7, y: 9))
        NotificationCenter.default.post(
            name: NSApplication.didChangeScreenParametersNotification, object: nil)
        XCTAssertEqual(kinds, [.entered, .left, .rightClick, .screensChanged])
        XCTAssertEqual(events[2].x, 7)
        XCTAssertEqual(events[2].y, 9)
    }

    /// Spec 391, R-43, AC-11: while the sheet is open, and only then, a click in another app
    /// is reported as a click outside, once per press; at rest there is no monitor at all.
    func testAClickOutsideIsReportedOnlyWhileTheSheetIsOpen() {
        let controller = makeController()
        XCTAssertFalse(controller.watchingOutside)
        controller.apply(.sheetOpen(true))
        XCTAssertTrue(controller.watchingOutside)
        controller.apply(.sheetOpen(true))
        controller.clickedOutside()
        XCTAssertEqual(kinds, [.clickedOutside])
        controller.apply(.sheetOpen(false))
        XCTAssertFalse(controller.watchingOutside)
        controller.clickedOutside()
        XCTAssertEqual(kinds, [.clickedOutside], "no report once the sheet closed")
    }

    /// AC-20: the C interface passes each event's fields to the registered callback, and a second
    /// create is refused (one bubble, R-45).
    func testTheCInterfaceDeliversEventsWithTheirFields() {
        _ = NSApplication.shared
        received = []
        XCTAssertTrue(hmBubbleCreate(recordEvent))
        XCTAssertFalse(hmBubbleCreate(recordEvent))
        let controller = sharedController!
        hmBubblePlace(200, 100, 0)
        controller.pressBegan(at: NSPoint(x: 210, y: 110))
        controller.pressMoved(to: NSPoint(x: 260, y: 110))
        controller.pressEnded(at: NSPoint(x: 260, y: 110))
        XCTAssertEqual(received.map(\.0), [BubbleEventKind.dragStarted.rawValue,
                                           BubbleEventKind.dragEnded.rawValue])
        XCTAssertEqual(received[1].1, 250)
        XCTAssertEqual(received[1].2, 100)
        XCTAssertEqual(received[1].3, 60)
        XCTAssertEqual(received[1].4, 60)
        let text = Array("Hold Fn to talk".utf8)
        text.withUnsafeBufferPointer { hmBubbleSetLabel($0.baseAddress, $0.count) }
        XCTAssertEqual(controller.state.label, "Hold Fn to talk")
        hmBubbleSetLabel(nil, 0)
        XCTAssertNil(controller.state.label)
        hmBubbleSetRing(true, false)
        hmBubbleSetSheetOpen(true)
        hmBubbleSetActivity(2)
        XCTAssertTrue(controller.state.ringOn)
        XCTAssertTrue(controller.state.sheetOpen)
        XCTAssertEqual(controller.state.activity, .working)
        hmBubbleSetActivity(9)
        XCTAssertEqual(controller.state.activity, .working, "an unknown activity is ignored")
    }
}

/// Where a test shows the panel: off every screen, so a local `swift test` draws nothing.
private let offscreen = -20_000.0

nonisolated(unsafe) private var received: [(UInt8, Double, Double, Double, Double, UInt32)] = []

private let recordEvent: HmEventCallback = { kind, x, y, w, h, screen in
    received.append((kind, x, y, w, h, screen))
}
