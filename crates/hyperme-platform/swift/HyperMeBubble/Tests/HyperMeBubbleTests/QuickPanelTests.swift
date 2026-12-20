// Spec 1049, slice 2: the native quick panel's flags (AC-1), its model (AC-3), the commands that
// wait for a drag's drop (AC-6a) and the events it reports (interface.md). Run by `swift test` in
// CI's macOS job. Every window is placed off every screen (`offscreen`) and the panel never takes
// the keyboard: `takeKey` is replaced, so a test never takes typing from the app in front.
//
// `press_reports_row_id` (AC-2) needs rows, which slice 3 defines: it is written with them.
import AppKit
import XCTest

@testable import HyperMeBubble

@MainActor
final class QuickPanelTests: XCTestCase {
    private let offscreen = -20_000.0
    private var events: [(kind: UInt8, json: String)] = []
    /// The panel's calls to take the keyboard; giving it back is Rust's `pass_key_on`.
    private var keyCalls = 0

    private static let modelFolder = URL(fileURLWithPath: #filePath)
        .deletingLastPathComponent().appendingPathComponent("panel-model")

    private var emptyModel: [UInt8] {
        Array(try! Data(contentsOf: Self.modelFolder.appendingPathComponent("v1-empty.json")))
    }

    private func makeController(bubble: BubbleController? = nil) -> QuickPanelController {
        _ = NSApplication.shared
        events = []
        keyCalls = 0
        let controller = kept(QuickPanelController(
            emit: { [unowned self] kind, bytes in
                self.events.append((kind, String(decoding: bytes, as: UTF8.self)))
            },
            geometry: nil, bubble: { bubble }))
        controller.takeKey = { [unowned self] _ in self.keyCalls += 1 }
        return controller
    }

    private func makeBubble() -> BubbleController {
        let bubble = kept(BubbleController(emit: { _ in }))
        bubble.view.reduceMotion = { false }
        bubble.apply(.place(x: offscreen, y: offscreen, glideMs: 0))
        bubble.apply(.show(true))
        return bubble
    }

    private var frame: NSRect { NSRect(x: offscreen + 104, y: offscreen, width: 420, height: 520) }

    private func open(_ c: QuickPanelController, parented: Bool = false, side: UInt8 = 1) {
        c.apply(.open(model: emptyModel, frame: frame, side: side, parented: parented))
    }

    private func object(_ json: String) -> NSDictionary? {
        try? JSONSerialization.jsonObject(with: Data(json.utf8)) as? NSDictionary
    }

    // MARK: AC-1

    /// AC-1 (R-1): non-activating, never main, key only after Rust's focus_box, on every space and
    /// over full-screen apps, dark in both appearances, at Hyper's level, titled "Quick panel",
    /// a child of Hyper's panel when parented and of nothing when Hyper is hidden (R-14c).
    func testPanelFlags() throws {
        let bubble = makeBubble()
        let c = makeController(bubble: bubble)
        open(c, parented: true)
        let panel = try XCTUnwrap(c.panel)
        XCTAssertTrue(panel.isVisible)
        XCTAssertEqual(panel.title, "Quick panel")
        XCTAssertTrue(panel.styleMask.contains(.nonactivatingPanel))
        XCTAssertFalse(panel.canBecomeMain)
        XCTAssertFalse(panel.canBecomeKey)
        XCTAssertTrue(panel.collectionBehavior.contains(.canJoinAllSpaces))
        XCTAssertTrue(panel.collectionBehavior.contains(.fullScreenAuxiliary))
        XCTAssertFalse(panel.hidesOnDeactivate)
        XCTAssertEqual(panel.appearance?.name, .darkAqua)
        XCTAssertEqual(panel.level, bubble.panel.level)
        XCTAssertTrue(panel.parent === bubble.panel)
        XCTAssertEqual(panel.frame, frame)
        c.apply(.focusBox(true))
        XCTAssertTrue(panel.canBecomeKey)
        XCTAssertEqual(keyCalls, 1)
        // Review of slice 2 (item 3): focus_box(false) only lets go; Rust's give_keyboard_back
        // passes the keyboard on with its own catcher (`pass_key_on`), so Swift takes no key.
        c.apply(.focusBox(false))
        XCTAssertFalse(panel.canBecomeKey)
        XCTAssertEqual(keyCalls, 1)
        c.apply(.close(cause: 0))

        // R-14c: opened with Hyper hidden, it has no parent.
        bubble.apply(.show(false))
        open(c, parented: false)
        XCTAssertNil(panel.parent)
        XCTAssertTrue(bubble.panel.childWindows?.isEmpty ?? true)
        c.apply(.close(cause: 0))
    }

    /// AC-1 (R-5): before the first open nothing is built, whatever other command comes.
    func testNothingBuiltBeforeOpen() {
        let c = makeController(bubble: makeBubble())
        c.setGeometryContext([1, 982, 420, 520, 0])
        c.apply(.update(emptyModel))
        c.apply(.place(frame: frame, side: 1, hop: false))
        c.apply(.focusBox(true))
        c.apply(.close(cause: 0))
        XCTAssertNil(c.panel)
        XCTAssertFalse(c.watchingOutside)
        XCTAssertTrue(events.isEmpty)
        open(c)
        XCTAssertNotNil(c.panel)
    }

    /// AC-1 (R-5): closed, the panel is ordered out but kept built, is no longer Hyper's child,
    /// and runs nothing: no outside-click monitor, no key; opened again it is the same panel.
    func testNothingRunsWhileHidden() throws {
        let bubble = makeBubble()
        let c = makeController(bubble: bubble)
        open(c, parented: true)
        let panel = try XCTUnwrap(c.panel)
        XCTAssertTrue(c.watchingOutside)
        c.apply(.close(cause: 2))
        XCTAssertFalse(panel.isVisible)
        XCTAssertNil(panel.parent)
        XCTAssertTrue(bubble.panel.childWindows?.isEmpty ?? true)
        XCTAssertFalse(c.watchingOutside)
        XCTAssertFalse(panel.canBecomeKey)
        c.clickedOutside()
        XCTAssertFalse(events.contains { $0.kind == 11 }, "no dismissed while hidden")
        open(c, parented: true)
        XCTAssertTrue(c.panel === panel)
        c.apply(.close(cause: 0))
    }

    // MARK: AC-3

    /// AC-3 (R-15): every golden file Rust writes decodes, every field is read, and a renamed or
    /// added field, or a missing one, fails.
    func testDecodesGoldenModel() throws {
        let files = try FileManager.default.contentsOfDirectory(
            at: Self.modelFolder, includingPropertiesForKeys: nil
        ).filter { $0.pathExtension == "json" }
        XCTAssertFalse(files.isEmpty)
        for file in files {
            let data = try Data(contentsOf: file)
            let model = try PanelModel.decode(Array(data))
            let raw = try XCTUnwrap(object(String(decoding: data, as: UTF8.self)))
            XCTAssertEqual(model.v, raw["v"] as? Int, file.lastPathComponent)
            XCTAssertEqual(model.tab, raw["tab"] as? Int)
            XCTAssertEqual(model.empty, raw["empty"] as? String)
            XCTAssertEqual(model.note, raw["note"] as? String)
            let tabs = try XCTUnwrap(raw["tabs"] as? [NSDictionary])
            XCTAssertEqual(model.tabs.map(\.id), tabs.map { $0["id"] as? String })
            XCTAssertEqual(model.tabs.map(\.title), tabs.map { $0["title"] as? String })
            XCTAssertEqual(model.tabs.map(\.count), tabs.map { $0["count"] as? Int })
            let ask = try XCTUnwrap(raw["ask"] as? NSDictionary)
            XCTAssertEqual(model.ask.placeholder, ask["placeholder"] as? String)
            XCTAssertEqual(model.ask.text, ask["text"] as? String)
            XCTAssertEqual(model.rows.count, (raw["rows"] as? [Any])?.count)
        }
        let text = String(decoding: emptyModel, as: UTF8.self)
        for (from, to) in [
            ("\"empty\"", "\"empty_line\""), ("\"placeholder\"", "\"hint\""),
            ("\"title\": \"Chat\"", "\"name\": \"Chat\""), ("\"note\": null,", ""),
            ("\"v\": 1,", "\"v\": 1, \"extra\": 0,"), ("\"v\": 1", "\"v\": 2"),
        ] {
            let changed = text.replacingOccurrences(of: from, with: to)
            XCTAssertNotEqual(changed, text, from)
            XCTAssertThrowsError(try PanelModel.decode(Array(changed.utf8)), "\(from) -> \(to)")
        }
    }

    /// The model is what is drawn: the tabs with their ids and names, the shown one selected,
    /// To do's count, the empty line and the ask box's placeholder (interface.md).
    func testTheModelIsDrawn() throws {
        let c = makeController()
        open(c)
        let view = try XCTUnwrap(c.panel?.panelView)
        XCTAssertEqual(view.tabButtons.map { $0.accessibilityIdentifier() },
                       ["tab:todo", "tab:chat", "tab:dictations"])
        XCTAssertEqual(view.tabButtons.map { $0.accessibilityTitle() }, ["To do", "Chat", "Dictations"])
        XCTAssertEqual(view.tabButtons.map { $0.isAccessibilitySelected() }, [true, false, false])
        XCTAssertEqual(view.tabButtons.map(\.state), [.on, .off, .off])
        let count = try XCTUnwrap(view.countLabels.first)
        XCTAssertEqual(view.countLabels.count, 1)
        XCTAssertEqual(count.accessibilityIdentifier(), "count:todo")
        XCTAssertEqual(count.stringValue, "0")
        XCTAssertEqual(view.emptyLabel.stringValue, "Nothing to do right now")
        XCTAssertEqual(view.askField.placeholderAttributedString?.string, "Ask Hyper")
        let chat = String(decoding: emptyModel, as: UTF8.self)
            .replacingOccurrences(of: "\"tab\": 0", with: "\"tab\": 1")
            .replacingOccurrences(of: "\"count\": 0", with: "\"count\": 3")
        c.apply(.update(Array(chat.utf8)))
        XCTAssertEqual(view.tabButtons.map { $0.isAccessibilitySelected() }, [false, true, false])
        XCTAssertEqual(count.stringValue, "3")
        c.apply(.close(cause: 0))
    }

    // MARK: AC-6a

    /// AC-6a (5.2): while Hyper is dragged every command but a place waits and runs, in order,
    /// after the drop; a place that came during the drag is dropped. The panel stays open.
    func testQueuedUntilDrop() throws {
        let bubble = makeBubble()
        let c = makeController(bubble: bubble)
        open(c, parented: true)
        let panel = try XCTUnwrap(c.panel)
        events = []
        bubble.pressBegan(at: NSPoint(x: offscreen + 40, y: offscreen + 40))
        bubble.pressMoved(to: NSPoint(x: offscreen + 80, y: offscreen + 40))
        XCTAssertTrue(bubble.dragging)
        let moved = NSRect(x: offscreen + 900, y: offscreen, width: 420, height: 520)
        c.apply(.place(frame: moved, side: 3, hop: false))
        let chat = String(decoding: emptyModel, as: UTF8.self)
            .replacingOccurrences(of: "\"tab\": 0", with: "\"tab\": 1")
        c.apply(.update(Array(chat.utf8)))
        c.apply(.focusBox(true))
        XCTAssertTrue(panel.isVisible, "a drag does not close it")
        XCTAssertFalse(panel.canBecomeKey, "waits for the drop")
        XCTAssertTrue(panel.panelView.tabButtons[0].isAccessibilitySelected(), "waits for the drop")
        XCTAssertTrue(events.isEmpty)
        bubble.pressEnded(at: NSPoint(x: offscreen + 80, y: offscreen + 40))
        XCTAssertFalse(bubble.dragging)
        XCTAssertTrue(panel.canBecomeKey)
        XCTAssertTrue(panel.panelView.tabButtons[1].isAccessibilitySelected())
        XCTAssertNotEqual(panel.frame.minX, moved.minX, "the place during the drag is dropped")
        XCTAssertFalse(events.contains { $0.kind == 10 })
        XCTAssertTrue(panel.isVisible)
        // After the drop, a place runs and reports where it put the panel.
        c.apply(.place(frame: moved, side: 3, hop: false))
        XCTAssertEqual(panel.frame, moved)
        XCTAssertEqual(events.last?.kind, 10)
        c.apply(.close(cause: 0))
    }

    // MARK: Events (interface.md)

    /// `placed` after every placement applied, open and place, with the frame and the side's name.
    func testPlacedAfterOpenAndPlace() throws {
        let c = makeController()
        open(c, side: 4)
        XCTAssertEqual(events.map(\.kind), [10])
        let placed = try XCTUnwrap(object(events[0].json))
        XCTAssertEqual(placed["side"] as? String, "down_left")
        let f = try XCTUnwrap(placed["frame"] as? NSDictionary)
        XCTAssertEqual(f["x"] as? Double, frame.minX)
        XCTAssertEqual(f["y"] as? Double, frame.minY)
        XCTAssertEqual(f["w"] as? Double, 420)
        XCTAssertEqual(f["h"] as? Double, 520)
        XCTAssertEqual(placed.count, 2)
        XCTAssertEqual(f.count, 4)
        let names = ["up_left", "above", "up_right", "down_left", "below", "down_right"]
        for (i, name) in names.enumerated() {
            c.apply(.place(frame: frame.offsetBy(dx: Double(i), dy: 0), side: UInt8(i + 1), hop: false))
            XCTAssertEqual(object(events.last!.json)?["side"] as? String, name)
        }
        XCTAssertEqual(c.panel?.frame.minX, frame.minX + 5)
        let count = events.count
        c.apply(.place(frame: frame, side: 0, hop: false))
        c.apply(.place(frame: NSRect(x: 0, y: 0, width: 0, height: 520), side: 1, hop: false))
        XCTAssertEqual(events.count, count, "a place with no side or no size is not applied")
        c.apply(.close(cause: 0))
    }

    /// A tab press reports `tab` with its number; the panel does not switch by itself (R-2).
    func testATabPressReportsItsNumber() throws {
        let c = makeController()
        open(c)
        let view = try XCTUnwrap(c.panel?.panelView)
        events = []
        for n in [2, 0, 1] { view.tabButtons[n].performClick(nil) }
        XCTAssertEqual(events.map(\.kind), [2, 2, 2])
        XCTAssertEqual(events.map { object($0.json)?["n"] as? Int }, [2, 0, 1])
        XCTAssertEqual(events.map { object($0.json)?.count }, [1, 1, 1])
        XCTAssertEqual(view.tabButtons.map { $0.isAccessibilitySelected() }, [true, false, false])
        c.apply(.close(cause: 0))
    }

    /// A click in the ask box is a request (`ask_focus`, no bytes); without Rust's focus_box the
    /// panel still cannot become key and the box does not take the cursor.
    func testAskFocusWithoutFocusBoxLeavesThePanelUnableToBecomeKey() throws {
        let c = makeController()
        open(c)
        let panel = try XCTUnwrap(c.panel)
        events = []
        let down = try XCTUnwrap(NSEvent.mouseEvent(
            with: .leftMouseDown, location: NSPoint(x: 20, y: 20), modifierFlags: [],
            timestamp: 0, windowNumber: panel.windowNumber, context: nil, eventNumber: 0,
            clickCount: 1, pressure: 1))
        panel.panelView.askField.mouseDown(with: down)
        XCTAssertEqual(events.map(\.kind), [5])
        XCTAssertEqual(events[0].json, "")
        XCTAssertFalse(panel.canBecomeKey)
        XCTAssertEqual(keyCalls, 0)
        XCTAssertNil(panel.panelView.askField.currentEditor(), "the box has no cursor")
        c.apply(.close(cause: 0))
    }

    /// The box loses the cursor some other way (the panel resigns key, ⌘Tab): `ask_release`, and
    /// the panel is no longer allowed to be key. When Rust takes it back, nothing is reported.
    func testResigningKeyReportsAskRelease() throws {
        let c = makeController()
        open(c)
        let panel = try XCTUnwrap(c.panel)
        c.apply(.focusBox(true))
        events = []
        panel.resignKey()
        XCTAssertEqual(events.map(\.kind), [6])
        XCTAssertEqual(events[0].json, "")
        XCTAssertFalse(panel.canBecomeKey)
        c.apply(.focusBox(true))
        events = []
        c.apply(.focusBox(false))
        panel.resignKey()
        XCTAssertTrue(events.isEmpty)
        c.apply(.close(cause: 0))
    }

    /// Review of slice 2 (item 4, R-24): Esc in the box with the keyboard sends `ask_release`
    /// (no bytes), so Rust gives the keyboard back; without the keyboard it sends nothing.
    func testEscapeInTheBoxReportsAskRelease() throws {
        let c = makeController()
        open(c)
        let field = try XCTUnwrap(c.panel?.panelView.askField)
        let escape = #selector(NSResponder.cancelOperation(_:))
        events = []
        XCTAssertFalse(field.control(field, textView: NSTextView(), doCommandBy: escape))
        XCTAssertTrue(events.isEmpty, "no keyboard, nothing to let go")
        c.apply(.focusBox(true))
        events = []
        XCTAssertTrue(field.control(field, textView: NSTextView(), doCommandBy: escape))
        XCTAssertEqual(events.map(\.kind), [6])
        XCTAssertEqual(events[0].json, "")
        // Other commands are the field editor's own.
        events = []
        XCTAssertFalse(field.control(field, textView: NSTextView(), doCommandBy: #selector(NSResponder.insertNewline(_:))))
        XCTAssertTrue(events.isEmpty)
        c.apply(.close(cause: 0))
    }

    /// `pointer_over` on entering and leaving; `dismissed` (no bytes) on a click in another app,
    /// only while the panel shows.
    func testPointerAndDismissed() throws {
        let c = makeController()
        open(c)
        let view = try XCTUnwrap(c.panel?.panelView)
        events = []
        XCTAssertTrue(view.trackingAreas.contains { $0.options.contains(.activeAlways) })
        let event = NSEvent()
        view.mouseEntered(with: event)
        view.mouseExited(with: event)
        c.clickedOutside()
        XCTAssertEqual(events.map(\.kind), [7, 7, 11])
        XCTAssertEqual(object(events[0].json)?["over"] as? Bool, true)
        XCTAssertEqual(object(events[1].json)?["over"] as? Bool, false)
        XCTAssertEqual(events[2].json, "")
        c.apply(.close(cause: 0))
    }

    /// `hm_panel_create` only once, and never with a null pointer; it builds nothing (R-5).
    func testCreateOnlyOnce() {
        XCTAssertNil(sharedPanelController)
        XCTAssertFalse(hmPanelCreate(nil, nil))
        XCTAssertFalse(hmPanelCreate({ _, _, _ in }, nil))
        XCTAssertTrue(hmPanelCreate({ _, _, _ in }, { _, _, _, _, _, _, _, _, _, _, _, _, _, _, _ in 0 }))
        XCTAssertNil(sharedPanelController?.panel)
        XCTAssertFalse(hmPanelCreate({ _, _, _ in }, { _, _, _, _, _, _, _, _, _, _, _, _, _, _, _ in 0 }))
        let context: [Double] = [1, 982, 420, 520, 1, 0, 0, 1512, 913]
        context.withUnsafeBufferPointer { hmPanelGeometryContext($0.baseAddress, $0.count) }
        XCTAssertEqual(sharedPanelController?.geometryContext, context)
        sharedPanelController = nil
    }
}
