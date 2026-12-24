// Spec 391, AC-20 (flags, events, commands, click and drag), AC-2 (the panel's flags) and Hyper in
// the bubble (R-46, R-47, R-51, AC-22: the drawn state shown through Hyper).
// Run by `swift test` in CI's macOS job. Presses are fed to the controller directly, so no real
// mouse or window server event is needed. Some tests order the panel in, off every screen; every
// controller is kept until the run ends (#1137, Kept.swift).
import AppKit
import XCTest

@testable import HyperMeBubble

@MainActor
final class BubbleTests: XCTestCase {
    private var events: [BubbleEvent] = []

    private func makeController() -> BubbleController {
        _ = NSApplication.shared
        events = []
        let controller = kept(BubbleController(emit: { [unowned self] event in self.events.append(event) }))
        // Hyper reads Reduce motion through this hook: pinned, so no test reads the machine's.
        controller.view.reduceMotion = { false }
        return controller
    }

    private var kinds: [BubbleEventKind] { events.map(\.kind) }

    /// Runs the main run loop until `done` holds, for at most 3 s.
    private func settle(_ done: () -> Bool) {
        let deadline = Date(timeIntervalSinceNow: 3)
        while !done(), Date() < deadline {
            RunLoop.current.run(until: Date(timeIntervalSinceNow: 0.02))
        }
    }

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

    /// The cell is 96 pt (D-15) and the panel hidden until Rust shows it (R-45, design.md).
    func testThePanelStartsHiddenInItsCell() {
        let controller = makeController()
        XCTAssertFalse(controller.panel.isVisible)
        XCTAssertFalse(controller.state.shown)
        XCTAssertEqual(controller.panel.frame.size, NSSize(width: 96, height: 96))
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
        XCTAssertEqual(end.width, 96)
        XCTAssertEqual(end.height, 96)
        XCTAssertEqual(controller.state.origin, NSPoint(x: 600, y: 80))
    }

    /// AC-20 (owner, 3 December 2026: the drag felt slow): past the slop the window server drags
    /// the panel; the press still gives one drag started and one ended, and the bubble stays where
    /// the window server let it go. Under the slop there is no drag to hand over.
    func testTheWindowServersDragIsOneDragEndingWhereItPutTheBubble() {
        let controller = makeController()
        controller.serverFrame = { _ in nil }
        controller.apply(.place(x: 500, y: 40, glideMs: 0))
        controller.pressBegan(at: NSPoint(x: 530, y: 70))
        XCTAssertFalse(controller.passesSlop(NSPoint(x: 533, y: 72)))
        XCTAssertTrue(controller.passesSlop(NSPoint(x: 535, y: 70)))
        controller.beginDrag()
        controller.beginDrag()
        // Where the window server put it: the pointer moved by (290, 260), and the panel with it.
        controller.panel.setFrameOrigin(NSPoint(x: 790, y: 300))
        controller.apply(.place(x: 0, y: 0, glideMs: 0))
        controller.windowServerDragEnded(at: NSPoint(x: 820, y: 330))
        controller.windowServerDragEnded(at: NSPoint(x: 820, y: 330))
        XCTAssertEqual(kinds, [.dragStarted, .dragEnded])
        XCTAssertEqual(events[1].x, 790)
        XCTAssertEqual(events[1].y, 300)
        // A place that came during the drag is dropped: Rust answers the drag end with its own
        // place (#518).
        XCTAssertEqual(controller.state.origin, NSPoint(x: 790, y: 300))
    }

    /// Bug of 5 December 2026 (the sheet opened "in very weird places", "from the old
    /// position"): when the window server's drag ends, AppKit's `frame` can still hold an earlier
    /// step of it, even the frame from before it. The drop is where the window server has the
    /// panel; reporting the lagging frame made Rust snap back to the old place while the panel
    /// stayed where it was dropped (seen on the owner's Mac: the panel at 1192, 628 top-left,
    /// Rust's place 1164, 809, the place saved before the drag).
    func testTheDropIsWhereTheWindowServerHasThePanel() {
        let controller = makeController()
        controller.serverFrame = { _ in NSRect(x: 820, y: 300, width: 96, height: 96) }
        controller.apply(.place(x: 500, y: 40, glideMs: 0))
        controller.pressBegan(at: NSPoint(x: 530, y: 70))
        controller.beginDrag()
        // AppKit's frame still says where the drag began; the pointer is a few points off.
        controller.windowServerDragEnded(at: NSPoint(x: 848, y: 333))
        XCTAssertEqual(kinds, [.dragStarted, .dragEnded])
        XCTAssertEqual(events[1].x, 820)
        XCTAssertEqual(events[1].y, 300)
        // AppKit, the window server and the drawn state agree on the drop.
        XCTAssertEqual(controller.panel.frame.origin, NSPoint(x: 820, y: 300))
        XCTAssertEqual(controller.state.origin, NSPoint(x: 820, y: 300))
    }

    /// When the window server cannot say, the drop is the press's origin moved as far as the
    /// pointer, which held the bubble at a fixed offset; never AppKit's lagging frame.
    func testWithoutTheWindowServerTheDropFollowsThePointer() {
        let controller = makeController()
        controller.serverFrame = { _ in nil }
        controller.apply(.place(x: 500, y: 40, glideMs: 0))
        controller.pressBegan(at: NSPoint(x: 530, y: 70))
        controller.beginDrag()
        controller.panel.setFrameOrigin(NSPoint(x: 792, y: 260))
        controller.windowServerDragEnded(at: NSPoint(x: 850, y: 330))
        XCTAssertEqual(events[1].x, 820)
        XCTAssertEqual(events[1].y, 300)
        XCTAssertEqual(controller.panel.frame.origin, NSPoint(x: 820, y: 300))
    }

    /// The window server's bounds come back in AppKit's bottom-left points: a panel ordered in
    /// (far off every screen, so nothing shows) is read where AppKit put it.
    func testTheWindowServersBoundsAreInAppKitPoints() throws {
        let controller = makeShownController()
        defer { controller.apply(.show(false)) }
        // The window server lists a window once the run loop has committed it.
        RunLoop.current.run(until: Date(timeIntervalSinceNow: 0.3))
        let frame = try XCTUnwrap(windowServerFrame(controller.panel))
        XCTAssertEqual(frame, controller.panel.frame)
    }

    /// Review of PR 513: a move that comes from elsewhere is left alone. When a screen goes,
    /// macOS moves the panel onto one that is there; putting it back would hide Hyper off every
    /// screen. Rust's screen change places it.
    func testAStrayMoveIsLeftAlone() {
        let controller = makeController()
        controller.apply(.place(x: 1164, y: 77, glideMs: 0))
        controller.panel.setFrameOrigin(NSPoint(x: 400, y: 300))
        XCTAssertEqual(controller.panel.frame.origin, NSPoint(x: 400, y: 300))
    }

    /// Bug of 5 December 2026: a glide ends exactly at its place, even when something moved the
    /// panel during it; a newer glide's place wins over an older one's end. A place on no
    /// screen (one that went during the glide) is never forced (review of PR 513).
    func testAGlideEndsAtItsPlaceOnAScreenThatIsThere() {
        let controller = makeController()
        let screen = [NSRect(x: 0, y: 0, width: 1512, height: 982)]
        // The panel is never ordered in here, so the glides are started by hand.
        controller.apply(.place(x: 300, y: 300, glideMs: 0))
        let first = controller.startGlide()
        controller.apply(.place(x: 400, y: 300, glideMs: 0))
        let second = controller.startGlide()
        controller.panel.setFrameOrigin(NSPoint(x: 350, y: 250))
        controller.glideEnded(first, screens: screen)
        XCTAssertTrue(controller.gliding, "an older glide's end leaves the newer one running")
        XCTAssertEqual(controller.panel.frame.origin, NSPoint(x: 350, y: 250))
        controller.glideEnded(second, screens: screen)
        XCTAssertFalse(controller.gliding)
        XCTAssertEqual(controller.panel.frame.origin, NSPoint(x: 400, y: 300))

        // Its place's screen went: macOS moved the panel onto the one left, and it stays there.
        controller.apply(.place(x: -2000, y: 1200, glideMs: 0))
        let third = controller.startGlide()
        controller.panel.setFrameOrigin(NSPoint(x: 700, y: 400))
        controller.glideEnded(third, screens: screen)
        XCTAssertEqual(controller.panel.frame.origin, NSPoint(x: 700, y: 400))
    }

    /// Review of PR 513: a press during a glide stops it where the panel is; the glide's end
    /// then leaves the drag alone, and the drag starts from what is on screen.
    func testAPressDuringAGlideStopsIt() {
        let controller = makeController()
        controller.apply(.place(x: 400, y: 300, glideMs: 0))
        let token = controller.startGlide()
        controller.panel.setFrameOrigin(NSPoint(x: 350, y: 300))
        controller.pressBegan(at: NSPoint(x: 360, y: 310))
        XCTAssertFalse(controller.gliding)
        controller.glideEnded(token, screens: [NSRect(x: 0, y: 0, width: 1512, height: 982)])
        XCTAssertEqual(controller.panel.frame.origin, NSPoint(x: 350, y: 300))
        controller.pressMoved(to: NSPoint(x: 460, y: 310))
        XCTAssertEqual(controller.panel.frame.origin, NSPoint(x: 450, y: 300))
        controller.pressEnded(at: NSPoint(x: 460, y: 310))
    }

    /// Review of PR 513, the wiring: a real glide (the panel ordered in, far off every screen)
    /// ends through AppKit's own animation completion, which clears `gliding`, and it lands on
    /// its place. With the animator's `setFrameOrigin` the completion ran but the window never
    /// moved: the snap's glide left Hyper where it was dropped.
    func testARealGlideEndsThroughItsCompletion() {
        let controller = makeShownController()
        defer {
            // The glide ends before the test returns, even when an assertion below fails (#1137).
            settle { !controller.gliding }
            controller.apply(.show(false))
        }
        controller.apply(.place(x: offscreen + 200, y: offscreen, glideMs: 60))
        XCTAssertTrue(controller.gliding)
        settle { !controller.gliding }
        XCTAssertFalse(controller.gliding, "the completion ran")
        XCTAssertEqual(controller.panel.frame.origin, NSPoint(x: offscreen + 200, y: offscreen))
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

    /// AC-20: a command received during a drag is applied after it (R-47); a place is dropped,
    /// since Rust answers the drag end with the bubble's place (#518).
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
        XCTAssertEqual(controller.state.origin, NSPoint(x: 10, y: 0))
        XCTAssertEqual(controller.panel.frame.origin, NSPoint(x: 10, y: 0))
    }

    /// #518: a screen change during a drag makes Rust send a place (Reaffirm or Place) that waits
    /// in the queue; Rust answers the drag end with the drop's place. Even when that answer comes
    /// inline, during the drag-ended callback, the queued place never lands after it and pulls
    /// the bubble back to where it was before the drag.
    func testAPlaceQueuedDuringADragNeverLandsAfterTheDropsPlace() {
        _ = NSApplication.shared
        events = []
        var controller: BubbleController!
        controller = BubbleController(emit: { [unowned self] event in
            self.events.append(event)
            // Rust answering at once: the drop's place, 12 pt in from where it was let go.
            if event.kind == .dragEnded {
                controller.apply(.place(x: event.x, y: event.y - 12, glideMs: 0))
            }
        })
        _ = kept(controller!)
        controller.view.reduceMotion = { false }
        controller.apply(.place(x: 500, y: 40, glideMs: 0))
        controller.pressBegan(at: NSPoint(x: 510, y: 50))
        controller.pressMoved(to: NSPoint(x: 710, y: 350))
        // The screen change's answer, the place from before the drag, arrives mid-drag.
        controller.apply(.place(x: 500, y: 40, glideMs: 0))
        controller.apply(.ring(on: true, breathe: false))
        controller.pressEnded(at: NSPoint(x: 710, y: 350))
        XCTAssertEqual(kinds, [.dragStarted, .dragEnded])
        XCTAssertEqual(controller.state.origin, NSPoint(x: 700, y: 328))
        XCTAssertEqual(controller.panel.frame.origin, NSPoint(x: 700, y: 328))
        // What else waited is still applied.
        XCTAssertTrue(controller.state.ringOn)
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
        changed(.waitingKind(.connector)) { $0.waitingKind = .connector }
        changed(.waitingKind(.none)) { $0.waitingKind = .none }
        changed(.sheetOpen(true)) { $0.sheetOpen = true }
        changed(.activity(.listening)) { $0.activity = .listening }
        changed(.activity(.working)) { $0.activity = .working }
        changed(.activity(.done)) { $0.activity = .done }
        changed(.activity(.error)) { $0.activity = .error }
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

    /// The keys of every animation attached to the bubble's layers, sorted.
    private func keys(_ controller: BubbleController) -> [String] {
        attached(controller).map(\.0).sorted()
    }

    /// Waits until the finite effects have ended and only `expected` stays attached (or the
    /// timeout passes), then asserts exactly that, by key.
    private func settle(
        _ controller: BubbleController, to expected: [String], _ message: String, timeout: TimeInterval = 5
    ) {
        let deadline = Date(timeIntervalSinceNow: timeout)
        while keys(controller) != expected.sorted(), Date() < deadline {
            RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.05))
        }
        XCTAssertEqual(keys(controller), expected.sorted(), message)
    }

    /// Takes the view out of the panel, which a test orders in off every screen: there Core
    /// Animation never retires a finished animation, as nothing of that window is ever drawn.
    /// Out of a window the view's layers behave as Hyper's own tests see them. The controller
    /// still draws every command through the view.
    private func detachView(_ controller: BubbleController) {
        controller.panel.contentView = NSView()
    }

    private static let aliveLoops = ["breath", "blink", "float", "sway", "hands"]

    /// AC-20, R-46: after each command, once its finite effects (a wave, done's hop and spark, a
    /// fade, the dot easing home) have ended, the animations attached are exactly those the state
    /// allows: the waiting mode's loops while idle (alive's five, or none for still), the orbit
    /// while working, none while listening, done or in error, none at all while hidden. Run for
    /// both waiting modes the owner may choose (`bubbleWaitingMode`). The mark's moment is tested
    /// on its own (`testTheWaitingKindDrawsHypersMarkAndTheMomentFollowsTheRing`).
    func testExactlyTheStatesAnimationsRemain() {
        for waiting in [HyperMode.alive, .still] {
            let controller = makeController()
            detachView(controller)
            controller.view.setWaiting(waiting)
            let idle = waiting == .alive ? Self.aliveLoops : []
            let steps: [(BubbleCommand, [String])] = [
                (.place(x: offscreen, y: offscreen, glideMs: 0), []),
                (.show(true), idle),
                (.label("x"), idle), (.label(nil), idle),
                (.ring(on: true, breathe: false), idle),
                (.sheetOpen(true), idle), (.sheetOpen(false), idle),
                (.activity(.listening), []), (.level(0.4), []), (.activity(.listening), []),
                (.activity(.working), ["orbit"]),
                (.activity(.done), []), (.activity(.idle), idle),
                (.activity(.listening), []), (.activity(.working), ["orbit"]),
                (.activity(.error), []), (.activity(.idle), idle),
                (.activity(.working), ["orbit"]),
                (.show(false), []),
                (.activity(.idle), []), (.ring(on: true, breathe: true), []), (.label("y"), []),
            ]
            for (command, expected) in steps {
                controller.apply(command)
                settle(controller, to: expected, "\(waiting): \(command)")
                XCTAssertFalse(controller.view.hyper.levelTimerRunning, "no level timer: Rust sends the level")
            }
        }
    }

    /// AC-20, R-46: waiting still, after the commands and 1 s, nothing at all is attached.
    func testWaitingStillAttachesNothingAtRest() {
        let controller = makeController()
        detachView(controller)
        controller.view.setWaiting(.still)
        for command: BubbleCommand in [
            .place(x: offscreen, y: offscreen, glideMs: 0), .show(true),
            .place(x: offscreen + 40, y: offscreen, glideMs: 0), .ring(on: true, breathe: false),
            .sheetOpen(true), .sheetOpen(false), .activity(.listening), .activity(.idle),
        ] {
            controller.apply(command)
        }
        RunLoop.main.run(until: Date(timeIntervalSinceNow: 1))
        XCTAssertEqual(keys(controller), [])
        controller.apply(.show(false))
    }

    /// The draw is idempotent: a `.place`, and identical commands replayed after a drag, attach
    /// nothing new and restart nothing.
    func testPlaceAndReplayedCommandsAttachNothing() {
        let controller = makeShownController()
        controller.apply(.ring(on: true, breathe: false))
        func identities() -> [String: ObjectIdentifier] {
            Dictionary(attached(controller).map { ($0.0, ObjectIdentifier($0.1)) }, uniquingKeysWith: { a, _ in a })
        }
        let before = identities()
        XCTAssertFalse(before.isEmpty)
        controller.apply(.place(x: offscreen + 50, y: offscreen, glideMs: 0))
        XCTAssertEqual(identities(), before, "place")
        controller.pressBegan(at: NSPoint(x: offscreen + 60, y: offscreen + 10))
        controller.pressMoved(to: NSPoint(x: offscreen + 90, y: offscreen + 10))
        controller.apply(.ring(on: true, breathe: false))
        controller.apply(.sheetOpen(false))
        controller.apply(.activity(.idle))
        controller.pressEnded(at: NSPoint(x: offscreen + 90, y: offscreen + 10))
        XCTAssertEqual(identities(), before, "replayed after the drag")
        controller.apply(.show(false))
    }

    /// Start-up: a bubble that is never shown (Show while idle off) never builds Hyper's layers,
    /// whatever commands it receives.
    func testANeverShownBubbleBuildsNoHyper() {
        let controller = makeController()
        for command: BubbleCommand in [
            .place(x: offscreen, y: offscreen, glideMs: 0), .activity(.listening), .level(0.5),
            .activity(.working), .label("x"), .ring(on: true, breathe: true), .sheetOpen(true),
            .activity(.idle),
        ] {
            controller.apply(command)
        }
        XCTAssertFalse(controller.view.hyperBuilt)
        controller.apply(.show(true))
        XCTAssertTrue(controller.view.hyperBuilt)
        // Built on the first show without implicit animations: only what idle allows, the
        // waiting mode's loops, is attached.
        XCTAssertEqual(keys(controller), bubbleWaitingMode == .alive ? Self.aliveLoops.sorted() : [])
        controller.apply(.show(false))
    }

    /// R-46: with Reduce motion (the hook pinned) nothing repeats in any state, the hover wave does not play and no small-movement timer is armed.
    func testReduceMotionLeavesNothingRepeating() {
        let controller = makeController()
        controller.view.reduceMotion = { true }
        let commands: [BubbleCommand] = [
            .place(x: offscreen, y: offscreen, glideMs: 0), .show(true), .label("x"),
            .ring(on: true, breathe: true), .sheetOpen(true), .sheetOpen(false),
            .activity(.listening), .level(0.5), .activity(.working), .activity(.done),
            .activity(.idle), .activity(.error), .activity(.idle),
        ]
        for command in commands {
            controller.apply(command)
            RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.05))
            XCTAssertTrue(
                attached(controller).allSatisfy { $0.1.repeatCount != .infinity }, "\(command)")
            XCTAssertNil(controller.view.hyper.handLayers[0].animation(forKey: HyperEffect.waveKey))
            XCTAssertFalse(controller.view.hyper.gestureScheduled, "\(command)")
        }
        controller.apply(.show(false))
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

    /// Spec 391, R-3, AC-1 (slice 1b): the hover label shows Rust's text beside the bubble while
    /// the bubble shows, and goes when Rust sends none. Its panel never takes the keyboard, never
    /// activates the app and lets clicks through (R-2).
    func testTheLabelShowsRustsTextAndGoes() {
        let controller = makeController()
        let label = controller.labelPanel
        XCTAssertTrue(label.styleMask.contains(.nonactivatingPanel))
        XCTAssertFalse(label.canBecomeKey)
        XCTAssertFalse(label.canBecomeMain)
        XCTAssertTrue(label.ignoresMouseEvents)
        XCTAssertEqual(label.level, controller.panel.level)
        XCTAssertFalse(controller.labelShowing)

        controller.apply(.label("Hold Fn to talk · Click to open"))
        XCTAssertFalse(controller.labelShowing, "not while the bubble is hidden")
        controller.apply(.show(true))
        XCTAssertTrue(controller.labelShowing)
        XCTAssertEqual(controller.labelText, "Hold Fn to talk · Click to open")
        XCTAssertTrue(label.isVisible)
        XCTAssertFalse(label.isKeyWindow)
        XCTAssertFalse(NSApplication.shared.isActive && NSApplication.shared.keyWindow == label)

        controller.apply(.label(nil))
        XCTAssertFalse(controller.labelShowing)
        XCTAssertFalse(label.isVisible)
        controller.apply(.show(false))
    }

    /// Slice 1b: the label never trails behind a moving bubble: it hides while a drag runs and,
    /// if Rust still wants it, comes back once the drag ends.
    func testTheLabelHidesDuringADrag() {
        let controller = makeController()
        controller.apply(.show(true))
        controller.apply(.label("2 waiting · Click to see"))
        controller.pressBegan(at: NSPoint(x: 0, y: 0))
        controller.pressMoved(to: NSPoint(x: 10, y: 0))
        XCTAssertFalse(controller.labelShowing)
        controller.pressEnded(at: NSPoint(x: 10, y: 0))
        XCTAssertTrue(controller.labelShowing)
        controller.apply(.show(false))
        XCTAssertFalse(controller.labelShowing)
    }

    /// Review of PR 456: the label never shows over the sheet or a dictation, even if a label
    /// command reaches Swift after the hide (Rust's show and hide run on different threads).
    func testTheLabelNeverShowsOverTheSheetOrADictation() {
        let controller = makeController()
        controller.apply(.show(true))
        controller.apply(.label("Hold Fn to talk · Click to open"))
        XCTAssertTrue(controller.labelShowing)
        controller.apply(.sheetOpen(true))
        XCTAssertFalse(controller.labelShowing)
        controller.apply(.sheetOpen(false))
        XCTAssertTrue(controller.labelShowing)
        controller.apply(.activity(.listening))
        XCTAssertFalse(controller.labelShowing)
        controller.apply(.activity(.idle))
        XCTAssertTrue(controller.labelShowing)
        controller.apply(.show(false))
    }

    /// R-7, review of PR 456: during a dictation a press that moves is not a drag: no drag
    /// starts, the bubble stays, and the press ends as a click (which Rust ignores while busy).
    func testNoDragDuringADictation() {
        let controller = makeController()
        controller.apply(.place(x: 300, y: 300, glideMs: 0))
        controller.apply(.activity(.listening))
        controller.pressBegan(at: NSPoint(x: 310, y: 310))
        controller.pressMoved(to: NSPoint(x: 400, y: 310))
        XCTAssertFalse(controller.mayDrag)
        controller.pressEnded(at: NSPoint(x: 400, y: 310))
        XCTAssertEqual(kinds, [.click])
        XCTAssertEqual(controller.panel.frame.origin, NSPoint(x: 300, y: 300))
        controller.apply(.activity(.idle))
        XCTAssertTrue(controller.mayDrag)
    }

    /// Slice 1b: the label sits beside the bubble, 8 pt away: above it in the lower half of the
    /// usable area, below it in the upper half; centred on it and slid to stay 12 pt inside.
    func testTheLabelSitsBesideTheBubbleInsideTheScreen() {
        let visible = NSRect(x: 0, y: 72, width: 1512, height: 885)
        let size = NSSize(width: 200, height: 24)
        // Bottom centre: above, centred.
        let bottom = labelFrame(
            bubble: NSRect(x: 708, y: 84, width: 96, height: 96), size: size, visible: visible)
        XCTAssertEqual(bottom, NSRect(x: 656, y: 188, width: 200, height: 24))
        // Top right corner: below, slid left to stay 12 pt inside.
        let top = labelFrame(
            bubble: NSRect(x: 1404, y: 849, width: 96, height: 96), size: size, visible: visible)
        XCTAssertEqual(top, NSRect(x: 1300, y: 817, width: 200, height: 24))
        // Left edge, low: above, slid right.
        let left = labelFrame(
            bubble: NSRect(x: 12, y: 200, width: 96, height: 96), size: size, visible: visible)
        XCTAssertEqual(left.minX, 12)
        XCTAssertEqual(left.minY, 304)
        for frame in [bottom, top, left] {
            XCTAssertTrue(visible.contains(frame))
        }
    }

    /// Issue 410: scrolling over the bubble does nothing: no event goes to Rust and it does not
    /// move.
    func testScrollingOverTheBubbleDoesNothing() throws {
        let controller = makeController()
        controller.apply(.place(x: 300, y: 300, glideMs: 0))
        let cg = try XCTUnwrap(
            CGEvent(
                scrollWheelEvent2Source: nil, units: .pixel, wheelCount: 2, wheel1: 10, wheel2: 4,
                wheel3: 0))
        let scroll = try XCTUnwrap(NSEvent(cgEvent: cg))
        controller.view.scrollWheel(with: scroll)
        XCTAssertEqual(kinds, [])
        XCTAssertEqual(controller.panel.frame.origin, NSPoint(x: 300, y: 300))
    }

    /// R-2, issue 410 (item 5): the bubble's Swift never makes a window key or main, never orders
    /// one to the front the activating way, and never activates the app. `orderFrontRegardless`
    /// is the one ordering call, and it neither activates nor makes key. Comments are left out.
    /// The one exception is the quick panel's ask box (spec 1049, R-1, 5.4): it takes the keyboard
    /// only on Rust's `focus_box(true)`, by the one line pinned here; giving it back is Rust's
    /// `pass_key_on` (review of slice 2, item 3).
    func testTheSourcesNeverTakeFocus() throws {
        let allowed = ["QuickPanelController.swift": ["makeKey": ["var takeKey: @MainActor (QuickPanel) -> Void = { $0.makeKey() }"]]]
        let sources = URL(fileURLWithPath: #filePath)
            .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
            .appendingPathComponent("Sources/HyperMeBubble")
        let files = try FileManager.default.contentsOfDirectory(
            at: sources, includingPropertiesForKeys: nil
        ).filter { $0.pathExtension == "swift" }
        XCTAssertFalse(files.isEmpty)
        for file in files {
            let code = try String(contentsOf: file, encoding: .utf8)
                .split(separator: "\n")
                .filter { !$0.trimmingCharacters(in: .whitespaces).hasPrefix("//") }
                .joined(separator: "\n")
            for call in ["makeKey", "makeMain", "orderFront(", "activate(", "becomeKey()"] {
                let lines = code.split(separator: "\n")
                    .map { $0.trimmingCharacters(in: .whitespaces) }
                    .filter { $0.contains(call) }
                XCTAssertEqual(
                    lines, allowed[file.lastPathComponent]?[call] ?? [],
                    "\(file.lastPathComponent) calls \(call)")
            }
        }
    }

    /// The voice level is kept between 0 and 1 while listening.
    func testTheLevelIsClamped() {
        let controller = makeController()
        controller.apply(.activity(.listening))
        controller.apply(.level(0.7))
        XCTAssertEqual(controller.state.level, 0.7)
        controller.apply(.level(3))
        XCTAssertEqual(controller.state.level, 1)
        controller.apply(.level(-1))
        XCTAssertEqual(controller.state.level, 0)
        // Review of PR 462: NaN and infinities are dropped, not drawn.
        controller.apply(.level(0.3))
        controller.apply(.level(.nan))
        XCTAssertEqual(controller.state.level, 0.3)
        controller.apply(.level(.infinity))
        XCTAssertEqual(controller.state.level, 0.3)
    }

    /// Review of PR 462: a level that reaches Swift out of order with the activity is dropped
    /// unless the bubble listens, and each activity change starts the level at 0, so no stale
    /// level is ever drawn.
    func testALevelCountsOnlyWhileListening() {
        let controller = makeController()
        controller.apply(.level(0.8))
        XCTAssertEqual(controller.state.level, 0)
        controller.apply(.activity(.listening))
        controller.apply(.level(0.8))
        XCTAssertEqual(controller.state.level, 0.8)
        controller.apply(.activity(.working))
        XCTAssertEqual(controller.state.level, 0)
        controller.apply(.level(0.5))
        XCTAssertEqual(controller.state.level, 0)
    }

    /// Review of PR 462: done and error are after the dictation, so the bubble may be dragged
    /// then; only listening and working hold it (R-7).
    func testTheBubbleMayBeDraggedDuringDoneAndError() {
        let controller = makeController()
        for activity in [BubbleActivity.idle, .done, .error] {
            controller.apply(.activity(activity))
            XCTAssertTrue(controller.mayDrag, "\(activity)")
        }
        for activity in [BubbleActivity.listening, .working] {
            controller.apply(.activity(activity))
            XCTAssertFalse(controller.mayDrag, "\(activity)")
        }
    }

    /// Owner's rule of 4 December 2026: the sheet-open command carries where the sheet lies, kept
    /// as the `HyperPanel` Hyper looks at; closing clears it. The C interface's byte maps 1 to 6 onto
    /// upLeft, above, upRight, downLeft, below, downRight, and anything else onto none.
    func testTheSheetCommandCarriesItsSide() {
        let controller = makeController()
        controller.apply(.sheetOpen(true, side: 1))
        XCTAssertTrue(controller.state.sheetOpen)
        XCTAssertEqual(controller.state.sheetSide, .upLeft)
        controller.apply(.sheetOpen(false, side: 1))
        XCTAssertFalse(controller.state.sheetOpen)
        XCTAssertNil(controller.state.sheetSide, "a closed sheet lies nowhere")
        let sides: [HyperPanel?] = (0...7).map { HyperPanel(raw: UInt8($0)) }
        XCTAssertEqual(sides, [nil, .upLeft, .above, .upRight, .downLeft, .below, .downRight, nil])
    }

    // MARK: Hyper in the bubble

    /// A controller whose bubble shows (off every screen) with the Reduce motion hook pinned.
    private func makeShownController(reduceMotion: Bool = false) -> BubbleController {
        let controller = makeController()
        controller.view.reduceMotion = { reduceMotion }
        controller.apply(.place(x: offscreen, y: offscreen, glideMs: 0))
        controller.apply(.show(true))
        return controller
    }

    /// Every animation attached to the bubble's layers, masks included, with its key.
    private func attached(_ controller: BubbleController) -> [(String, CAAnimation)] {
        controller.view.layer.map(layerTree)?.flatMap { layer in
            (layer.animationKeys() ?? []).compactMap { key in layer.animation(forKey: key).map { (key, $0) } }
        } ?? []
    }

    /// R-46: the bubble draws Hyper, sized to the 96 pt cell, in every build; the placeholder dot
    /// is gone, and so is the ring's placeholder (D-16: Hyper's mark replaces it).
    func testTheBubbleDrawsHyperInTheCell() {
        let view = makeController().view
        XCTAssertTrue(view.hyper.superlayer === view.drawing)
        XCTAssertTrue(view.drawing.superlayer === view.layer)
        XCTAssertEqual(view.hyper.frame, CGRect(x: 0, y: 0, width: 96, height: 96))
        XCTAssertEqual(view.drawing.sublayers?.count, 1, "Hyper, nothing else: no ring")
        XCTAssertEqual(view.drawing.sublayers?.last, view.hyper)
    }

    /// R-51, AC-22: each activity shows its own mode, in Rust's order: Recording, Locked, working,
    /// done or error, then idle back to waiting alive. Swift only follows the commands.
    func testEachActivityShowsItsMode() {
        let controller = makeShownController()
        let hyper = controller.view.hyper
        XCTAssertEqual(hyper.mode, bubbleWaitingMode, "waiting")
        for end in [BubbleActivity.done, .error] {
            controller.apply(.activity(.listening))
            XCTAssertEqual(hyper.mode, .listening)
            controller.apply(.activity(.listening))
            XCTAssertEqual(hyper.mode, .listening, "Locked")
            controller.apply(.activity(.working))
            XCTAssertEqual(hyper.mode, .working)
            controller.apply(.activity(end))
            XCTAssertEqual(hyper.mode, end == .done ? .done : .error)
            controller.apply(.activity(.idle))
            XCTAssertEqual(hyper.mode, bubbleWaitingMode)
        }
        controller.apply(.show(false))
    }

    /// R-46, AC-20: hidden, Hyper attaches nothing and arms no timer whatever the commands say;
    /// shown again, it shows what the state says.
    func testHiddenRunsNothingAndResumesTheState() {
        let controller = makeShownController()
        let hyper = controller.view.hyper
        controller.apply(.show(false))
        XCTAssertTrue(attached(controller).isEmpty)
        XCTAssertFalse(hyper.gestureScheduled)
        for command: BubbleCommand in [
            .activity(.listening), .level(0.7), .activity(.working), .ring(on: true, breathe: true),
            .label("Hold Fn to talk"), .sheetOpen(true),
        ] {
            controller.apply(command)
            XCTAssertTrue(attached(controller).isEmpty, "\(command)")
            XCTAssertFalse(hyper.gestureScheduled, "\(command)")
            XCTAssertFalse(hyper.listeningForReduceMotion, "\(command)")
            XCTAssertEqual(hyper.mode, .still, "\(command)")
        }
        controller.apply(.show(true))
        XCTAssertEqual(hyper.mode, .working)
        XCTAssertEqual(hyper.panel, .above, "an open sheet with no side: straight above")
        XCTAssertNotNil(hyper.dotGroup.animation(forKey: HyperEffect.orbitKey))
        XCTAssertNil(hyper.mark.animation(forKey: HyperEffect.markKey), "no moment replayed")
        controller.apply(.activity(.idle))
        controller.apply(.sheetOpen(false))
        XCTAssertTrue(hyper.gestureScheduled, "waiting again: the next small movement is armed")
        controller.apply(.show(false))
        XCTAssertFalse(hyper.gestureScheduled)
        controller.apply(.show(true))
        XCTAssertEqual(hyper.mode, bubbleWaitingMode)
        XCTAssertEqual(hyper.dotCore.colors as? [CGColor], HyperLayer.violetDot, "R-51: violet while waiting")
        controller.apply(.show(false))
    }

    /// Spec 1276, AC-1 (R-4): with nobody to see it, Hyper stays on screen with nothing attached and no
    /// timer, whatever arrives; then it shows what is
    /// true and replays nothing.
    func testNobodyToSeeItRunsNothing() {
        let controller = makeShownController()
        let hyper = controller.view.hyper
        XCTAssertTrue(hyper.gestureScheduled)
        controller.apply(.awake(false))
        XCTAssertFalse(hyper.isHidden)
        for command: BubbleCommand in [
            .waitingKind(.meeting), .ring(on: true, breathe: true), .label("Hold Fn to talk"), .sheetOpen(true),
            .sheetOpen(false),
        ] {
            controller.apply(command)
            XCTAssertTrue(attached(controller).isEmpty, "\(command)")
            XCTAssertFalse(hyper.gestureScheduled, "\(command)")
            XCTAssertFalse(hyper.listeningForReduceMotion, "\(command)")
        }
        // What waited is gone: its mark goes at once, with no fade.
        controller.apply(.waitingKind(.none))
        XCTAssertTrue(attached(controller).isEmpty)
        XCTAssertEqual(hyper.mark.opacity, 0)
        controller.apply(.waitingKind(.meeting))
        controller.apply(.awake(true))
        XCTAssertEqual(hyper.mode, bubbleWaitingMode)
        XCTAssertEqual(hyper.waitingMark, .meeting)
        XCTAssertNil(hyper.mark.animation(forKey: HyperEffect.markKey), "no moment replayed")
        XCTAssertTrue(hyper.gestureScheduled)
        controller.apply(.show(false))
    }

    /// Spec 1276, AC-1 (R-4): shown for the first time with nobody there, Hyper is on screen, at rest,
    /// with what waits.
    func testAFirstShowWithNobodyThereDrawsHyper() {
        let controller = makeController()
        controller.apply(.awake(false))
        controller.apply(.waitingKind(.meeting))
        XCTAssertFalse(controller.view.hyperBuilt)
        controller.apply(.place(x: offscreen, y: offscreen, glideMs: 0))
        controller.apply(.show(true))
        XCTAssertTrue(controller.view.hyperBuilt)
        let hyper = controller.view.hyper
        XCTAssertFalse(hyper.isHidden)
        XCTAssertEqual(hyper.mark.opacity, 1)
        XCTAssertTrue(attached(controller).isEmpty)
        XCTAssertFalse(hyper.gestureScheduled)
        controller.apply(.awake(true))
        XCTAssertTrue(hyper.gestureScheduled)
        controller.apply(.show(false))
    }

    /// Spec 1276, section 5: awake applies in the middle of a drag, not at its end.
    func testAwakeAppliesDuringADrag() {
        let controller = makeShownController()
        let at = controller.panel.frame.origin
        controller.pressBegan(at: at)
        controller.pressMoved(to: NSPoint(x: at.x + 50, y: at.y))
        XCTAssertTrue(controller.dragging)
        controller.apply(.awake(false))
        XCTAssertTrue(attached(controller).isEmpty)
        XCTAssertFalse(controller.view.hyper.gestureScheduled)
        controller.pressEnded(at: NSPoint(x: at.x + 50, y: at.y))
        controller.apply(.show(false))
    }

    /// Spec 1276, AC-1 (R-1): a dictation draws its pill whatever was said about who is there, and Hyper
    /// rests again after it.
    func testADictationShowsWithNobodyThere() {
        let controller = makeShownController()
        let hyper = controller.view.hyper
        controller.apply(.awake(false))
        controller.apply(.activity(.listening))
        XCTAssertEqual(hyper.mode, .listening)
        controller.apply(.activity(.working))
        XCTAssertEqual(hyper.mode, .working)
        controller.apply(.activity(.idle))
        XCTAssertTrue(attached(controller).isEmpty)
        XCTAssertFalse(hyper.gestureScheduled)
        controller.apply(.show(false))
    }

    /// R-47, R-51, AC-22: each level command draws the bars once while listening and shown, and
    /// nothing runs between commands.
    func testEachLevelDrawsOnceOnlyWhileListening() {
        let controller = makeShownController()
        let view = controller.view
        controller.apply(.level(0.5))
        XCTAssertEqual(view.levelsDrawn, 0, "not before listening")
        controller.apply(.activity(.listening))
        let quiet = view.hyper.barLayers.map(\.bounds.height)
        controller.apply(.level(0.3))
        XCTAssertEqual(view.levelsDrawn, 1)
        controller.apply(.level(0.9))
        XCTAssertEqual(view.levelsDrawn, 2)
        XCTAssertNotEqual(view.hyper.barLayers.map(\.bounds.height), quiet, "the bars follow the voice")
        // R-51: each level command draws once, the same value again included (a level held at 1
        // still moves the bars).
        controller.apply(.level(1))
        controller.apply(.level(1))
        XCTAssertEqual(view.levelsDrawn, 4)
        XCTAssertFalse(view.hyper.levelTimerRunning)
        controller.apply(.ring(on: true, breathe: false))
        XCTAssertEqual(view.levelsDrawn, 4, "other commands draw no level")
        controller.apply(.activity(.working))
        controller.apply(.level(0.4))
        XCTAssertEqual(view.levelsDrawn, 4, "not while working")
        controller.apply(.activity(.listening))
        controller.apply(.show(false))
        controller.apply(.level(0.4))
        XCTAssertEqual(view.levelsDrawn, 4, "not while hidden")
    }

    /// R-46: a new dictation always starts from quiet bars, never the last one's tall ones.
    func testANewDictationStartsFromQuietBars() {
        let controller = makeShownController()
        let hyper = controller.view.hyper
        controller.apply(.activity(.listening))
        let quiet = hyper.barLayers.map(\.bounds.height).max()!
        controller.apply(.level(1))
        XCTAssertGreaterThan(hyper.barLayers.map(\.bounds.height).max()!, quiet)
        controller.apply(.activity(.working))
        controller.apply(.activity(.done))
        controller.apply(.activity(.idle))
        controller.apply(.activity(.listening))
        XCTAssertLessThanOrEqual(hyper.barLayers.map(\.bounds.height).max()!, quiet + 0.001)
        controller.apply(.show(false))
    }

    /// R-10, R-47: the sheet opening turns Hyper to the side Rust sent and closing turns it back;
    /// the placeholder's dimming is gone. Each of the six sides reaches Hyper, a side that changes
    /// while open turns it again, and an open sheet with side 0 falls back to straight above.
    func testTheSheetTurnsHyperToItsSideWithoutDimming() {
        let controller = makeShownController()
        let view = controller.view
        let sides: [(UInt8, HyperPanel)] = [
            (1, .upLeft), (2, .above), (3, .upRight), (4, .downLeft), (5, .below), (6, .downRight),
        ]
        for (raw, panel) in sides {
            controller.apply(.sheetOpen(true, side: raw))
            XCTAssertEqual(view.hyper.panel, panel, "side \(raw)")
            XCTAssertEqual(view.drawing.opacity, 1)
            XCTAssertEqual(view.hyper.opacity, 1)
        }
        controller.apply(.sheetOpen(false))
        XCTAssertNil(view.hyper.panel)
        controller.apply(.sheetOpen(true, side: 0))
        XCTAssertEqual(view.hyper.panel, .above, "open with no side: straight above")
        controller.apply(.sheetOpen(false))
        XCTAssertNil(view.hyper.panel)
        controller.apply(.show(false))
    }

    /// R-10: hidden while the sheet moves, Hyper shows the latest side when shown again.
    func testShownAgainHyperLooksAtTheLatestSide() {
        let controller = makeShownController()
        controller.apply(.sheetOpen(true, side: 1))
        controller.apply(.show(false))
        controller.apply(.sheetOpen(true, side: 6))
        controller.apply(.show(true))
        XCTAssertEqual(controller.view.hyper.panel, .downRight)
        controller.apply(.show(false))
    }

    /// R-47: Hyper waves once when Rust sends a label, not when the pointer enters; a new text
    /// for a label already showing does not wave again.
    func testALabelFromRustWavesOnce() {
        let controller = makeShownController()
        let hand = controller.view.hyper.handLayers[0]
        controller.pointerEntered()
        XCTAssertNil(hand.animation(forKey: HyperEffect.waveKey), "pointer entry alone does not wave")
        controller.apply(.label("Hold Fn to talk"))
        XCTAssertNotNil(hand.animation(forKey: HyperEffect.waveKey))
        hand.removeAllAnimations()
        controller.apply(.label("2 waiting · Click to see"))
        XCTAssertNil(hand.animation(forKey: HyperEffect.waveKey), "the same hover: no second wave")
        controller.apply(.label(nil))
        controller.apply(.label("Hold Fn to talk"))
        XCTAssertNotNil(hand.animation(forKey: HyperEffect.waveKey), "a new hover waves")
        controller.apply(.show(false))
    }

    /// D-16, R-12: the waiting kind reaches Hyper's mark, shown or hidden; what waits shows
    /// still, and the moment plays only when the ring turns on with breathe while shown (Rust:
    /// something arrived). A repeat plays nothing; asked for while hidden it is dropped. With
    /// Reduce motion Hyper plays its own opacity fade. No ring is drawn on Hyper.
    func testTheWaitingKindDrawsHypersMarkAndTheMomentFollowsTheRing() {
        let controller = makeShownController()
        let hyper = controller.view.hyper
        controller.apply(.waitingKind(.meeting))
        XCTAssertEqual(hyper.waitingMark, .meeting)
        XCTAssertNil(hyper.mark.animation(forKey: HyperEffect.markKey), "the kind alone plays nothing")
        controller.apply(.ring(on: true, breathe: false))
        XCTAssertNil(hyper.mark.animation(forKey: HyperEffect.markKey), "there at start: still")
        controller.apply(.ring(on: true, breathe: true))
        XCTAssertNotNil(hyper.mark.animation(forKey: HyperEffect.markKey), "something arrived")
        hyper.mark.removeAllAnimations()
        controller.apply(.ring(on: true, breathe: true))
        XCTAssertNil(hyper.mark.animation(forKey: HyperEffect.markKey), "a repeat plays nothing")
        controller.apply(.waitingKind(.connector))
        XCTAssertEqual(hyper.waitingMark, .connector, "a more urgent kind swaps the icon")
        controller.apply(.ring(on: false, breathe: false))
        controller.apply(.waitingKind(.none))
        XCTAssertEqual(hyper.waitingMark, .none)
        controller.apply(.show(false))
        controller.apply(.waitingKind(.task))
        controller.apply(.ring(on: true, breathe: true))
        XCTAssertEqual(hyper.waitingMark, .task, "recorded while hidden")
        XCTAssertNil(hyper.mark.animation(forKey: HyperEffect.markKey), "no moment while hidden")
        controller.apply(.show(true))
        XCTAssertNil(hyper.mark.animation(forKey: HyperEffect.markKey), "asked while hidden: dropped")
        controller.apply(.ring(on: false, breathe: false))
        controller.view.reduceMotion = { true }
        controller.apply(.ring(on: true, breathe: true))
        let fade = hyper.mark.animation(forKey: HyperEffect.markKey)
        XCTAssertNotNil(fade, "Reduce motion: the fade")
        XCTAssertFalse(fade is CAAnimationGroup, "the opacity fade, not the full moment")
        controller.apply(.show(false))
    }

    /// Hyper is built on the first show (lazily): a kind sent before that shows at once, still.
    func testAKindSentBeforeHyperIsBuiltShowsOnFirstShow() {
        let controller = makeController()
        controller.apply(.place(x: offscreen, y: offscreen, glideMs: 0))
        controller.apply(.waitingKind(.other))
        controller.apply(.ring(on: true, breathe: true))
        XCTAssertFalse(controller.view.hyperBuilt)
        controller.apply(.show(true))
        XCTAssertEqual(controller.view.hyper.waitingMark, .other)
        XCTAssertEqual(controller.view.hyper.mark.opacity, 1, "shown, still")
        XCTAssertNil(controller.view.hyper.mark.animation(forKey: HyperEffect.markKey))
        controller.apply(.show(false))
    }

    /// The C interface's numbers, agreed with the behaviour side: anything else is ignored.
    func testTheWaitingKindsNumbers() {
        XCTAssertEqual(BubbleWaitingKind(rawValue: 0), BubbleWaitingKind.none)
        XCTAssertEqual(BubbleWaitingKind(rawValue: 1), .task)
        XCTAssertEqual(BubbleWaitingKind(rawValue: 2), .meeting)
        XCTAssertEqual(BubbleWaitingKind(rawValue: 3), .connector)
        XCTAssertEqual(BubbleWaitingKind(rawValue: 4), .other)
        XCTAssertNil(BubbleWaitingKind(rawValue: 5))
    }

    /// A change of backing scale (a move to another screen) reaches every part of Hyper, its
    /// masks and its mark; before AppKit's first call the view starts at the main screen's scale.
    func testTheBackingScaleReachesHyper() throws {
        let view = makeController().view
        let start = NSScreen.main?.backingScaleFactor ?? 2
        _ = view.hyper
        let layers = layerTree(try XCTUnwrap(view.layer))
        XCTAssertTrue(layers.contains { $0 === view.hyper.mark })
        let masks = layers.compactMap(\.mask)
        XCTAssertFalse(masks.isEmpty)
        XCTAssertTrue(masks.allSatisfy { mask in layers.contains { $0 === mask } }, "masks are walked")
        for layer in layers {
            XCTAssertEqual(layer.contentsScale, start)
        }
        view.applyBackingScale(3)
        for layer in layers {
            XCTAssertEqual(layer.contentsScale, 3)
            XCTAssertEqual(layer.rasterizationScale, 3)
        }
        // Hyper built after a change of scale is drawn at it.
        let later = makeController().view
        later.applyBackingScale(3)
        XCTAssertTrue(later.hyper.allSublayers().allSatisfy { $0.contentsScale == 3 && $0.rasterizationScale == 3 })
    }

    /// Shown while a dictation already listens with a level: the pill at once, the level drawn
    /// once.
    func testShownWhileListeningDrawsThePillAndTheLevel() {
        let controller = makeController()
        let view = controller.view
        controller.apply(.place(x: offscreen, y: offscreen, glideMs: 0))
        controller.apply(.activity(.listening))
        let quiet = view.hyper.barLayers.map(\.bounds.height).max()!
        controller.apply(.level(0.8))
        XCTAssertEqual(view.levelsDrawn, 0, "hidden")
        controller.apply(.show(true))
        XCTAssertEqual(view.hyper.mode, .listening)
        XCTAssertEqual(view.hyper.dotCore.colors as? [CGColor], HyperLayer.redDot, "R-51: red while dictating")
        XCTAssertEqual(view.levelsDrawn, 1)
        XCTAssertGreaterThan(view.hyper.barLayers.map(\.bounds.height).max()!, quiet)
        controller.apply(.show(false))
    }

    /// R-47 with Hyper: a label that comes mid-drag waits for the drag's end and waves then; an
    /// activity mid-drag changes Hyper's mode at once.
    func testDuringADragTheLabelWaitsAndTheActivityDoesNot() {
        let controller = makeShownController()
        let hyper = controller.view.hyper
        let hand = hyper.handLayers[0]
        controller.pressBegan(at: NSPoint(x: offscreen + 10, y: offscreen + 10))
        controller.pressMoved(to: NSPoint(x: offscreen + 30, y: offscreen + 10))
        controller.apply(.label("Hold Fn to talk"))
        XCTAssertNil(hand.animation(forKey: HyperEffect.waveKey), "deferred with the label")
        controller.pressEnded(at: NSPoint(x: offscreen + 30, y: offscreen + 10))
        XCTAssertNotNil(hand.animation(forKey: HyperEffect.waveKey), "waves when the drag ends")
        controller.apply(.label(nil))
        controller.pressBegan(at: NSPoint(x: offscreen + 30, y: offscreen + 10))
        controller.pressMoved(to: NSPoint(x: offscreen + 60, y: offscreen + 10))
        controller.apply(.activity(.done))
        XCTAssertEqual(hyper.mode, .done, "at once, mid-drag")
        controller.pressEnded(at: NSPoint(x: offscreen + 60, y: offscreen + 10))
        controller.apply(.show(false))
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
        XCTAssertEqual(received[1].3, 96)
        XCTAssertEqual(received[1].4, 96)
        let text = Array("Hold Fn to talk".utf8)
        text.withUnsafeBufferPointer { hmBubbleSetLabel($0.baseAddress, $0.count) }
        XCTAssertEqual(controller.state.label, "Hold Fn to talk")
        hmBubbleSetLabel(nil, 0)
        XCTAssertNil(controller.state.label)
        hmBubbleSetRing(true, false)
        hmBubbleSetSheetOpen(true, 3)
        hmBubbleSetActivity(2, 0, 0, 0, 0)
        XCTAssertTrue(controller.state.ringOn)
        XCTAssertTrue(controller.state.sheetOpen)
        XCTAssertEqual(controller.state.sheetSide, .upRight)
        XCTAssertEqual(controller.state.activity, .working)
        hmBubbleSetActivity(9, 0, 0, 0, 0)
        XCTAssertEqual(controller.state.activity, .working, "an unknown activity is ignored")
    }
}

/// Where a test shows the panel: off every screen, so a local `swift test` draws nothing.
private let offscreen = -20_000.0

nonisolated(unsafe) private var received: [(UInt8, Double, Double, Double, Double, UInt32)] = []

private let recordEvent: HmEventCallback = { kind, x, y, w, h, screen in
    received.append((kind, x, y, w, h, screen))
}
