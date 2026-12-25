// Spec 1049, slice 2: the native quick panel's flags (AC-1), its model (AC-3), the commands that
// wait for a drag's drop (AC-6a) and the events it reports (interface.md). Slice 3: To do's rows,
// their intents, hover and motion (AC-7's To do part, AC-8's Swift part, AC-11's timings). Slice 6:
// the geometry call per sample of Hyper's drag, the hop, the grip and screen changes (AC-5, AC-6's
// Swift part, AC-11's hop and reset timings). Run by `swift test` in
// CI's macOS job. Every window is placed off every screen (`offscreen`) and the panel never takes
// the keyboard: `takeKey` is replaced, so a test never takes typing from the app in front.
//
// Time is the test's own (`ManualClock`): every timer and the end of every animation go through
// the row list's `schedule`, so no test sleeps.
import AppKit
import XCTest

@testable import HyperMeBubble

@MainActor
final class QuickPanelTests: XCTestCase {
    private let offscreen = -20_000.0
    private var events: [(kind: UInt8, json: String)] = []
    /// What the box alone reported, and its window, which never shows (`boxOffScreen`).
    private var reports: [(text: String, rev: Int)] = []
    private var offScreen: NSWindow?
    /// The panel's calls to take the keyboard; giving it back is Rust's `pass_key_on`.
    private var keyCalls = 0
    /// Where the grip's tests put the pointer (slice 6).
    private var pointer = NSPoint.zero

    private static let modelFolder = URL(fileURLWithPath: #filePath)
        .deletingLastPathComponent().appendingPathComponent("panel-model")

    private var emptyModel: [UInt8] {
        Array(try! Data(contentsOf: Self.modelFolder.appendingPathComponent("v1-empty.json")))
    }

    private var todoModel: [UInt8] {
        Array(try! Data(contentsOf: Self.modelFolder.appendingPathComponent("v1-todo.json")))
    }

    /// To do's golden model with `edit` applied to its JSON object.
    private func todo(_ edit: (NSMutableDictionary) -> Void) -> [UInt8] {
        let object = try! JSONSerialization.jsonObject(
            with: Data(todoModel), options: [.mutableContainers]) as! NSMutableDictionary
        edit(object)
        return Array(try! JSONSerialization.data(withJSONObject: object))
    }

    private func makeController(
        bubble: BubbleController? = nil, geometry: HmPanelGeometry? = nil
    ) -> QuickPanelController {
        _ = NSApplication.shared
        events = []
        keyCalls = 0
        let controller = kept(QuickPanelController(
            emit: { [unowned self] kind, bytes in
                self.events.append((kind, String(decoding: bytes, as: UTF8.self)))
            },
            geometry: geometry, bubble: { bubble }))
        controller.takeKey = { [unowned self] _ in self.keyCalls += 1 }
        // Opened and closed at once, but in the tests of those two motions (`showingPanel`).
        controller.movesOpenAndClose = false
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
        XCTAssertTrue(events.isEmpty)
        open(c)
        XCTAssertNotNil(c.panel)
    }

    /// AC-1 (R-5): closed, the panel is ordered out but kept built, is no longer Hyper's child,
    /// and runs nothing: no key; opened again it is the same panel.
    func testNothingRunsWhileHidden() throws {
        let bubble = makeBubble()
        let c = makeController(bubble: bubble)
        open(c, parented: true)
        let panel = try XCTUnwrap(c.panel)
        c.apply(.close(cause: 2))
        XCTAssertFalse(panel.isVisible)
        XCTAssertNil(panel.parent)
        XCTAssertTrue(bubble.panel.childWindows?.isEmpty ?? true)
        XCTAssertFalse(panel.canBecomeKey)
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
            XCTAssertEqual(model.date, raw["date"] as? String)
            XCTAssertEqual(model.empty, raw["empty"] as? String)
            XCTAssertEqual(model.note, raw["note"] as? String)
            XCTAssertEqual(model.retry, raw["retry"] as? Bool)
            XCTAssertEqual(model.info, raw["info"] as? String)
            let tabs = try XCTUnwrap(raw["tabs"] as? [NSDictionary])
            XCTAssertEqual(model.tabs.map(\.id), tabs.map { $0["id"] as? String })
            XCTAssertEqual(model.tabs.map(\.title), tabs.map { $0["title"] as? String })
            XCTAssertEqual(model.tabs.map(\.count), tabs.map { $0["count"] as? Int })
            let ask = try XCTUnwrap(raw["ask"] as? NSDictionary)
            XCTAssertEqual(model.ask.placeholder, ask["placeholder"] as? String)
            XCTAssertEqual(model.ask.text, ask["text"] as? String)
            XCTAssertEqual(model.ask.caret, ask["caret"] as? Int)
            XCTAssertEqual(model.ask.phase, ask["phase"] as? String)
            XCTAssertEqual(model.ask.line, ask["line"] as? String)
            XCTAssertEqual(model.ask.rev, ask["rev"] as? Int)
            XCTAssertEqual(model.ask.seen, ask["seen"] as? Int)
            // Slice 5: Chat's thread on tab 1, null elsewhere.
            XCTAssertEqual(model.chat == nil, raw["chat"] is NSNull, file.lastPathComponent)
            XCTAssertEqual(model.chat != nil, model.tab == 1, file.lastPathComponent)
            if let chat = raw["chat"] as? NSDictionary {
                let turns = try XCTUnwrap(chat["turns"] as? [NSDictionary])
                XCTAssertEqual(model.chat?.fresh, chat["fresh"] as? Bool)
                XCTAssertEqual(model.chat?.thread, chat["thread"] as? Bool)
                XCTAssertEqual(model.chat?.turns.map(\.id), turns.map { $0["id"] as? String })
                XCTAssertEqual(model.chat?.turns.map(\.question), turns.map { $0["question"] as? String })
                XCTAssertEqual(model.chat?.turns.map(\.answer), turns.map { $0["answer"] as? String })
                XCTAssertEqual(model.chat?.turns.map(\.state), turns.map { $0["state"] as? String })
                XCTAssertEqual(model.chat?.turns.map(\.plain), turns.map { $0["plain"] as? Bool })
                XCTAssertEqual(
                    model.chat?.turns.map { $0.links.map { [$0.start, $0.len] } },
                    turns.map { ($0["links"] as? [NSDictionary])?.map { [$0["start"] as? Int ?? -1, $0["len"] as? Int ?? -1] } })
            }
            let rows = try XCTUnwrap(raw["rows"] as? [NSDictionary])
            XCTAssertEqual(model.rows.map(\.id), rows.map { $0["id"] as? String })
            XCTAssertEqual(model.rows.map(\.kind), rows.map { $0["kind"] as? String })
            XCTAssertEqual(model.rows.map(\.icon), rows.map { $0["icon"] as? String })
            XCTAssertEqual(model.rows.map(\.title), rows.map { $0["title"] as? String })
            XCTAssertEqual(model.rows.map(\.sender), rows.map { $0["sender"] as? String })
            XCTAssertEqual(model.rows.map(\.note), rows.map { $0["note"] as? String })
            XCTAssertEqual(model.rows.map(\.soon), rows.map { $0["soon"] as? String })
            XCTAssertEqual(model.rows.map(\.warn), rows.map { $0["warn"] as? Bool })
            XCTAssertEqual(model.rows.map(\.actions), rows.map { $0["actions"] as? [String] ?? ["?"] })
            XCTAssertEqual(model.rows.map(\.done), rows.map { $0["done"] as? Bool })
            XCTAssertEqual(model.rows.map(\.back), rows.map { $0["back"] as? String })
            XCTAssertEqual(model.more, raw["more"] as? String)
            XCTAssertEqual(model.doneLine, raw["done_line"] as? String)
            XCTAssertEqual(model.selected, raw["selected"] as? String)
            XCTAssertEqual(model.menu, raw["menu"] as? String)
            XCTAssertEqual(model.pick, raw["pick"] as? String)
            let remind = raw["remind"] as? NSDictionary
            XCTAssertEqual(model.remind?.rowId, remind?["row_id"] as? String)
            XCTAssertEqual(model.remind?.bringBack, remind?["bring_back"] as? Bool)
            let choices = remind?["choices"] as? [NSDictionary]
            XCTAssertEqual(model.remind?.choices.map(\.key), choices?.map { $0["key"] as? Int ?? 0 })
            XCTAssertEqual(model.remind?.choices.map(\.label), choices?.map { $0["label"] as? String ?? "" })
            XCTAssertEqual(model.remind?.choices.map(\.at), choices?.map { $0["at"] as? String ?? "" })
            XCTAssertEqual(model.held, raw["held"] as? Bool)
            let offer = raw["offer"] as? NSDictionary
            XCTAssertEqual(model.offer?.rowId, offer?["row_id"] as? String)
            XCTAssertEqual(model.offer?.question, offer?["question"] as? String)
            XCTAssertEqual(model.offer?.full, offer?["full"] as? String)
            XCTAssertEqual(model.offer?.keys, offer?["keys"] as? Bool)
        }
        XCTAssertTrue(files.contains { $0.lastPathComponent == "v1-todo.json" })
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
        // Slice 3's keys: each renamed, dropped, of the wrong type or joined by an unknown one fails.
        let todoText = String(decoding: todoModel, as: UTF8.self)
        XCTAssertNoThrow(try PanelModel.decode(todoModel))
        for (from, to) in [
            ("\"more\": \"2", "\"more_line\": \"2"), ("\"done_line\"", "\"doneLine\""),
            ("\"selected\": \"task:12\",", ""), ("\"menu\": null,", "\"menus\": null,"),
            ("\"offer\": {", "\"offers\": {"), ("\"row_id\"", "\"row\""),
            ("\"keys\": true", "\"keys\": \"true\""), ("\"question\"", "\"ask\""),
            ("\"keys\": true}", "\"keys\": true, \"extra\": 0}"),
            ("\"full\": \"Close AndresHG/HyperMe#350 in GitHub too?\", ", ""), ("\"full\"", "\"long\""),
            ("\"kind\": \"event\"", "\"type\": \"event\""), ("\"icon\": \"calendar\", ", ""),
            ("\"sender\": \"Sam Rivera\"", "\"from\": \"Sam Rivera\""), ("\"note\": \"09:30\", ", ""),
            ("\"actions\": [\"join\"]", "\"actions\": \"join\""), ("\"done\": true", "\"done\": \"yes\""),
            ("\"title\": \"Standup\"", "\"name\": \"Standup\""),
            ("\"id\": \"task:12\"", "\"key\": \"task:12\""),
            ("\"done\": false}", "\"done\": false, \"extra\": 0}"),
            ("\"held\": true,", ""), ("\"held\": true", "\"held\": null"),
            ("\"held\"", "\"keys_held\""),
            ("\"info\": null,", ""), ("\"info\"", "\"notice\""), ("\"info\": null", "\"info\": 1"),
            // The header's date and the event card's line (frames A and C).
            ("\"date\": \"Thursday 17 December\",", ""), ("\"date\"", "\"day\""),
            ("\"date\": \"Thursday 17 December\"", "\"date\": null"),
            ("\"soon\": \"in 1 h 30 min\", ", ""), ("\"soon\": \"in", "\"starts\": \"in"),
            ("\"soon\": \"in 1 h 30 min\"", "\"soon\": 90"),
            // The note's warning (a task due today or overdue).
            ("\"warn\": true, \"actions\": [\"done\"], \"done\": false", "\"actions\": [\"done\"], \"done\": false"),
            ("\"warn\": true", "\"warn\": \"yes\""), ("\"warn\": false", "\"warning\": false"),
            // Retry beside the note, only when To do could not be read (7.6).
            ("\"retry\": false,", ""), ("\"retry\"", "\"can_retry\""), ("\"retry\": false", "\"retry\": null"),
        ] {
            let changed = todoText.replacingOccurrences(of: from, with: to)
            XCTAssertNotEqual(changed, todoText, from)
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
        // 5.7: counts show only when there is a number; Rust sends none for an empty To do.
        XCTAssertTrue(view.countLabels.isEmpty)
        XCTAssertEqual(view.emptyLabel.stringValue, "Nothing to do yet. Ask \"Hyper, add a task …\"")
        XCTAssertEqual(view.askField.placeholderAttributedString?.string, "Ask Hyper")
        let chat = String(decoding: emptyModel, as: UTF8.self)
            .replacingOccurrences(of: "\"tab\": 0", with: "\"tab\": 1")
            .replacingOccurrences(of: "\"title\": \"To do\", \"count\": null", with: "\"title\": \"To do\", \"count\": 3")
        c.apply(.update(Array(chat.utf8)))
        XCTAssertEqual(view.tabButtons.map { $0.isAccessibilitySelected() }, [false, true, false])
        let count = try XCTUnwrap(view.countLabels.first)
        XCTAssertEqual(view.countLabels.count, 1)
        XCTAssertEqual(count.accessibilityIdentifier(), "count:todo")
        XCTAssertEqual(count.stringValue, "3")
        c.apply(.update(emptyModel))
        XCTAssertTrue(view.countLabels.isEmpty, "the count goes when the number does")
        c.apply(.close(cause: 0))
    }

    /// 5.8 (design pass, round 2): a segment keeps its width when a count comes or goes, so the
    /// tabs after it never move: "Chat" is where it was with To do's count null and with 4, and
    /// with two digits.
    func testTheTabsStayPutWhenACountComesAndGoes() throws {
        let c = makeController()
        open(c)
        let view = try XCTUnwrap(c.panel?.panelView)
        func chatX() -> CGFloat {
            c.panel?.contentView?.layoutSubtreeIfNeeded()
            let chat = view.tabButtons[1]
            return chat.convert(chat.bounds, to: view).minX
        }
        let none = chatX()
        for n in [4, 12] {
            let text = String(decoding: emptyModel, as: UTF8.self)
                .replacingOccurrences(of: "\"title\": \"To do\", \"count\": null",
                                      with: "\"title\": \"To do\", \"count\": \(n)")
            c.apply(.update(Array(text.utf8)))
            XCTAssertEqual(view.countLabels.first?.stringValue, String(n))
            XCTAssertEqual(chatX(), none, "with a count of \(n)")
            let count = try XCTUnwrap(view.countLabels.first)
            XCTAssertGreaterThanOrEqual(count.frame.width, count.intrinsicContentSize.width - 0.5, "whole")
        }
        c.apply(.update(emptyModel))
        XCTAssertEqual(chatX(), none, "the count gone")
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
        // The drop's own report (5.2 "Drop"), on the side it had: the place was not applied.
        let dropped = events.filter { $0.kind == 10 }
        XCTAssertEqual(dropped.count, 1)
        let said = try XCTUnwrap(object(dropped[0].json))
        XCTAssertEqual(said["side"] as? String, "up_left")
        XCTAssertEqual((said["frame"] as? NSDictionary)?["x"] as? Double, panel.frame.minX)
        XCTAssertTrue(panel.isVisible)
        // After the drop, a place runs and reports where it put the panel.
        c.apply(.place(frame: moved, side: 3, hop: false))
        XCTAssertEqual(panel.frame, moved)
        XCTAssertEqual(events.last?.kind, 10)
        c.apply(.close(cause: 0))
    }

    /// Issue 1266: while Hyper is dragged, a claim on the keyboard that waits for the drop counts as
    /// key, so a dictation's words are never pasted into the panel about to take it; letting go
    /// cancels it, so the drop never makes the panel key with nobody to pass the keyboard on.
    func testAClaimWaitingForTheDropCountsAsKeyUntilLetGo() throws {
        let bubble = makeBubble()
        let c = makeController(bubble: bubble)
        open(c, parented: true)
        let panel = try XCTUnwrap(c.panel)
        var takes = 0
        c.takeKey = { _ in takes += 1 }
        XCTAssertFalse(c.keyOrWaiting)
        bubble.pressBegan(at: NSPoint(x: offscreen + 40, y: offscreen + 40))
        bubble.pressMoved(to: NSPoint(x: offscreen + 80, y: offscreen + 40))
        XCTAssertTrue(bubble.dragging)
        c.apply(.focusBox(true))
        XCTAssertTrue(c.keyOrWaiting, "it takes the keyboard at the drop")
        c.apply(.focusBox(false))
        XCTAssertFalse(c.keyOrWaiting, "let go")
        bubble.pressEnded(at: NSPoint(x: offscreen + 80, y: offscreen + 40))
        XCTAssertEqual(takes, 0, "let go before the drop, so never key")
        XCTAssertFalse(panel.canBecomeKey)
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

    /// #1212, spec 1049 AC-9: with the cursor in the box the sheet's keys are let go and the
    /// panel is key, so ⌘1 to ⌘3 reach it: each reports `tab` with its number, as a tab press,
    /// a held key's repeats taken but not reported; ⌘4 is taken and does nothing (5.7); a plain
    /// digit, ⌘⇧2, and any key without the keyboard are not the panel's.
    func testCommandDigitsInTheBoxReportTheTab() throws {
        let c = makeController()
        open(c)
        let panel = try XCTUnwrap(c.panel)
        func key(_ code: UInt16, _ chars: String, _ flags: NSEvent.ModifierFlags, repeats: Bool = false) throws -> NSEvent {
            try XCTUnwrap(NSEvent.keyEvent(
                with: .keyDown, location: .zero, modifierFlags: flags, timestamp: 0,
                windowNumber: panel.windowNumber, context: nil, characters: chars,
                charactersIgnoringModifiers: chars, isARepeat: repeats, keyCode: code))
        }
        events = []
        XCTAssertFalse(panel.performKeyEquivalent(with: try key(19, "2", .command)), "no keyboard")
        XCTAssertTrue(events.isEmpty)
        c.apply(.focusBox(true))
        events = []
        XCTAssertTrue(panel.performKeyEquivalent(with: try key(19, "2", .command)))
        XCTAssertTrue(panel.performKeyEquivalent(with: try key(18, "1", .command)))
        XCTAssertTrue(panel.performKeyEquivalent(with: try key(20, "3", .command)))
        XCTAssertEqual(events.map(\.kind), [2, 2, 2])
        XCTAssertEqual(events.map { object($0.json)?["n"] as? Int }, [1, 0, 2])
        events = []
        XCTAssertTrue(panel.performKeyEquivalent(with: try key(19, "2", .command, repeats: true)))
        XCTAssertTrue(panel.performKeyEquivalent(with: try key(21, "4", .command)), "⌘4 reaches no app")
        XCTAssertFalse(panel.performKeyEquivalent(with: try key(19, "2", [])))
        XCTAssertFalse(panel.performKeyEquivalent(with: try key(19, "@", [.command, .shift])))
        XCTAssertTrue(events.isEmpty)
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

    /// Review of slice 2 (item 4, R-24); slice 5 (5.4): Esc in the box with the keyboard sends
    /// `ask_escape` (kind 12, no bytes), told apart from a loss of the cursor (`ask_release`), so
    /// Rust cancels a dictation or gives the keyboard back and a second Esc closes; without the
    /// keyboard it sends nothing.
    func testEscapeInTheBoxReportsAskEscape() throws {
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
        XCTAssertEqual(events.map(\.kind), [12])
        XCTAssertEqual(events[0].json, "")
        // #1212, AC-9: Tab and ⇧Tab do nothing in the box: taken, never sent, the cursor kept.
        events = []
        for tab in [#selector(NSResponder.insertTab(_:)), #selector(NSResponder.insertBacktab(_:))] {
            XCTAssertTrue(field.control(field, textView: NSTextView(), doCommandBy: tab))
        }
        XCTAssertTrue(events.isEmpty)
        // Other commands are the field editor's own.
        events = []
        XCTAssertFalse(field.control(field, textView: NSTextView(), doCommandBy: #selector(NSResponder.moveLeft(_:))))
        XCTAssertTrue(events.isEmpty)
        c.apply(.close(cause: 0))
    }

    /// `pointer_over` on entering and leaving, only while the panel shows.
    func testPointerOver() throws {
        let c = makeController()
        open(c)
        let view = try XCTUnwrap(c.panel?.panelView)
        events = []
        XCTAssertTrue(view.trackingAreas.contains { $0.options.contains(.activeAlways) })
        let event = NSEvent()
        view.mouseEntered(with: event)
        view.mouseExited(with: event)
        XCTAssertEqual(events.map(\.kind), [7, 7])
        XCTAssertEqual(object(events[0].json)?["over"] as? Bool, true)
        XCTAssertEqual(object(events[1].json)?["over"] as? Bool, false)
        c.apply(.close(cause: 0))
    }

    /// Issue 1213 (AC-10a): one global monitor in the whole module, Hyper's (`Bubble.swift`), closes
    /// the panel on a click in another app. Two with different event masks hear nothing once both
    /// were removed and added again after a click on a window of ours (macOS 26), and each opening
    /// adds them again.
    func testOnlyOneGlobalMonitor() throws {
        let sources = URL(fileURLWithPath: #filePath).deletingLastPathComponent()
            .deletingLastPathComponent().deletingLastPathComponent()
            .appendingPathComponent("Sources/HyperMeBubble")
        let files = try FileManager.default.contentsOfDirectory(
            at: sources, includingPropertiesForKeys: nil)
        let found = try files.filter { $0.pathExtension == "swift" }.flatMap { file in
            try String(contentsOf: file, encoding: .utf8)
                .components(separatedBy: "addGlobalMonitorForEvents(").dropFirst()
                .map { _ in file.lastPathComponent }
        }
        XCTAssertEqual(found, ["Bubble.swift"])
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

    // MARK: Slice 3: To do's rows

    private var clock = ManualClock()
    /// The ⋯ menus shown, with what they were shown at.
    private var menus: [(menu: NSMenu, anchor: NSView)] = []
    /// The item the next menu chooses; nil closes it with no choice.
    private var menuChoice: Int?

    private var intents: [String] { events.filter { $0.kind == 1 }.map(\.json) }

    private func intent(_ row: String, _ action: String) -> String {
        "{\"action\":\"\(action)\",\"row_id\":\"\(row)\"}"
    }

    /// The panel open on To do's golden model (or `model`), with the test's clock.
    private func todoPanel(
        _ model: [UInt8]? = nil, reduced: Bool = false
    ) throws -> (QuickPanelController, QuickPanelRowList) {
        let c = makeController()
        open(c)
        let list = try XCTUnwrap(c.panel?.panelView.rowList)
        clock = ManualClock()
        menus = []
        menuChoice = nil
        list.schedule = clock.schedule
        list.reduceMotion = { reduced }
        list.presentMenu = { [unowned self] menu, anchor in
            self.menus.append((menu, anchor))
            guard let choice = self.menuChoice else { return false }
            menu.performActionForItem(at: choice)
            return true
        }
        c.apply(.update(model ?? todoModel))
        layout(c)
        events = []
        return (c, list)
    }

    private func layout(_ c: QuickPanelController) {
        c.panel?.contentView?.layoutSubtreeIfNeeded()
    }

    /// Every animation running in the panel's layers.
    private func running(_ c: QuickPanelController) -> [String] {
        guard let view = c.panel?.contentView, let root = view.layer else { return ["no layer"] }
        // Every view's own layer too: the tree from the root missed a tab switch's (run 51713933664).
        func layers(_ view: NSView) -> [CALayer] {
            (view.layer.map(layerTree) ?? []) + view.subviews.flatMap(layers)
        }
        return Set(layerTree(root) + layers(view)).flatMap { $0.animationKeys() ?? [] }
    }

    private func motion(_ view: NSView?) -> CAAnimation? {
        view?.layer?.animation(forKey: QuickPanelRowList.motionKey)
    }

    private func controlPoints(_ f: CAMediaTimingFunction?) -> [Float] {
        guard let f else { return [] }
        return (1...2).flatMap { i -> [Float] in
            var p: [Float] = [0, 0]
            f.getControlPoint(at: i, values: &p)
            return p
        }
    }

    /// AC-7 (To do part, R-9, 5.6, 5.7): the rows in the model's order, each `row:<id>` with the
    /// words drawn as its label; task rows with the done circle (filled when done), the source
    /// icons, the notes, Join and Review; "Sender · Subject" for mail; the offer under its row;
    /// "n more in HyperMe" and "n done"; To do's count; the empty line when there are no rows.
    func testTheTodoRowsAreDrawn() throws {
        let (c, list) = try todoPanel()
        let view = try XCTUnwrap(c.panel?.panelView)
        let words = [
            "Standup", "Gmail asks to send a message", "Call the bank", "Fix the login page",
            "Send the invoice", "Plan the sprint", "Write the quarterly summary of every team's numbers for the board meeting",
            "Sam Rivera · Lunch on Thursday?",
        ]
        XCTAssertEqual(list.rows.map { $0.accessibilityIdentifier() }, [
            "row:event:evt-standup", "row:waiting:connector:gmail", "row:task:12", "row:task:13",
            "row:task:15", "row:task:16", "row:task:17", "row:mail:14",
        ])
        XCTAssertEqual(list.rows.map { $0.accessibilityLabel() }, words)
        XCTAssertEqual(list.rows.map { $0.isAccessibilityElement() }, Array(repeating: true, count: 8))
        XCTAssertEqual(list.rows.map(\.titleLabel.stringValue), words)
        XCTAssertEqual(list.rows.map(\.iconName),
                       ["calendar", "approval", "you", "github", "you", "linear", "you", "mail"])
        XCTAssertEqual(list.rows.map(\.noteLabel.stringValue),
                       ["09:30", "", "overdue", "due 16:00", "due 17:00", "new", "", "2 h"])
        // task:13's note gives its place to the offer (5.6); the waiting row (Review alone, frames
        // A and C) and the plain task have none; the mail row shows its age.
        XCTAssertEqual(list.rows.map(\.noteLabel.isHidden), [false, true, false, true, false, false, true, false])
        XCTAssertEqual(list.rows.map { $0.doneCircle?.filled }, [nil, nil, false, true, false, false, false, nil])
        XCTAssertEqual(list.row("task:12")?.doneCircle?.accessibilityLabel(), "Done: Call the bank")
        XCTAssertEqual(list.rows.map { $0.buttons.keys.sorted() }, [
            ["join"], ["review"], [], [], [], [], [], ["draft", "more", "reply"],
        ])
        XCTAssertEqual(list.row("event:evt-standup")?.buttons["join"]?.title, "Join")
        XCTAssertEqual(list.row("waiting:connector:gmail")?.buttons["review"]?.title, "Review")
        // The mail row's buttons are on its second line, in the model's order (Reply, Draft, ⋯,
        // spec 5.6), hidden until it grows.
        XCTAssertEqual(list.row("mail:14")?.secondLine?.arrangedSubviews.map { $0.accessibilityIdentifier() },
                       ["reply:mail:14", "draft:mail:14", "more:mail:14"])
        XCTAssertEqual(list.row("mail:14")?.secondLine?.isHidden, true)
        // Keys held and no error: neither "Click to choose" nor the note line shows.
        XCTAssertTrue(view.clickToChoose.isHidden)
        XCTAssertTrue(view.noteLabel.isHidden)
        // The event is a two-line card (frames A and C); every other row one line.
        let heights = [2 * Tokens.Size.rowHeight] + Array(repeating: Tokens.Size.rowHeight, count: 7)
        XCTAssertEqual(list.rows.map(\.rowHeight), heights)
        XCTAssertEqual(list.rows.map(\.frame.height), heights)
        // The offer is in its row's note place, not a line of its own (5.6); "n more" and "n done"
        // share one line under the rows (frame C).
        XCTAssertEqual(list.stack.arrangedSubviews.map { $0.accessibilityIdentifier() }, [
            "row:event:evt-standup", "row:waiting:connector:gmail", "row:task:12", "row:task:13",
            "row:task:15", "row:task:16", "row:task:17", "row:mail:14", "",
        ])
        XCTAssertTrue(list.stack.arrangedSubviews.last === list.footer)
        XCTAssertTrue(list.moreButton.isDescendant(of: list.footer))
        XCTAssertTrue(list.doneLabel.isDescendant(of: list.footer))
        XCTAssertEqual(list.moreButton.title, "2 more in HyperMe")
        XCTAssertEqual(list.moreButton.accessibilityTitle(), "2 more in HyperMe")
        XCTAssertEqual(list.doneLabel.stringValue, "3 done")
        XCTAssertEqual(view.countLabels.first?.stringValue, "4")
        XCTAssertTrue(view.emptyLabel.isHidden)
        XCTAssertFalse(list.isHidden)
        // The selected row is highlighted; the others are not.
        XCTAssertEqual(list.rows.map { $0.layer?.backgroundColor == Tokens.Color.accentSelected.cgColor },
                       [false, false, true, false, false, false, false, false])

        // An empty To do says its line, with no rows.
        c.apply(.update(todo {
            $0["rows"] = NSArray()
            for key in ["more", "done_line", "selected", "offer"] { $0[key] = NSNull() }
        }))
        XCTAssertTrue(list.rows.isEmpty)
        XCTAssertTrue(list.isHidden)
        XCTAssertFalse(view.emptyLabel.isHidden)
        XCTAssertEqual(view.emptyLabel.stringValue, "Nothing to do yet. Ask \"Hyper, add a task …\"")
        c.apply(.close(cause: 0))
    }

    /// AC-8 (R-11, R-13), interface.md: each button sends its intent with the row's id, as Rust
    /// decodes it; the "more" line sends `more` / `open`. Nothing acts in Swift.
    func testEachButtonSendsItsIntent() throws {
        let (c, list) = try todoPanel(todo { $0["selected"] = "mail:14" })
        let mail = try XCTUnwrap(list.row("mail:14"))
        try XCTUnwrap(list.row("task:12")?.doneCircle).performClick(nil)
        try XCTUnwrap(list.row("event:evt-standup")?.buttons["join"]).performClick(nil)
        try XCTUnwrap(list.row("waiting:connector:gmail")?.buttons["review"]).performClick(nil)
        try XCTUnwrap(mail.buttons["reply"]).performClick(nil)
        try XCTUnwrap(mail.buttons["draft"]).performClick(nil)
        list.moreButton.performClick(nil)
        let offer = try XCTUnwrap(list.offerView)
        offer.yes.performClick(nil)
        offer.notNow.performClick(nil)
        XCTAssertEqual(events.map(\.kind), Array(repeating: 1, count: 8))
        XCTAssertEqual(intents, [
            intent("task:12", "done"), intent("event:evt-standup", "join"),
            intent("waiting:connector:gmail", "review"), intent("mail:14", "reply"),
            intent("mail:14", "draft"), intent("more", "open"), intent("task:13", "offer_yes"),
            intent("task:13", "offer_no"),
        ])
        // The buttons work on a panel that is neither key nor active.
        XCTAssertFalse(c.panel?.isKeyWindow ?? true)
        XCTAssertTrue(try XCTUnwrap(mail.buttons["draft"]).acceptsFirstMouse(for: nil))
        XCTAssertTrue(try XCTUnwrap(list.row("task:12")?.doneCircle).acceptsFirstMouse(for: nil))
        XCTAssertTrue(offer.yes.acceptsFirstMouse(for: nil))
        XCTAssertTrue(list.moreButton.acceptsFirstMouse(for: nil))
        // A row's selection or state is Rust's: a press changes nothing drawn.
        XCTAssertEqual(list.row("task:12")?.doneCircle?.filled, false)
        c.apply(.close(cause: 0))
    }

    /// AC-8 (5.4, 5.6, Q-5): ⋯ shows Summarise in Chat, Open in HyperMe, Remind me later
    /// (specs/1291-alerts, AC-14) and Not now at the button; a click sends `menu_opened` first (Rust lets go of the panel keys), each choice
    /// sends its intent, a close with no choice `menu_closed`. Rust's model naming that menu then
    /// does not open it again. The model's `menu` (⇧↵) opens it once, after the command returns.
    func testTheMoreMenu() throws {
        let (c, list) = try todoPanel(todo { $0["selected"] = "mail:14" })
        let more = try XCTUnwrap(list.row("mail:14")?.buttons["more"])
        XCTAssertEqual(more.accessibilityLabel(), "More")
        for choice in [0, 1, 2, 3, nil] {
            menuChoice = choice
            more.performClick(nil)
        }
        XCTAssertEqual(menus.count, 5)
        XCTAssertEqual(
            menus[0].menu.items.map(\.title), ["Summarise in Chat", "Open in HyperMe", "Remind me later", "Not now"])
        XCTAssertTrue(menus.allSatisfy { $0.anchor === more })
        XCTAssertEqual(intents, [
            intent("mail:14", "menu_opened"), intent("mail:14", "summarise"),
            intent("mail:14", "menu_opened"), intent("mail:14", "open"),
            intent("mail:14", "menu_opened"), intent("mail:14", "remind"),
            intent("mail:14", "menu_opened"), intent("mail:14", "not_now"),
            intent("mail:14", "menu_opened"), intent("mail:14", "menu_closed"),
        ])

        // Rust's answer to `menu_opened` names the menu a click opened: it does not open again.
        events = []
        menus = []
        c.apply(.update(todo {
            $0["selected"] = "mail:14"
            $0["menu"] = "mail:14"
        }))
        clock.advance(1)
        XCTAssertTrue(menus.isEmpty, "a click's menu is not opened twice")
        c.apply(.update(todo { $0["selected"] = "mail:14" }))

        events = []
        menus = []
        let shown = todo {
            $0["selected"] = "mail:14"
            $0["menu"] = "mail:14"
        }
        c.apply(.update(shown))
        XCTAssertTrue(menus.isEmpty, "not inside Rust's command")
        clock.advance(0)
        XCTAssertEqual(menus.count, 1)
        XCTAssertTrue(menus.first?.anchor === more)
        XCTAssertEqual(intents, [intent("mail:14", "menu_closed")])
        c.apply(.update(shown))
        clock.advance(1)
        XCTAssertEqual(menus.count, 1, "the same model shows it once")
        c.apply(.close(cause: 0))
    }

    /// AC-8 (R-10, 5.6): a mail row selected by the keys grows at once, with no hover delay; the
    /// rows above never move and the lines below move down; the highlight snaps. When the selection
    /// moves away it collapses 120 ms later.
    func testASelectedMailRowGrowsAtOnce() throws {
        let (c, list) = try todoPanel()
        let mail = try XCTUnwrap(list.row("mail:14"))
        let above = try XCTUnwrap(list.row("task:13"))
        let aboveFrame = above.frame
        let moreY = list.footer.frame.minY
        c.apply(.update(todo { $0["selected"] = "mail:14" }))
        XCTAssertTrue(mail.grown)
        XCTAssertEqual(mail.rowHeight, 2 * Tokens.Size.rowHeight)
        XCTAssertEqual(mail.secondLine?.isHidden, false)
        XCTAssertFalse(clock.delays.contains(QuickPanelMotion.mailHoverDelay))
        layout(c)
        XCTAssertEqual(above.frame, aboveFrame)
        XCTAssertEqual(list.footer.frame.minY, moreY + Tokens.Size.rowHeight)
        XCTAssertEqual(mail.layer?.backgroundColor, Tokens.Color.accentSelected.cgColor)
        XCTAssertEqual(list.row("task:12")?.layer?.backgroundColor, NSColor.clear.cgColor)
        XCTAssertNil(motion(list.row("task:12")), "the highlight snaps")

        c.apply(.update(todo { $0["selected"] = "task:12" }))
        clock.advance(QuickPanelMotion.mailGrow)
        XCTAssertTrue(mail.grown)
        clock.advance(QuickPanelMotion.mailCollapseDelay)
        XCTAssertFalse(mail.grown)
        XCTAssertEqual(mail.secondLine?.isHidden, false, "drawn while the row closes over it")
        clock.advance(QuickPanelMotion.mailCollapse)
        XCTAssertEqual(mail.secondLine?.isHidden, true)
        XCTAssertTrue(intents.isEmpty)
        c.apply(.close(cause: 0))
    }

    /// AC-8 (5.4, 5.6, R-32): an opening starts with nothing selected, as Rust opens it, so its
    /// first frame shows no row grown, coloured or moving from the last opening, whether a mail
    /// row was grown by the keys or by the pointer, or was still growing when the panel closed.
    /// Live run 50623601575 read the tree at once and found mail:1 still grown, collapsing 120 ms
    /// later; its review found the old selection's colour fading out on the first frame.
    func testAnOpeningShowsNoRowGrownFromTheLastOne() throws {
        let (c, list) = try todoPanel()
        let mail = try XCTUnwrap(list.row("mail:14"))
        let opening = todo { $0["selected"] = NSNull() }
        let atRest = {
            XCTAssertFalse(mail.grown)
            XCTAssertEqual(mail.secondLine?.isHidden, true)
            XCTAssertEqual(mail.rowHeight, Tokens.Size.rowHeight)
            XCTAssertEqual(mail.layer?.backgroundColor, mail.restColor.cgColor)
            XCTAssertNil(mail.layer?.animationKeys(), "no motion carried over")
            XCTAssertFalse(list.moving)
        }

        // Selected by the keys, and still growing when the panel closes.
        c.apply(.update(todo { $0["selected"] = "mail:14" }))
        XCTAssertTrue(mail.grown)
        XCTAssertNotNil(mail.layer?.animation(forKey: QuickPanelRowList.motionKey))
        c.apply(.close(cause: 0))
        c.apply(.open(model: opening, frame: frame, side: 1, parented: false))
        atRest()
        clock.advance(1)
        atRest()

        // Grown by the pointer.
        mail.mouseEntered(with: NSEvent())
        clock.advance(1)
        XCTAssertTrue(mail.grown)
        c.apply(.close(cause: 0))
        c.apply(.open(model: opening, frame: frame, side: 1, parented: false))
        atRest()
        clock.advance(1)
        XCTAssertFalse(mail.grown, "no timer left to grow it again")

        // Still collapsing when the panel closes: no longer grown, but its second line was shown.
        mail.mouseEntered(with: NSEvent())
        clock.advance(1)
        mail.mouseExited(with: NSEvent())
        clock.advance(QuickPanelMotion.mailCollapseDelay + 0.01)
        XCTAssertFalse(mail.grown)
        XCTAssertEqual(mail.secondLine?.isHidden, false)
        c.apply(.close(cause: 0))
        c.apply(.open(model: opening, frame: frame, side: 1, parented: false))
        atRest()

        // Ticked when it closed, gone by the next opening: it leaves at once, with no fold; a row
        // done while the panel was closed shows its circle filled, with no fill motion.
        let task = try XCTUnwrap(list.row("task:12"))
        c.apply(.update(todo {
            $0["selected"] = NSNull()
            (($0["rows"] as? NSMutableArray)?[2] as? NSMutableDictionary)?["done"] = true
        }))
        c.apply(.close(cause: 0))
        c.apply(.open(model: todo {
            $0["selected"] = NSNull()
            ($0["rows"] as? NSMutableArray)?.removeObject(at: 2)
            for case let row as NSMutableDictionary in ($0["rows"] as? NSMutableArray) ?? []
            where row["id"] as? String == "task:15" { row["done"] = true }
        }, frame: frame, side: 1, parented: false))
        XCTAssertEqual(list.row("task:15")?.doneCircle?.filled, true)
        XCTAssertTrue(list.folding.isEmpty)
        XCTAssertNil(task.superview)
        for view in list.rows {
            XCTAssertNil(view.layer?.animationKeys(), view.row.id)
            XCTAssertNil(view.doneCircle?.fill.animationKeys(), view.row.id)
        }
        c.apply(.close(cause: 0))
    }

    /// AC-8 (R-10, 5.6, 7.3): the pointer resting 250 ms on a mail row grows it; leaving collapses
    /// it 120 ms later; while it grows, hover changes wait; crossing to its buttons never collapses
    /// it; a short pass never grows it; hover never moves the selection. Tracked while another app
    /// is active.
    func testHoverGrowsAMailRowAfter250ms() throws {
        let (c, list) = try todoPanel()
        let mail = try XCTUnwrap(list.row("mail:14"))
        XCTAssertTrue(mail.trackingAreas.contains { $0.options.contains(.activeAlways) })
        let event = NSEvent()
        mail.mouseEntered(with: event)
        clock.advance(0.24)
        XCTAssertFalse(mail.grown)
        clock.advance(0.01)
        XCTAssertTrue(mail.grown)
        XCTAssertTrue(list.moving)
        XCTAssertEqual(list.row("task:12")?.layer?.backgroundColor, Tokens.Color.accentSelected.cgColor)
        XCTAssertEqual(mail.layer?.backgroundColor, Tokens.Color.hover.cgColor)

        // Leaving while it grows waits for the growth, then 120 ms, then collapses in 120 ms.
        mail.mouseExited(with: event)
        clock.advance(0.10)
        XCTAssertTrue(mail.grown)
        clock.advance(0.06)
        XCTAssertFalse(list.moving)
        XCTAssertTrue(mail.grown)
        clock.advance(0.12)
        XCTAssertFalse(mail.grown)
        clock.advance(0.12)
        XCTAssertEqual(mail.secondLine?.isHidden, true)
        XCTAssertEqual(clock.pending, 0)

        // Back within 120 ms (to its buttons): it stays grown.
        mail.mouseEntered(with: event)
        clock.advance(0.25 + 0.16)
        XCTAssertTrue(mail.grown)
        mail.mouseExited(with: event)
        clock.advance(0.1)
        mail.mouseEntered(with: event)
        clock.advance(1)
        XCTAssertTrue(mail.grown)
        mail.mouseExited(with: event)
        clock.advance(1)
        XCTAssertFalse(mail.grown)

        // A pass under 250 ms never grows it; a non-mail row never grows.
        mail.mouseEntered(with: event)
        clock.advance(0.2)
        mail.mouseExited(with: event)
        let task = try XCTUnwrap(list.row("task:13"))
        task.mouseEntered(with: event)
        clock.advance(1)
        XCTAssertFalse(mail.grown)
        XCTAssertFalse(task.grown)
        XCTAssertEqual(task.rowHeight, Tokens.Size.rowHeight)
        XCTAssertTrue(intents.isEmpty, "hover sends nothing and never selects")
        c.apply(.close(cause: 0))
    }

    /// AC-7, AC-8 (5.6, spec 391 R-18): the offer shows in its row's note place ("in the note line"),
    /// with Yes (the main button) and Not now, and no line under the row; "⏎" shows only when ↵
    /// may answer it (`keys`). The row's note comes back when the offer goes.
    func testTheOfferAndItsKeysHint() throws {
        let (c, list) = try todoPanel()
        let offer = try XCTUnwrap(list.offerView)
        XCTAssertEqual(offer.accessibilityIdentifier(), "offer:task:13")
        XCTAssertEqual(offer.question.stringValue, "Close #350 in GitHub?")
        // AC-7: the full question for VoiceOver and the tooltip.
        XCTAssertEqual(offer.question.accessibilityLabel(), "Close AndresHG/HyperMe#350 in GitHub too?")
        XCTAssertEqual(offer.question.toolTip, "Close AndresHG/HyperMe#350 in GitHub too?")
        XCTAssertEqual(offer.accessibilityLabel(), "Close AndresHG/HyperMe#350 in GitHub too?")
        XCTAssertEqual(offer.yes.title, "Yes")
        XCTAssertEqual(offer.notNow.title, "Not now")
        XCTAssertFalse(offer.keysHint.isHidden)
        XCTAssertEqual(offer.keysHint.stringValue, "⏎")
        let row = try XCTUnwrap(list.row("task:13"))
        XCTAssertTrue(row.offer === offer)
        XCTAssertTrue(offer.isDescendant(of: row))
        XCTAssertTrue(row.noteLabel.isHidden, "the offer takes the note's place")
        XCTAssertFalse(list.stack.arrangedSubviews.contains { $0 === offer })
        XCTAssertEqual(offer.yes.layer?.backgroundColor, Tokens.Color.accentStrong.cgColor)
        XCTAssertEqual(offer.notNow.layer?.backgroundColor, Tokens.Color.controlBg.cgColor)

        c.apply(.update(todo { ($0["offer"] as? NSMutableDictionary)?["keys"] = false }))
        XCTAssertTrue(list.offerView === offer)
        XCTAssertTrue(offer.keysHint.isHidden)

        c.apply(.update(todo { $0["offer"] = NSNull() }))
        XCTAssertNil(list.offerView)
        XCTAssertNil(row.offer)
        XCTAssertNil(offer.superview)
        XCTAssertFalse(row.noteLabel.isHidden)
        c.apply(.close(cause: 0))
    }

    /// AC-8 (5.4): when the panel keys let go (`held` false) the selection's highlight fades in
    /// 120 ms and "Click to choose" shows; held again, the line hides and the highlight snaps back.
    /// On an empty To do the line never shows.
    func testReleasedKeysFadeTheHighlightAndSayClickToChoose() throws {
        let (c, list) = try todoPanel()
        let view = try XCTUnwrap(c.panel?.panelView)
        let task = try XCTUnwrap(list.row("task:12"))
        XCTAssertTrue(view.clickToChoose.isHidden)
        c.apply(.update(todo { $0["held"] = false }))
        XCTAssertFalse(view.clickToChoose.isHidden)
        XCTAssertEqual(view.clickToChoose.stringValue, "Click to choose")
        XCTAssertEqual(view.clickToChoose.accessibilityIdentifier(), "click-to-choose")
        XCTAssertEqual(task.layer?.backgroundColor, NSColor.clear.cgColor)
        let fade = try XCTUnwrap(motion(task) as? CABasicAnimation)
        XCTAssertEqual(fade.keyPath, "backgroundColor")
        XCTAssertEqual(fade.duration, QuickPanelMotion.highlightFade)
        XCTAssertEqual(fade.fromValue as! CGColor, Tokens.Color.accentSelected.cgColor)
        clock.advance(QuickPanelMotion.highlightFade)
        XCTAssertNil(motion(task))
        // The same model again starts nothing.
        c.apply(.update(todo { $0["held"] = false }))
        XCTAssertNil(motion(task))
        XCTAssertEqual(clock.pending, 0)

        c.apply(.update(todoModel))
        XCTAssertTrue(view.clickToChoose.isHidden)
        XCTAssertEqual(task.layer?.backgroundColor, Tokens.Color.accentSelected.cgColor)
        XCTAssertNil(motion(task), "the highlight snaps back")

        c.apply(.update(todo {
            $0["held"] = false
            $0["rows"] = NSArray()
            for key in ["more", "done_line", "selected", "offer"] { $0[key] = NSNull() }
        }))
        XCTAssertTrue(view.clickToChoose.isHidden)
        XCTAssertTrue(intents.isEmpty)
        c.apply(.close(cause: 0))
    }

    /// Spec 1049 AC-10a, Q-8: the row drawn selected is selected to accessibility, as a reader of
    /// the live panel sees it; no other row is, and none once the keys let go.
    func testTheRowDrawnSelectedIsSelectedToAccessibility() throws {
        let (c, list) = try todoPanel()
        let selected = { list.rows.filter { $0.isAccessibilitySelected() }.map(\.row.id) }
        XCTAssertEqual(selected(), ["task:12"])
        c.apply(.update(todo { $0["selected"] = "waiting:connector:gmail" }))
        XCTAssertEqual(selected(), ["waiting:connector:gmail"])
        c.apply(.update(todo { $0["held"] = false }))
        XCTAssertEqual(selected(), [])
        c.apply(.close(cause: 0))
    }

    /// R-14a (7.6, frame C), AC-7: the model's note is the red error line under the rows, one
    /// line cut with "…" and its whole text in the tooltip; when To do could not be read (`retry`) Retry, the main
    /// button, sits at its end sending `note` / `retry`; a failed action's note has no Retry; null
    /// hides it.
    func testTheNoteIsTheRedErrorLine() throws {
        let (c, _) = try todoPanel()
        let view = try XCTUnwrap(c.panel?.panelView)
        XCTAssertTrue(view.noteLabel.isHidden)
        // A failed action: the red line alone.
        c.apply(.update(todo { $0["note"] = "Couldn't reach Gmail." }))
        layout(c)
        XCTAssertFalse(view.noteLabel.isHidden)
        XCTAssertTrue(view.retryButton.isHidden)
        let error = "Couldn't read your to-do list. The task store did not answer; the panel keeps "
            + "what it had and will read the list again the next time it opens."
        c.apply(.update(todo {
            $0["note"] = error
            $0["retry"] = true
        }))
        layout(c)
        XCTAssertFalse(view.noteLabel.isHidden)
        XCTAssertEqual(view.noteLabel.stringValue, error)
        XCTAssertEqual(view.noteLabel.accessibilityIdentifier(), "note")
        XCTAssertEqual(view.noteLabel.textColor, Tokens.Color.redText)
        XCTAssertFalse(view.noteLine.isHidden)
        // One line, cut with "…", the whole text in its tooltip (design pass, round 2).
        XCTAssertEqual(view.noteLabel.maximumNumberOfLines, 1)
        XCTAssertEqual(view.noteLabel.lineBreakMode, .byTruncatingTail)
        XCTAssertEqual(view.noteLabel.toolTip, error)
        // Retry, the main button, at the end of the line (frame C, 7.6).
        XCTAssertFalse(view.retryButton.isHidden)
        XCTAssertEqual(view.retryButton.title, "Retry")
        XCTAssertEqual(view.retryButton.layer?.backgroundColor, Tokens.Color.accentStrong.cgColor)
        let retry = view.retryButton.convert(view.retryButton.bounds, to: view)
        XCTAssertGreaterThan(retry.minX, view.noteLabel.convert(view.noteLabel.bounds, to: view).maxX - 1)
        view.retryButton.performClick(nil)
        XCTAssertEqual(intents, [intent("note", "retry")])
        let line = try XCTUnwrap(view.noteLabel.font).boundingRectForFont.height
        XCTAssertLessThan(view.noteLabel.frame.height, line * 1.6, "one line")
        XCTAssertLessThan(view.noteLabel.frame.width, view.noteLabel.intrinsicContentSize.width, "cut")
        // Under the rows, above the ask box; all in the panel's own coordinates, since the rows and
        // the lines sit in a stack of their own.
        let note = view.noteLabel.convert(view.noteLabel.bounds, to: view)
        XCTAssertLessThan(note.maxY, view.rowList.convert(view.rowList.bounds, to: view).minY + 1)
        XCTAssertGreaterThan(note.minY, view.askField.frame.maxY - 1)
        // A read that failed with no rows: the red line, never the empty line.
        c.apply(.update(todo {
            $0["rows"] = NSMutableArray()
            $0["selected"] = NSNull()
            $0["offer"] = NSNull()
            $0["more"] = NSNull()
            $0["done_line"] = NSNull()
            $0["note"] = "Couldn't read your to-do list."
            $0["retry"] = true
        }))
        XCTAssertEqual(view.emptyLabel.stringValue, "", "never the empty line's words")
        XCTAssertFalse(view.retryButton.isHidden)
        // Design pass, round 3: with no rows the red line and Retry sit where the empty line's
        // words go, at the top of the list's place on its text edge; nothing sits at the bottom.
        layout(c)
        let top = view.noteLine.convert(view.noteLine.bounds, to: view)
        let empty = view.emptyLabel.convert(view.emptyLabel.bounds, to: view)
        // The view is not flipped: above is a larger y.
        XCTAssertGreaterThan(top.minY, empty.maxY - 1, "above the empty place, at the top of the middle")
        XCTAssertEqual(view.noteLabel.convert(view.noteLabel.bounds, to: view).minX, empty.minX, accuracy: 0.5,
                       "on the empty line's text edge")
        XCTAssertGreaterThan(empty.height, 100, "the list's height stays below it, not a bottom line")
        XCTAssertEqual(view.noteLabel.accessibilityIdentifier(), "note")
        XCTAssertEqual(view.retryButton.accessibilityIdentifier(), "retry")
        // Rows again: the red line goes back under them.
        c.apply(.update(todo {
            $0["note"] = "Couldn't reach Gmail."
        }))
        layout(c)
        let under = view.noteLabel.convert(view.noteLabel.bounds, to: view)
        XCTAssertLessThan(under.maxY, view.rowList.convert(view.rowList.bounds, to: view).minY + 1)
        c.apply(.update(todoModel))
        XCTAssertTrue(view.noteLabel.isHidden)
        c.apply(.close(cause: 0))
    }

    /// AC-11 (5.4, design pass, round 2): with no row drawn selected (none, or the panel keys let
    /// go) the list sits at its top at 360 pt, so the event card is whole under the separator; a
    /// row selected with the keys held comes into view.
    func testWithNothingSelectedTheListIsAtItsTop() throws {
        let c = makeController()
        c.apply(.open(model: emptyModel, frame: NSRect(x: offscreen, y: offscreen, width: 360, height: 400),
                      side: 1, parented: false))
        let list = try XCTUnwrap(c.panel?.panelView.rowList)
        let note = "Couldn't reach Gmail. Showing the last list."
        c.apply(.update(todo {
            $0["selected"] = NSNull()
            $0["note"] = note
        }))
        layout(c)
        XCTAssertEqual(list.scroll.contentView.bounds.origin.y, 0)
        // Design pass, round 3: the stale-list line is whole at 360 pt, its tooltip the same.
        let view = try XCTUnwrap(c.panel?.panelView)
        XCTAssertGreaterThanOrEqual(view.noteLabel.frame.width, view.noteLabel.intrinsicContentSize.width - 0.5)
        XCTAssertEqual(view.noteLabel.toolTip, note)
        // The last row selected scrolls it into view; the keys let go, the list goes back up.
        c.apply(.update(todo {
            $0["selected"] = "mail:14"
            $0["note"] = note
        }))
        layout(c)
        let clip = list.scroll.contentView.bounds
        XCTAssertGreaterThan(clip.origin.y, 0)
        // Design pass, round 3: the jump lands on a row's top, so no sliver of the event card
        // stays under the separator, and the selected row is wholly in view.
        XCTAssertTrue(list.rows.contains { abs($0.frame.minY - clip.minY) < 0.5 },
                      "the visible top \(clip.minY) is a row's top")
        let mail = try XCTUnwrap(list.row("mail:14")).frame
        XCTAssertTrue(clip.contains(mail), "the selected row is whole")
        c.apply(.update(todo {
            $0["selected"] = "mail:14"
            $0["held"] = false
            $0["note"] = note
        }))
        layout(c)
        XCTAssertEqual(list.scroll.contentView.bounds.origin.y, 0)
        c.apply(.close(cause: 0))
    }

    /// AC-11 (design pass, round 2): with rows, with nothing to do, and after a read that failed,
    /// the panel keeps its frame, its header and its bottom bar where they were; the list's place
    /// keeps its height.
    func testEveryStateKeepsTheFrame() throws {
        for (width, height) in [(420.0, 520.0), (360.0, 400.0)] {
            let c = makeController()
            let frame = NSRect(x: offscreen, y: offscreen, width: width, height: height)
            c.apply(.open(model: emptyModel, frame: frame, side: 1, parented: false))
            let view = try XCTUnwrap(c.panel?.panelView)
            var seen: [[NSRect]] = []
            for model in [
                todoModel,
                todo {
                    $0["rows"] = NSMutableArray()
                    $0["selected"] = NSNull()
                    $0["offer"] = NSNull()
                    $0["more"] = NSNull()
                    $0["done_line"] = NSNull()
                },
                todo {
                    $0["rows"] = NSMutableArray()
                    $0["selected"] = NSNull()
                    $0["offer"] = NSNull()
                    $0["more"] = NSNull()
                    $0["done_line"] = NSNull()
                    $0["note"] = "Couldn't read your to-do list."
                    $0["retry"] = true
                },
            ] {
                c.apply(.update(model))
                layout(c)
                let panel = try XCTUnwrap(c.panel)
                seen.append([panel.frame, view.frame, view.dateLabel.convert(view.dateLabel.bounds, to: view),
                             view.askField.frame])
            }
            XCTAssertEqual(seen[0][0], frame, "at \(width) pt")
            XCTAssertEqual(seen[1], seen[0], "empty, at \(width) pt")
            XCTAssertEqual(seen[2], seen[0], "failed, at \(width) pt")
            c.apply(.close(cause: 0))
        }
    }

    /// 5.6 (owner, 19 December 2026): the model's info is a quiet line under the rows, in the
    /// secondary label colour, not the red line ("The GitHub issue is still closed." after ⌘Z took
    /// back a tick whose issue the offer's Yes closed); null hides it.
    func testTheInfoIsAQuietLine() throws {
        let (c, _) = try todoPanel()
        let view = try XCTUnwrap(c.panel?.panelView)
        XCTAssertTrue(view.infoLabel.isHidden)
        c.apply(.update(todo { $0["info"] = "The GitHub issue is still closed." }))
        layout(c)
        XCTAssertFalse(view.infoLabel.isHidden)
        XCTAssertTrue(view.noteLabel.isHidden)
        XCTAssertEqual(view.infoLabel.stringValue, "The GitHub issue is still closed.")
        XCTAssertEqual(view.infoLabel.accessibilityIdentifier(), "info")
        XCTAssertEqual(view.infoLabel.textColor, Tokens.Color.labelSecondary)
        let info = view.infoLabel.convert(view.infoLabel.bounds, to: view)
        XCTAssertLessThan(info.maxY, view.rowList.convert(view.rowList.bounds, to: view).minY + 1)
        XCTAssertGreaterThan(info.minY, view.askField.frame.maxY - 1)
        // The design pass (PR #1143): the quiet line starts on the rows' text edge, as the empty
        // line does (DESIGN.md check 2).
        c.apply(.update(todo { $0["rows"] = NSArray(); $0["info"] = "Copied" }))
        layout(c)
        XCTAssertFalse(view.emptyLabel.isHidden)
        XCTAssertEqual(view.infoLabel.convert(view.infoLabel.bounds, to: view).minX,
                       view.emptyLabel.convert(view.emptyLabel.bounds, to: view).minX, accuracy: 0.5)
        c.apply(.update(todoModel))
        XCTAssertTrue(view.infoLabel.isHidden)
        c.apply(.close(cause: 0))
    }

    /// 5.4, 5.8 (review of slice 3, critic 1; card #1118): ↑ ↓ moving the selection past the rows
    /// in view scrolls its row into view at once, with no animation; a task row as a mail row.
    func testTheSelectedRowScrollsIntoView() throws {
        // More rows than the panel's height holds (Rust sends at most eleven; the panel may be
        // resized smaller in slice 6).
        let rows: [[String: Any]] = (1...30).map { n in
            [
                "id": "task:\(n)", "kind": "task", "icon": "you", "title": "Task \(n)",
                "sender": NSNull(), "note": NSNull(), "soon": NSNull(), "warn": false, "actions": ["done"], "done": false,
                "back": NSNull(),
            ]
        }
        let many = todo {
            $0["rows"] = rows
            $0["offer"] = NSNull()
            $0["selected"] = "task:1"
        }
        let (c, list) = try todoPanel(many)
        let clip = list.scroll.contentView
        let last = try XCTUnwrap(list.row("task:30"))
        func shown(_ view: NSView) -> Bool {
            clip.documentVisibleRect.contains(view.convert(view.bounds, to: clip.documentView))
        }
        XCTAssertFalse(shown(last), "the panel shows fewer rows")
        c.apply(.update(todo {
            $0["rows"] = rows
            $0["offer"] = NSNull()
            $0["selected"] = "task:30"
        }))
        XCTAssertTrue(shown(last))
        XCTAssertTrue(running(c).isEmpty, "no animation")
        let first = try XCTUnwrap(list.row("task:1"))
        c.apply(.update(todo {
            $0["rows"] = rows
            $0["offer"] = NSNull()
            $0["selected"] = "task:1"
        }))
        XCTAssertTrue(shown(first))
        c.apply(.close(cause: 0))
    }

    /// R-14 (5.6): with Reduce motion a row's height changes at once, nothing moves, and the
    /// buttons fade in 100 ms; the hover delays stay.
    func testReduceMotion() throws {
        let (c, list) = try todoPanel(reduced: true)
        let mail = try XCTUnwrap(list.row("mail:14"))
        c.apply(.update(todo { $0["selected"] = "mail:14" }))
        XCTAssertTrue(mail.grown)
        XCTAssertFalse(list.moving)
        let line = try XCTUnwrap(mail.secondLine)
        let fade = try XCTUnwrap(motion(line) as? CABasicAnimation)
        XCTAssertEqual(fade.keyPath, "opacity")
        XCTAssertEqual(fade.duration, QuickPanelMotion.reducedFade)
        XCTAssertNil(motion(mail))
        XCTAssertNil(motion(list.footer))

        c.apply(.update(todoModel))
        clock.advance(QuickPanelMotion.mailCollapseDelay)
        XCTAssertFalse(mail.grown)
        XCTAssertTrue(line.isHidden)
        mail.mouseEntered(with: NSEvent())
        clock.advance(QuickPanelMotion.mailHoverDelay)
        XCTAssertTrue(mail.grown)
        XCTAssertFalse(list.moving)
        XCTAssertNil(motion(mail))
        c.apply(.close(cause: 0))
    }

    /// AC-11 (R-14, section 5): each change's timing: mail grow 160 ms after 250 ms of hover and
    /// collapse 120 ms after 120 ms, ease-out; tick fill 120 ms, then Rust's 600 ms, then fold
    /// 180 ms; the highlight fades in 120 ms when the selection goes. The open, the close and the
    /// tabs' motions (5.1, 5.7) have their times here and run in their own tests below.
    func testTimingsMatch() throws {
        XCTAssertEqual(QuickPanelShow.open, 0.18)
        XCTAssertEqual(QuickPanelShow.openFade, 0.12)
        XCTAssertEqual(QuickPanelShow.openScale, 0.94)
        XCTAssertEqual(QuickPanelShow.close, 0.14)
        XCTAssertEqual(QuickPanelShow.closeScale, 0.96)
        XCTAssertEqual(QuickPanelShow.reduced, 0.1)
        XCTAssertEqual(QuickPanelShow.replaced, 1, "interface.md's number, Rust's CLOSE_REPLACED")
        XCTAssertEqual(QuickPanelMotion.segment, 0.18)
        XCTAssertEqual(QuickPanelMotion.tabContent, 0.12)
        XCTAssertEqual(QuickPanelMotion.mailHoverDelay, 0.25)
        XCTAssertEqual(QuickPanelMotion.mailGrow, 0.16)
        XCTAssertEqual(QuickPanelMotion.mailCollapseDelay, 0.12)
        XCTAssertEqual(QuickPanelMotion.mailCollapse, 0.12)
        XCTAssertEqual(QuickPanelMotion.tickFill, 0.12)
        XCTAssertEqual(QuickPanelMotion.tickStay, 0.6)
        XCTAssertEqual(QuickPanelMotion.fold, 0.18)
        XCTAssertEqual(QuickPanelMotion.highlightFade, 0.12)
        XCTAssertEqual(QuickPanelMotion.reducedFade, 0.1)
        XCTAssertEqual(controlPoints(QuickPanelMotion.easing), Tokens.Motion.easing)

        let (c, list) = try todoPanel()
        let mail = try XCTUnwrap(list.row("mail:14"))
        mail.mouseEntered(with: NSEvent())
        XCTAssertEqual(clock.delays.last, 0.25)
        clock.advance(0.25)
        let grow = try XCTUnwrap(motion(mail))
        XCTAssertEqual(grow.duration, 0.16)
        XCTAssertEqual(controlPoints(grow.timingFunction), Tokens.Motion.easing)
        XCTAssertEqual(motion(list.footer)?.duration, 0.16, "the lines below move with it")
        XCTAssertNil(motion(list.row("task:13")), "the rows above never move")
        mail.mouseExited(with: NSEvent())
        clock.advance(0.16)
        XCTAssertNil(motion(mail))
        XCTAssertEqual(clock.delays.last, 0.12)
        clock.advance(0.12)
        XCTAssertEqual(motion(mail)?.duration, 0.12)
        clock.advance(0.12)

        // The selection goes (the panel keys let go): its highlight fades in 120 ms.
        c.apply(.update(todo { $0["selected"] = NSNull() }))
        let fade = try XCTUnwrap(motion(list.row("task:12")) as? CABasicAnimation)
        XCTAssertEqual(fade.keyPath, "backgroundColor")
        XCTAssertEqual(fade.duration, 0.12)
        clock.advance(0.12)

        // A tick: the circle fills in 120 ms; after Rust's 600 ms the row leaves and folds in 180 ms.
        let task = try XCTUnwrap(list.row("task:12"))
        let ticked = todo {
            $0["selected"] = NSNull()
            (($0["rows"] as? NSMutableArray)?[2] as? NSMutableDictionary)?["done"] = true
        }
        c.apply(.update(ticked))
        let fill = try XCTUnwrap(task.doneCircle?.fill.animation(forKey: QuickPanelRowList.motionKey))
        XCTAssertEqual(fill.duration, 0.12)
        XCTAssertEqual(task.doneCircle?.filled, true)
        clock.advance(QuickPanelMotion.tickStay)
        c.apply(.update(todo {
            $0["selected"] = NSNull()
            ($0["rows"] as? NSMutableArray)?.removeObject(at: 2)
        }))
        XCTAssertEqual(list.folding.map { $0 === task }, [true])
        XCTAssertEqual(motion(task)?.duration, 0.18)
        XCTAssertEqual(task.rowHeight, 0)
        XCTAssertTrue(list.stack.arrangedSubviews.contains { $0 === task }, "folds in place")
        clock.advance(0.18)
        XCTAssertTrue(list.folding.isEmpty)
        XCTAssertNil(task.superview)
        c.apply(.close(cause: 0))
    }

    /// AC-11 (5.8): open and unchanged, nothing runs: no animation and no timer; after a change
    /// and its time, none remains.
    func testNoAnimationAtRest() throws {
        let (c, list) = try todoPanel()
        XCTAssertEqual(running(c), [])
        XCTAssertEqual(clock.pending, 0)
        c.apply(.update(todoModel))
        XCTAssertEqual(running(c), [])
        XCTAssertEqual(clock.pending, 0)

        let mail = try XCTUnwrap(list.row("mail:14"))
        mail.mouseEntered(with: NSEvent())
        clock.advance(1)
        mail.mouseExited(with: NSEvent())
        clock.advance(1)
        c.apply(.update(todo { $0["selected"] = "mail:14" }))
        c.apply(.update(todo {
            $0["selected"] = NSNull()
            (($0["rows"] as? NSMutableArray)?[2] as? NSMutableDictionary)?["done"] = true
        }))
        clock.advance(1)
        c.apply(.update(todo {
            $0["selected"] = NSNull()
            ($0["rows"] as? NSMutableArray)?.removeObject(at: 2)
        }))
        clock.advance(1)
        XCTAssertFalse(mail.grown)
        XCTAssertEqual(running(c), [])
        XCTAssertEqual(clock.pending, 0)
        c.apply(.close(cause: 0))
    }

    // MARK: The look of frames A and C (design gate, slice 3)

    /// AC-11 (design gate): every row's title, the mail row's buttons and the offer start on one edge
    /// (`textEdge`), task rows with their circle and the others with an empty slot, the icons in
    /// one column; "n more · n done" and "Click to choose" on the rows' leading inset.
    func testTextEdgesLineUp() throws {
        let (c, list) = try todoPanel(todo {
            $0["selected"] = "mail:14"
            $0["held"] = false
        })
        layout(c)
        let rows = list.rows.filter { !$0.isEvent }
        // Where each view's content starts (its alignment rect: a label's frame reaches past its
        // text by the cell's inset).
        let x = { (v: NSView, r: NSView) in
            v.superview!.convert(v.alignmentRect(forFrame: v.frame), to: r).minX
        }
        XCTAssertEqual(rows.map { x($0.titleLabel, $0) }, Array(repeating: QuickPanelRowView.textEdge, count: rows.count))
        XCTAssertEqual(QuickPanelRowView.textEdge, 3 * Tokens.Space.n2 + 2 * QuickPanelRowView.iconSize)
        let mail = try XCTUnwrap(list.row("mail:14"))
        XCTAssertEqual(x(try XCTUnwrap(mail.buttons["reply"]), mail), QuickPanelRowView.textEdge)
        XCTAssertEqual(x(list.footer.arrangedSubviews[0], list.stack), Tokens.Space.n2)
        XCTAssertEqual(x(list.clickToChoose, list.stack), Tokens.Space.n2)
        c.apply(.close(cause: 0))
    }

    /// AC-11 (5.4, design gate): "Click to choose" sits directly under the last row, above the "n more ·
    /// n done" line, not at the panel's bottom.
    func testClickToChooseSitsUnderTheLastRow() throws {
        let (c, list) = try todoPanel(todo { $0["held"] = false })
        layout(c)
        let view = try XCTUnwrap(c.panel?.panelView)
        XCTAssertFalse(view.clickToChoose.isHidden)
        let last = try XCTUnwrap(list.rows.last)
        let line = list.clickToChoose.convert(list.clickToChoose.bounds, to: list.stack)
        let lastFrame = last.frame
        // The stack is flipped: y runs down.
        XCTAssertLessThan(abs(line.midY - (lastFrame.maxY + Tokens.Size.rowHeight / 2)), 1)
        XCTAssertGreaterThan(list.footer.frame.minY, line.maxY - 1)
        c.apply(.close(cause: 0))
    }

    /// AC-7, AC-11 (frames A and C): the header shows Rust's date and "Open in HyperMe ⌘↑", whose
    /// click is `home` / `open` (what ⌘↑ does), at their own heights with no layout conflict (the
    /// header's height and its views' are all kept); the tab count sits inside its segment (#1127).
    func testTheHeaderAndTheSegmentedTabs() throws {
        let (c, _) = try todoPanel()
        let view = try XCTUnwrap(c.panel?.panelView)
        layout(c)
        let header = try XCTUnwrap(view.openButton.superview)
        XCTAssertEqual(header.frame.height, Tokens.Size.controlHeight)
        XCTAssertEqual(view.openButton.frame.height, Tokens.Size.controlHeightSmall)
        XCTAssertEqual(view.openButton.frame.midY, header.bounds.midY, accuracy: 0.5)
        XCTAssertEqual(view.dateLabel.frame.midY, header.bounds.midY, accuracy: 0.5)
        XCTAssertEqual(view.dateLabel.stringValue, "Thursday 17 December")
        XCTAssertEqual(view.openButton.title, "Open in HyperMe ⌘↑")
        XCTAssertEqual(view.openButton.contentTintColor, Tokens.Color.accentText)
        view.openButton.performClick(nil)
        XCTAssertEqual(intents, [intent("home", "open")])
        let count = try XCTUnwrap(view.countLabels.first)
        XCTAssertTrue(count.isDescendant(of: view.segments[0]))
        XCTAssertTrue(view.tabButtons[0].isDescendant(of: view.segments[0]))
        layout(c)
        XCTAssertEqual(view.tabFill.layer?.backgroundColor, Tokens.Color.controlBg.cgColor)
        XCTAssertEqual(view.segments.map { $0.frame == view.tabFill.frame }, [true, false, false])
        c.apply(.close(cause: 0))
    }

    /// AC-11 (7.3): the panel is the web sheet's flat frame, with that sheet's colours for the edge,
    /// the tabs' track and the ask box, so none of them is lost on it. The images do not hold the
    /// background: their tolerance is wider than the step from the pill's near-black; the shown tab's count has
    /// its tab's colour, another tab's the secondary one.
    func testThePanelHasTheWebSheetsColours() throws {
        let (c, _) = try todoPanel()
        let view = try XCTUnwrap(c.panel?.panelView)
        layout(c)
        XCTAssertEqual(view.layer?.backgroundColor, Tokens.Color.contentBg.cgColor)
        XCTAssertEqual(view.layer?.borderColor, Tokens.Color.separator.cgColor)
        XCTAssertEqual(view.tabFill.superview?.layer?.backgroundColor, Tokens.Color.fill.cgColor)
        XCTAssertEqual(view.askField.layer?.backgroundColor, Tokens.Color.fill.cgColor)
        let count = try XCTUnwrap(view.countLabels.first)
        XCTAssertEqual(count.textColor, Tokens.Color.label)
        c.apply(.update(todo { $0["tab"] = 1 }))
        XCTAssertEqual(try XCTUnwrap(view.countLabels.first).textColor, Tokens.Color.labelSecondary)
        c.apply(.close(cause: 0))
    }

    /// AC-7 (frames A and C): the event is a card in the accent tint with its time, its title and when
    /// it starts in the accent text colour, and Join as the main button; a note Rust marks
    /// `warn` (due today, overdue) is in the warning colour, every other note grey, whatever its
    /// words; Review is a quiet text button; Draft and Yes are the main button.
    func testTheRowsLook() throws {
        let (c, list) = try todoPanel(todo { $0["selected"] = NSNull() })
        let event = try XCTUnwrap(list.row("event:evt-standup"))
        XCTAssertEqual(event.layer?.backgroundColor, Tokens.Color.accentSoft.cgColor)
        XCTAssertEqual(event.noteLabel.stringValue, "09:30")
        XCTAssertEqual(event.soonLabel.stringValue, "in 1 h 30 min")
        XCTAssertEqual(event.soonLabel.textColor, Tokens.Color.accentText)
        XCTAssertEqual(event.buttons["join"]?.layer?.backgroundColor, Tokens.Color.accentStrong.cgColor)
        XCTAssertEqual(event.buttons["join"]?.contentTintColor, Tokens.Color.onAccent)
        XCTAssertEqual(list.row("task:12")?.noteLabel.textColor, Tokens.Color.orangeText)
        XCTAssertEqual(list.row("task:13")?.noteLabel.textColor, Tokens.Color.orangeText)
        XCTAssertEqual(list.row("waiting:connector:gmail")?.noteLabel.textColor, Tokens.Color.labelSecondary)
        // Swift decides nothing: the colour follows `warn`, not the note's words.
        c.apply(.update(todo {
            $0["selected"] = NSNull()
            (($0["rows"] as? NSArray)?[2] as? NSMutableDictionary)?["warn"] = false
        }))
        XCTAssertEqual(list.row("task:12")?.noteLabel.stringValue, "overdue")
        XCTAssertEqual(list.row("task:12")?.noteLabel.textColor, Tokens.Color.labelSecondary)
        let review = try XCTUnwrap(list.row("waiting:connector:gmail")?.buttons["review"])
        XCTAssertEqual(review.layer?.backgroundColor, NSColor.clear.cgColor)
        XCTAssertEqual(review.contentTintColor, Tokens.Color.labelSecondary)
        let mail = try XCTUnwrap(list.row("mail:14"))
        XCTAssertEqual(mail.buttons["draft"]?.layer?.backgroundColor, Tokens.Color.accentStrong.cgColor)
        XCTAssertEqual(mail.buttons["reply"]?.layer?.backgroundColor, Tokens.Color.controlBg.cgColor)
        XCTAssertEqual(mail.buttons["more"]?.layer?.backgroundColor, Tokens.Color.controlBg.cgColor)
        // "n more · n done" on one line, the dot only when both show.
        XCTAssertFalse(list.footer.arrangedSubviews[2].isHidden)
        c.apply(.update(todo { $0["done_line"] = NSNull() }))
        XCTAssertTrue(list.footer.arrangedSubviews[2].isHidden)
        XCTAssertTrue(list.doneLabel.isHidden)
        c.apply(.close(cause: 0))
    }

    /// AC-7, AC-11 (5.6, design gate, review): at both sizes the offer fits on its row, one line:
    /// the question's whole text shows with the issue's number ("Close #350 in GitHub?"; the title
    /// gives way, not the question), and Yes and Not now stay whole inside the row.
    func testTheOfferFitsAtTheSmallestSize() throws {
        for width in [360.0, 420.0] {
            let c = makeController()
            let height = width == 360 ? 400.0 : 520.0
            c.apply(.open(model: emptyModel, frame: NSRect(x: offscreen, y: offscreen, width: width, height: height), side: 1, parented: false))
            c.apply(.update(todoModel))
            // A row packs its offer at layout, then lays out again.
            layout(c)
            layout(c)
            let list = try XCTUnwrap(c.panel?.panelView.rowList)
            let row = try XCTUnwrap(list.row("task:13"))
            let offer = try XCTUnwrap(row.offer)
            XCTAssertEqual(offer.question.stringValue, "Close #350 in GitHub?")
            XCTAssertEqual(offer.question.maximumNumberOfLines, 1)
            XCTAssertEqual(row.frame.height, Tokens.Size.rowHeight)
            XCTAssertGreaterThanOrEqual(
                offer.question.frame.width, offer.question.intrinsicContentSize.width - 0.5,
                "at \(width) pt the question is not truncated")
            // The title shows at least one character before its "…" ("Fix…"), never a bare "…".
            let oneAndEllipsis = NSAttributedString(
                string: "F…", attributes: [.font: try XCTUnwrap(row.titleLabel.font)]).size().width
            XCTAssertGreaterThan(row.titleLabel.alignmentRect(forFrame: row.titleLabel.frame).width,
                                 oneAndEllipsis, "at \(width) pt the title keeps a character")
            // The row fits the list's width: nothing runs past it.
            XCTAssertLessThanOrEqual(row.frame.width, list.scroll.contentView.bounds.width + 0.5, "at \(width) pt")
            // At 360 pt ⏎ goes first; at 420 it shows and the title keeps about four characters.
            XCTAssertEqual(offer.keysHint.isHidden, width == 360, "⏎ at \(width) pt")
            if width == 420 {
                XCTAssertGreaterThanOrEqual(row.titleLabel.frame.width, QuickPanelRowView.titleFour - 0.5)
            } else {
                // Made wider, the offer opens again and ⏎ comes back. Reduce motion: the new
                // size at once, not sprung (slice 6).
                c.reduceMotion = { true }
                c.apply(.place(frame: NSRect(x: offscreen, y: offscreen, width: 420, height: 520), side: 1, hop: false))
                layout(c)
                layout(c)
                XCTAssertFalse(offer.keysHint.isHidden, "⏎ back at 420 pt")
            }
            c.apply(.close(cause: 0))
        }
    }

    // MARK: Dictations (slice 4)

    private var dictationsModel: [UInt8] {
        Array(try! Data(contentsOf: Self.modelFolder.appendingPathComponent("v1-dictations.json")))
    }

    /// Dictations' golden model with `edit` applied to its JSON object.
    private func dictations(_ edit: (NSMutableDictionary) -> Void) -> [UInt8] {
        let object = try! JSONSerialization.jsonObject(
            with: Data(dictationsModel), options: [.mutableContainers]) as! NSMutableDictionary
        edit(object)
        return Array(try! JSONSerialization.data(withJSONObject: object))
    }

    private func click(
        _ view: NSView, _ count: Int, _ type: NSEvent.EventType = .leftMouseDown, at point: NSPoint = .zero
    ) throws -> NSEvent {
        try XCTUnwrap(NSEvent.mouseEvent(
            with: type, location: point, modifierFlags: [], timestamp: 0,
            windowNumber: view.window?.windowNumber ?? 0, context: nil, eventNumber: 0,
            clickCount: count, pressure: 1))
    }

    /// The view a click at the centre of `view` reaches inside `row`, as AppKit finds it.
    private func hit(_ row: NSView, at view: NSView) -> NSView? {
        let centre = row.convert(NSPoint(x: view.bounds.midX, y: view.bounds.midY), from: view)
        return row.hitTest(row.convert(centre, to: row.superview))
    }

    /// AC-3, AC-7 (Dictations part): the golden model Rust writes for Dictations decodes, with
    /// the dictation rows' kind, icon, time, warning and Retry as written.
    func testDecodesTheDictationsGolden() throws {
        let model = try PanelModel.decode(dictationsModel)
        XCTAssertEqual(model.tab, 2)
        XCTAssertEqual(model.rows.map(\.id), ["dictation:41", "dictation:40", "dictation:39"])
        XCTAssertEqual(model.rows.map(\.kind), Array(repeating: "dictation", count: 3))
        XCTAssertEqual(model.rows.map(\.icon), Array(repeating: "dictation", count: 3))
        XCTAssertEqual(model.rows.map(\.note), ["09:42", "09:15", "08:58"])
        XCTAssertEqual(model.rows.map(\.warn), [false, false, true])
        XCTAssertEqual(model.rows.map(\.actions), [[], [], ["retry"]])
        XCTAssertEqual(model.selected, "dictation:41")
        XCTAssertEqual(model.empty, "No dictations yet")
        XCTAssertEqual(model.info, "Copied")
        XCTAssertNil(model.more)
        XCTAssertNil(model.doneLine)
        XCTAssertNil(model.offer)
    }

    /// AC-7 (Dictations part: "a dictation's line is cut to one line"), AC-11: each dictation is
    /// one 28 pt line, its whole text cut at the tail, a line break included; its time on the right
    /// in the secondary colour; a failed one's words in the warning orange, with Retry (the main
    /// button) and no done circle.
    func testADictationIsOneLine() throws {
        let (c, list) = try todoPanel(dictations {
            (($0["rows"] as? NSArray)?[1] as? NSMutableDictionary)?["title"] = "Buy milk\nand bread"
        })
        layout(c)
        XCTAssertEqual(list.rows.map { $0.accessibilityIdentifier() },
                       ["row:dictation:41", "row:dictation:40", "row:dictation:39"])
        XCTAssertEqual(list.rows.map(\.rowHeight), Array(repeating: Tokens.Size.rowHeight, count: 3))
        XCTAssertEqual(list.rows.map(\.frame.height), Array(repeating: Tokens.Size.rowHeight, count: 3))
        XCTAssertEqual(list.rows.map(\.iconName), Array(repeating: "dictation", count: 3))
        XCTAssertEqual(list.rows.map { $0.doneCircle == nil }, [true, true, true])
        let long = try XCTUnwrap(list.row("dictation:41"))
        XCTAssertEqual(long.titleLabel.maximumNumberOfLines, 1)
        XCTAssertEqual(long.titleLabel.lineBreakMode, .byTruncatingTail)
        XCTAssertLessThan(long.titleLabel.frame.width, long.titleLabel.intrinsicContentSize.width,
                          "the long dictation is cut")
        XCTAssertLessThanOrEqual(long.titleLabel.frame.height, Tokens.Size.rowHeight)
        XCTAssertEqual(list.row("dictation:40")?.titleLabel.stringValue, "Buy milk and bread")
        XCTAssertEqual(list.rows.map(\.noteLabel.stringValue), ["09:42", "09:15", "08:58"])
        XCTAssertEqual(list.rows.map(\.noteLabel.textColor), Array(repeating: Tokens.Color.labelSecondary, count: 3))
        XCTAssertEqual(list.rows.map(\.titleLabel.textColor),
                       [Tokens.Color.label, Tokens.Color.label, Tokens.Color.orangeText])
        XCTAssertEqual(list.rows.map { $0.buttons.keys.sorted() }, [[], [], ["retry"]])
        let retry = try XCTUnwrap(list.row("dictation:39")?.buttons["retry"])
        XCTAssertEqual(retry.title, "Retry")
        XCTAssertEqual(retry.accessibilityIdentifier(), "retry:dictation:39")
        XCTAssertEqual(retry.layer?.backgroundColor, Tokens.Color.accentStrong.cgColor)
        XCTAssertEqual(c.panel?.panelView.infoLabel.stringValue, "Copied")
        c.apply(.close(cause: 0))
    }

    /// R-12, AC-7 (Dictations part; review of PR 1143): VoiceOver can copy a dictation as a click
    /// does: its row's press, or its Copy action, sends `copy`. A To do row's press does nothing.
    func testADictationIsCopiedByItsAccessibilityPress() throws {
        let (c, list) = try todoPanel(dictationsModel)
        let row = try XCTUnwrap(list.row("dictation:41"))
        XCTAssertTrue(row.accessibilityPerformPress())
        XCTAssertEqual(intents, [intent("dictation:41", "copy")])
        let copy = try XCTUnwrap(row.accessibilityCustomActions()?.first)
        XCTAssertEqual(copy.name, "Copy")
        XCTAssertTrue(copy.handler?() ?? false)
        XCTAssertEqual(intents, [intent("dictation:41", "copy"), intent("dictation:41", "copy")])
        c.apply(.close(cause: 0))
        events = []

        let (todoC, todoList) = try todoPanel()
        let task = try XCTUnwrap(todoList.row("task:12"))
        XCTAssertFalse(task.accessibilityPerformPress())
        XCTAssertTrue(task.accessibilityCustomActions()?.isEmpty ?? true)
        XCTAssertEqual(intents, [])
        todoC.apply(.close(cause: 0))
    }

    /// R-12, AC-7 (Dictations part): a click on a dictation's body, its words or its icon, sends
    /// `copy` at the mouse-down of the first click, before any second click could come; the
    /// second click of a double-click sends `history` as well. A failed one's body still sends
    /// `copy` (Rust only selects it). A To do row's body sends nothing.
    func testABodyClickCopiesAtOnceAndADoubleClickOpensHistory() throws {
        let (c, list) = try todoPanel(dictationsModel)
        let row = try XCTUnwrap(list.row("dictation:41"))
        XCTAssertTrue(hit(row, at: row.titleLabel) === row)
        XCTAssertTrue(row.acceptsFirstMouse(for: nil))
        try XCTUnwrap(hit(row, at: row.titleLabel)).mouseDown(with: try click(row, 1))
        XCTAssertEqual(intents, [intent("dictation:41", "copy")])
        row.mouseDown(with: try click(row, 2))
        XCTAssertEqual(intents, [intent("dictation:41", "copy"), intent("dictation:41", "history")])
        events = []
        let failed = try XCTUnwrap(list.row("dictation:39"))
        failed.mouseDown(with: try click(failed, 1))
        XCTAssertEqual(intents, [intent("dictation:39", "copy")])
        // Swift decides nothing: the selection is Rust's, so a click draws nothing new.
        XCTAssertEqual(list.rows.map { $0.layer?.backgroundColor == Tokens.Color.accentSelected.cgColor },
                       [true, false, false])
        c.apply(.close(cause: 0))

        let (todoC, todoList) = try todoPanel()
        let task = try XCTUnwrap(todoList.row("task:12"))
        XCTAssertFalse(hit(task, at: task.titleLabel) === task)
        task.mouseDown(with: try click(task, 1))
        task.mouseDown(with: try click(task, 2))
        XCTAssertEqual(intents, [])
        todoC.apply(.close(cause: 0))
    }

    /// To do with two to-dos put off, the choices of one open and its field (`v1-todo-put-off.json`),
    /// with `edit` applied.
    private func putOff(_ edit: (NSMutableDictionary) -> Void = { _ in }) -> [UInt8] {
        let object = try! JSONSerialization.jsonObject(
            with: Data(contentsOf: Self.modelFolder.appendingPathComponent("v1-todo-put-off.json")),
            options: [.mutableContainers]) as! NSMutableDictionary
        edit(object)
        return Array(try! JSONSerialization.data(withJSONObject: object))
    }

    /// Specs/1291-alerts AC-15 (R-30, R-31): the put-off rows lie under a thin line, quieter, each
    /// with when it returns at its end; with nothing above them there is no line. A click on such a
    /// row, or VoiceOver's press, asks for its choices, and its circle still ticks it.
    func testPutOffRowsLieBelowTheLine() throws {
        let rest = putOff { $0["remind"] = NSNull(); $0["pick"] = NSNull(); $0["selected"] = NSNull() }
        let (c, list) = try todoPanel(rest)
        let (today, bank) = (try XCTUnwrap(list.row("task:12")), try XCTUnwrap(list.row("task:21")))
        XCTAssertEqual(list.stack.arrangedSubviews.firstIndex(of: list.putOffLine), 1)
        XCTAssertTrue(list.stack.arrangedSubviews[0] === today)
        XCTAssertTrue(list.stack.arrangedSubviews[2] === bank)
        XCTAssertEqual(bank.backLabel.stringValue, "15:30")
        XCTAssertGreaterThan(bank.backLabel.frame.minX, bank.noteLabel.frame.maxX)
        XCTAssertEqual(bank.titleLabel.textColor, Tokens.Color.labelSecondary)
        XCTAssertEqual(today.titleLabel.textColor, Tokens.Color.label)
        XCTAssertTrue(today.backLabel.isHidden)
        XCTAssertEqual(bank.accessibilityLabel(), "Call the bank, comes back 15:30")

        // The choices wait for the release, on the row: one that opened on the press would take the
        // release as its own.
        let pressed = try XCTUnwrap(hit(bank, at: bank.titleLabel))
        let on = bank.convert(NSPoint(x: bank.bounds.midX, y: bank.bounds.midY), to: nil)
        pressed.mouseDown(with: try click(bank, 1, at: on))
        XCTAssertEqual(intents, [], "nothing on the press")
        pressed.mouseUp(with: try click(bank, 1, .leftMouseUp, at: NSPoint(x: on.x, y: on.y + bank.bounds.height)))
        pressed.mouseUp(with: try click(bank, 2, .leftMouseUp, at: on))
        XCTAssertEqual(intents, [], "let go off the row, or a second click")
        pressed.mouseUp(with: try click(bank, 1, .leftMouseUp, at: on))
        XCTAssertEqual(intents, [intent("task:21", "remind")])
        XCTAssertTrue(bank.accessibilityPerformPress())
        try XCTUnwrap(bank.doneCircle).performClick(nil)
        XCTAssertEqual(intents, [
            intent("task:21", "remind"), intent("task:21", "remind"), intent("task:21", "done"),
        ])

        c.apply(.update(putOff {
            $0["remind"] = NSNull()
            $0["pick"] = NSNull()
            ($0["rows"] as? NSMutableArray)?.removeObject(at: 0)
        }))
        XCTAssertNil(list.putOffLine.superview)
        c.apply(.close(cause: 0))
    }

    /// Specs/1291-alerts AC-14 (R-20, R-26): a to-do grows, as a mail row does, to show Remind me
    /// later, which asks Rust. The choices Rust sends open once at the row, after the command
    /// returns, each with its time and its digit; one picked is sent, none is `menu_closed`.
    func testRemindMeLaterShowsTheChoices() throws {
        let rest = putOff { $0["remind"] = NSNull(); $0["pick"] = NSNull(); $0["selected"] = "task:12" }
        let (c, list) = try todoPanel(rest)
        clock.advance(1)
        let today = try XCTUnwrap(list.row("task:12"))
        XCTAssertTrue(today.grown)
        let button = try XCTUnwrap(today.buttons["remind"])
        XCTAssertEqual(button.title, "Remind me later")
        button.performClick(nil)
        XCTAssertEqual(intents, [intent("task:12", "remind")])
        XCTAssertTrue(menus.isEmpty, "the choices are Rust's to send")

        let titles = [
            "In 30 minutes · 11:00", "In 1 hour · 11:30", "In 3 hours · 13:30", "Tomorrow · Fri 18, 09:00",
            "Monday · Mon 21, 09:00", "Pick a day and time",
        ]
        events = []
        let shown = putOff {
            $0["pick"] = NSNull()
            $0["selected"] = "task:12"
            ($0["remind"] as? NSMutableDictionary)?.addEntries(from: ["row_id": "task:12", "bring_back": false])
        }
        c.apply(.update(shown))
        XCTAssertTrue(menus.isEmpty, "not inside Rust's command")
        menuChoice = 1
        clock.advance(0)
        c.apply(.update(shown))
        clock.advance(1)
        XCTAssertEqual(menus.count, 1, "the same choices do not open twice")
        XCTAssertTrue(menus[0].anchor === button)
        XCTAssertEqual(menus[0].menu.items.map(\.title), titles)
        XCTAssertEqual(menus[0].menu.items.map(\.keyEquivalent), ["1", "2", "3", "4", "5", "6"])
        XCTAssertTrue(menus[0].menu.items.allSatisfy { $0.keyEquivalentModifierMask.isEmpty })
        XCTAssertEqual(intents, [intent("task:12", "remind:2")])

        c.apply(.update(rest))
        events = []
        menuChoice = nil
        c.apply(.update(putOff { $0["pick"] = NSNull() }))
        clock.advance(0)
        XCTAssertEqual(menus[1].menu.items.map(\.title), ["Bring back now"] + titles)
        XCTAssertTrue(menus[1].anchor === list.row("task:21"))
        XCTAssertEqual(intents, [intent("task:21", "menu_closed")])
        c.apply(.close(cause: 0))
    }

    /// Specs/1291-alerts AC-13 (R-21): while the box asks for a day and time a calendar button
    /// shows before the microphone, the text keeps clear of both, and a day of the calendar is
    /// sent as that day; otherwise there is no such button.
    func testTheCalendarSendsItsDay() throws {
        let (c, _) = try todoPanel(putOff { $0["remind"] = NSNull() })
        let view = try XCTUnwrap(c.panel?.panelView)
        XCTAssertFalse(view.askCalendar.isHidden)
        XCTAssertLessThanOrEqual(view.askCalendar.frame.maxX, view.askMicrophone.frame.minX + 0.5)
        let cell = try XCTUnwrap(view.askField.cell as? QuickPanelAskCell)
        let text = view.askField.convert(cell.drawingRect(forBounds: view.askField.bounds), to: view)
        XCTAssertLessThanOrEqual(text.maxX, view.askCalendar.frame.minX + 0.5)

        view.askCalendar.performClick(nil)
        XCTAssertEqual(menus.count, 1)
        XCTAssertEqual(intents, [], "opening it picks nothing")
        view.calendar.dateValue = try XCTUnwrap(Calendar.current.date(byAdding: .day, value: 40, to: Date()))
        let day = Calendar(identifier: .gregorian)
            .dateComponents(in: .current, from: view.calendar.dateValue)
        // The click on the day may end the field before the day is sent: it is still that row's.
        c.apply(.update(putOff { $0["remind"] = NSNull(); $0["pick"] = NSNull() }))
        view.calendar.sendAction(view.calendar.action, to: view.calendar.target)
        XCTAssertEqual(intents, [intent("task:21", String(
            format: "day:%04d-%02d-%02d", try XCTUnwrap(day.year), try XCTUnwrap(day.month), try XCTUnwrap(day.day)))])
        c.apply(.update(todoModel))
        XCTAssertTrue(view.askCalendar.isHidden)
        c.apply(.close(cause: 0))
    }

    /// R-12, spec 391 R-21, AC-7 (Dictations part): a failed dictation's Retry reaches the click
    /// itself, not the row's body, and sends exactly `retry`.
    func testRetrySendsRetry() throws {
        let (c, list) = try todoPanel(dictationsModel)
        let failed = try XCTUnwrap(list.row("dictation:39"))
        let retry = try XCTUnwrap(failed.buttons["retry"])
        XCTAssertTrue(hit(failed, at: retry) === retry)
        XCTAssertTrue(retry.acceptsFirstMouse(for: nil))
        retry.performClick(nil)
        XCTAssertEqual(intents, [intent("dictation:39", "retry")])
        c.apply(.close(cause: 0))
    }
}

// MARK: Slice 5: Chat and the ask box

extension QuickPanelTests {
    private func golden(_ name: String) -> [UInt8] {
        Array(try! Data(contentsOf: Self.modelFolder.appendingPathComponent(name)))
    }

    /// Chat's golden model (`v1-chat.json`, or `name`) with `edit` applied to its JSON object.
    private func chat(_ name: String = "v1-chat.json", _ edit: (NSMutableDictionary) -> Void = { _ in }) -> [UInt8] {
        let object = try! JSONSerialization.jsonObject(
            with: Data(golden(name)), options: [.mutableContainers]) as! NSMutableDictionary
        edit(object)
        return Array(try! JSONSerialization.data(withJSONObject: object))
    }

    /// The turns of an edited chat model.
    private func turns(_ object: NSMutableDictionary) -> NSMutableArray {
        (object["chat"] as! NSMutableDictionary)["turns"] as! NSMutableArray
    }

    private func turn(_ id: String, _ state: String, question: String = "What next?", answer: Any = NSNull(),
                      links: [[String: Int]] = [], plain: Bool = false) -> NSDictionary {
        ["id": id, "question": question, "answer": answer, "state": state, "links": links, "plain": plain]
    }

    /// A mouse-down on `block` at `point` (its own coordinates), as AppKit delivers it.
    /// A click on `block`: down at `point`, up at `release` (`point` unless given), as AppKit
    /// sends a press's mouse-up to the view that took its mouse-down.
    private func press(
        _ block: QuickPanelTextBlock, at point: NSPoint, count: Int = 1, release: NSPoint? = nil
    ) throws {
        func mouse(_ type: NSEvent.EventType, _ at: NSPoint) throws -> NSEvent {
            try XCTUnwrap(NSEvent.mouseEvent(
                with: type, location: block.convert(at, to: nil), modifierFlags: [], timestamp: 0,
                windowNumber: block.window?.windowNumber ?? 0, context: nil, eventNumber: 0,
                clickCount: count, pressure: 1))
        }
        let superview = try XCTUnwrap(block.superview)
        XCTAssertTrue(block.hitTest(superview.convert(point, from: block)) === block, "the click reaches the text")
        block.mouseDown(with: try mouse(.leftMouseDown, point))
        block.mouseUp(with: try mouse(.leftMouseUp, release ?? point))
    }

    private func centre(_ rect: NSRect) -> NSPoint { NSPoint(x: rect.midX, y: rect.midY) }

    /// AC-3 (slice 5): Chat's golden models, as Rust writes them, decode; each key of `chat`, a
    /// turn, a link and the grown `ask` refused when renamed, dropped, of the wrong type, joined by
    /// an unknown one, or with a state or phase outside the list.
    func testDecodesTheChatGoldens() throws {
        let model = try PanelModel.decode(golden("v1-chat.json"))
        let thread = try XCTUnwrap(model.chat)
        XCTAssertEqual(model.tab, 1)
        XCTAssertEqual(model.empty, "No chats yet")
        XCTAssertEqual(model.info, "Copied")
        XCTAssertEqual(model.ask.text, "And on Friday?")
        XCTAssertEqual(model.ask.caret, 14)
        XCTAssertEqual(thread.turns.map(\.id), ["turn:31", "turn:32"])
        XCTAssertEqual(thread.turns.map(\.state), ["done", "failed"])
        XCTAssertEqual(thread.turns.map(\.plain), [false, false])
        XCTAssertEqual(thread.turns[1].answer, "Couldn't reach the model")
        let answer = try XCTUnwrap(thread.turns[0].answer) as NSString
        XCTAssertEqual(thread.turns[0].links.map { answer.substring(with: NSRange(location: $0.start, length: $0.len)) },
                       ["https://example.com/agenda"])
        XCTAssertEqual(thread.turns[1].links, [])
        XCTAssertTrue(thread.thread)
        XCTAssertFalse(thread.fresh)
        let emptyModel = try PanelModel.decode(golden("v1-chat-empty.json"))
        let empty = try XCTUnwrap(emptyModel.chat)
        XCTAssertEqual(empty.turns, [])
        XCTAssertFalse(empty.thread)
        XCTAssertEqual(emptyModel.empty, "No chats yet")
        let streamingModel = try PanelModel.decode(golden("v1-chat-streaming.json"))
        let streaming = try XCTUnwrap(streamingModel.chat)
        XCTAssertEqual(streaming.turns.map(\.id), ["turn:31", "turn:32", "turn:pending"])
        XCTAssertEqual(streaming.turns.last?.state, "streaming")
        XCTAssertEqual(streaming.turns.last?.answer, "On Friday you have")
        XCTAssertEqual(streamingModel.ask.phase, "writing")
        XCTAssertEqual(streamingModel.ask.line, "Writing…")

        // Each mutation is made on the file's own text, so it hits a key that is there.
        let text = String(decoding: golden("v1-chat-streaming.json"), as: UTF8.self)
        XCTAssertNoThrow(try PanelModel.decode(Array(text.utf8)))
        for (from, to) in [
            ("\"chat\": {", "\"thread_view\": {"), ("\"turns\":", "\"items\":"), ("\"fresh\": false", "\"fresh\": 0"),
            ("\"fresh\": false,", ""), ("\"thread\": true", "\"has_thread\": true"),
            ("\"question\": \"What's", "\"ask\": \"What's"), ("\"state\": \"done\"", "\"state\": \"finished\""),
            ("\"state\": \"streaming\"", "\"state\": \"asking\""), ("\"plain\": false", "\"mail\": false"),
            ("\"answer\": \"On Friday", "\"reply\": \"On Friday"), ("\"answer\": \"On Friday you have\",", ""),
            ("\"links\": []", "\"links\": null"),
            ("\"start\": 66", "\"from\": 66"), ("\"len\": 26", "\"length\": 26"),
            ("\"len\": 26", "\"len\": 26, \"href\": \"x\""), ("\"id\": \"turn:31\"", "\"id\": 31"),
            ("\"caret\": 0", "\"cursor\": 0"), ("\"caret\": 0,", ""), ("\"phase\": \"writing\"", "\"phase\": \"busy\""),
            ("\"line\": \"Writing…\"", "\"status\": \"Writing…\""), ("\"line\": \"Writing…\"", "\"line\": null"),
        ] {
            let changed = text.replacingOccurrences(of: from, with: to)
            XCTAssertNotEqual(changed, text, from)
            XCTAssertThrowsError(try PanelModel.decode(Array(changed.utf8)), "\(from) -> \(to)")
        }
        // The key itself is required: a model without `chat` is refused, as one without `ask` is.
        let noChat = String(decoding: golden("v1-dictations.json"), as: UTF8.self)
            .replacingOccurrences(of: "\"chat\": null,", with: "")
        XCTAssertNotEqual(noChat, String(decoding: golden("v1-dictations.json"), as: UTF8.self))
        XCTAssertThrowsError(try PanelModel.decode(Array(noChat.utf8)))
    }

    /// A mail thread's turn (spec 381 R-27), which no golden file holds: plain text, no links.
    private func mailTurn(_ object: NSMutableDictionary) {
        turns(object).add(turn(
            "turn:8", "done", question: "Summarise the thread with Sam",
            answer: "Sam asks to move lunch to Thursday at 13:00, see https://mail.example.com/t/1 for the thread.",
            plain: true))
    }

    /// 5.7, AC-7 (Chat): the thread drawn as the web sheet's Chat tab: each turn's question in
    /// semibold, then its answer, with Rust's links drawn as links and a mail turn's as plain
    /// text; "Older chats in HyperMe" and New under the turns; the rows and the empty line gone.
    /// The accessibility ids the rig reads: `turn:<id>` (the answer), `turn:<id>:question`,
    /// `chat:new`, `chat:older`.
    func testTheChatTurnsAreDrawn() throws {
        let (c, list) = try todoPanel(chat { self.mailTurn($0) })
        let view = try XCTUnwrap(c.panel?.panelView)
        let chatView = view.chatView
        XCTAssertFalse(chatView.isHidden)
        XCTAssertTrue(list.isHidden)
        XCTAssertTrue(view.emptyLabel.isHidden)
        XCTAssertEqual(chatView.turns.map(\.turn.id), ["turn:31", "turn:32", "turn:8"])
        let first = try XCTUnwrap(chatView.turn("turn:31"))
        XCTAssertEqual(first.question.accessibilityIdentifier(), "turn:31:question")
        XCTAssertEqual(first.answer.accessibilityIdentifier(), "turn:31")
        XCTAssertEqual(first.question.text, "What's on tomorrow?")
        XCTAssertEqual(first.answer.text, "Standup at 09:30 and the design review at 14:00. The agenda is at https://example.com/agenda.")
        XCTAssertEqual(first.answer.accessibilityLabel(), first.answer.text)
        XCTAssertEqual(first.answer.textColor, Tokens.Color.label)
        XCTAssertEqual(first.answer.links.map(\.n), [0])
        XCTAssertEqual(first.answer.links.map(\.range), [NSRange(location: 66, length: 26)])
        // A long answer wraps at the panel's width: more than one line, inside the list.
        XCTAssertGreaterThan(first.answer.frame.height, first.question.frame.height * 1.5)
        XCTAssertLessThanOrEqual(first.answer.frame.width, chatView.frame.width)
        XCTAssertGreaterThan(first.answer.frame.width, chatView.frame.width - 3 * Tokens.Space.n2)
        // A failed turn's message in the warning colour.
        let failed = try XCTUnwrap(chatView.turn("turn:32"))
        XCTAssertEqual(failed.answer.text, "Couldn't reach the model")
        XCTAssertEqual(failed.answer.textColor, Tokens.Color.orangeText)
        XCTAssertEqual(failed.answer.accessibilityIdentifier(), "turn:32")
        // A mail thread's turn shows its address as plain text, never a live link.
        let mail = try XCTUnwrap(chatView.turn("turn:8"))
        XCTAssertTrue(mail.answer.text.contains("https://mail.example.com/t/1"))
        XCTAssertTrue(mail.answer.links.isEmpty)
        // Older chats and New, under the turns.
        XCTAssertEqual(chatView.olderButton.accessibilityIdentifier(), "chat:older")
        XCTAssertEqual(chatView.newButton.accessibilityIdentifier(), "chat:new")
        XCTAssertEqual(chatView.olderButton.title, "Older chats in HyperMe")
        XCTAssertEqual(chatView.newButton.title, "New")
        XCTAssertFalse(chatView.olderButton.isHidden)
        XCTAssertFalse(chatView.newButton.isHidden)
        XCTAssertEqual(chatView.stack.arrangedSubviews.last, chatView.linksLine)
        // No selection or editing in the turns: a text block is not a text view.
        XCTAssertFalse(first.answer.acceptsFirstResponder)
        // Rust's text and caret in the box, without the cursor.
        XCTAssertEqual(view.askField.stringValue, "And on Friday?")

        // Back on To do: the rows again, Chat gone.
        c.apply(.update(todoModel))
        layout(c)
        XCTAssertTrue(chatView.isHidden)
        XCTAssertFalse(list.isHidden)
        c.apply(.close(cause: 0))
    }

    /// 5.7 (spec 391 R-20): "Thinking…" in the secondary colour until the first words; the words
    /// as they come; a failed turn's message in the warning colour; New hidden while an answer
    /// runs.
    func testThinkingStreamingAndFailedTurns() throws {
        let (c, _) = try todoPanel(chat { self.turns($0).add(self.turn("turn:pending", "thinking", question: "And now?")) })
        let chatView = try XCTUnwrap(c.panel?.panelView.chatView)
        let pending = try XCTUnwrap(chatView.turn("turn:pending"))
        XCTAssertEqual(pending.answer.text, "Thinking…")
        XCTAssertEqual(pending.answer.textColor, Tokens.Color.labelSecondary)
        XCTAssertTrue(chatView.newButton.isHidden, "no New while a question runs")
        XCTAssertFalse(chatView.olderButton.isHidden)
        c.apply(.update(golden("v1-chat-streaming.json")))
        layout(c)
        XCTAssertTrue(chatView.turn("turn:pending") === pending, "the same turn, drawn again")
        XCTAssertEqual(pending.answer.text, "On Friday you have")
        XCTAssertEqual(pending.answer.textColor, Tokens.Color.label)
        XCTAssertTrue(chatView.newButton.isHidden)
        c.apply(.update(chat { self.turns($0).add(self.turn("turn:9", "failed", question: "And now?", answer: "The model did not answer.")) }))
        layout(c)
        let failed = try XCTUnwrap(chatView.turn("turn:9"))
        XCTAssertEqual(failed.answer.text, "The model did not answer.")
        XCTAssertEqual(failed.answer.textColor, Tokens.Color.orangeText)
        XCTAssertFalse(chatView.newButton.isHidden)
        c.apply(.close(cause: 0))
    }

    /// 5.7 (spec 391 R-22): "No chats yet" with no thread and no question; after New, no turn and
    /// no New until the next question, "Older chats in HyperMe" still there.
    func testAnEmptyChatAndNew() throws {
        let (c, _) = try todoPanel(golden("v1-chat-empty.json"))
        let view = try XCTUnwrap(c.panel?.panelView)
        XCTAssertFalse(view.emptyLabel.isHidden)
        XCTAssertEqual(view.emptyLabel.stringValue, "No chats yet")
        XCTAssertTrue(view.chatView.isHidden)
        XCTAssertTrue(view.rowList.isHidden)
        // A first question with no thread yet: its turn, no links line.
        c.apply(.update(chat("v1-chat-empty.json") { self.turns($0).add(self.turn("turn:pending", "thinking")) }))
        layout(c)
        XCTAssertTrue(view.emptyLabel.isHidden)
        XCTAssertFalse(view.chatView.isHidden)
        XCTAssertEqual(view.chatView.turns.map(\.turn.id), ["turn:pending"])
        XCTAssertFalse(view.chatView.stack.arrangedSubviews.contains(view.chatView.linksLine))
        // After New, as Rust sends it: the kept turns already left out, only "Older chats".
        let fresh: ([NSDictionary]) -> [UInt8] = { turns in
            self.chat {
                let chat = $0["chat"] as! NSMutableDictionary
                chat["fresh"] = true
                chat["turns"] = NSMutableArray(array: turns)
            }
        }
        c.apply(.update(fresh([])))
        layout(c)
        XCTAssertTrue(view.emptyLabel.isHidden)
        XCTAssertFalse(view.chatView.isHidden)
        XCTAssertTrue(view.chatView.turns.isEmpty)
        XCTAssertFalse(view.chatView.olderButton.isHidden)
        XCTAssertTrue(view.chatView.newButton.isHidden)
        // Then a question: Rust still says `fresh` and sends the pending turn, which is drawn
        // (review of PR 1160: Swift drew nothing until the answer was done). Rust owns the filter.
        c.apply(.update(fresh([turn("turn:pending", "thinking", question: "And on Friday?")])))
        layout(c)
        XCTAssertEqual(view.chatView.turns.map(\.turn.id), ["turn:pending"])
        XCTAssertEqual(view.chatView.turn("turn:pending")?.answer.text, "Thinking…")
        XCTAssertTrue(view.emptyLabel.isHidden)
        XCTAssertTrue(view.chatView.newButton.isHidden)
        c.apply(.close(cause: 0))
    }

    /// Design pass on the Chat images (CI 50664772679), in points: "Older chats" and New sit 12 pt
    /// under the last turn's line (the web's `.chat-links` margin); the first question starts
    /// where "No chats yet" does; the red line's text starts on the turns' text edge and Retry
    /// ends where New ends, as on To do.
    func testChatLinesUpWithTheOtherTabs() throws {
        let (c, _) = try todoPanel(chat {
            $0["note"] = "The question could not be sent."
            $0["retry"] = true
        })
        layout(c)
        let view = try XCTUnwrap(c.panel?.panelView)
        let chatView = view.chatView
        // In the panel's own points, from its top-left, by each view's alignment rect.
        let box = { (v: NSView) -> NSRect in
            let r = v.superview!.convert(v.alignmentRect(forFrame: v.frame), to: view)
            return NSRect(x: r.minX, y: view.bounds.height - r.maxY, width: r.width, height: r.height)
        }
        let last = try XCTUnwrap(chatView.turns.last)
        XCTAssertEqual(box(chatView.newButton).minY - box(last).maxY, Tokens.Space.n3, accuracy: 0.5,
                       "New 12 pt under the last turn's line")
        XCTAssertEqual(box(chatView.olderButton).minY - box(last).maxY, Tokens.Space.n3, accuracy: 0.5)
        let question = try XCTUnwrap(chatView.turns.first?.question)
        let textEdge = box(question).minX
        XCTAssertEqual(textEdge, Tokens.Space.n3 + Tokens.Space.n2, accuracy: 0.5)
        XCTAssertEqual(box(view.noteLabel).minX, textEdge, accuracy: 2.5, "the red text on the turns' edge")
        XCTAssertEqual(box(view.retryButton).maxX, box(chatView.newButton).maxX, accuracy: 0.5,
                       "Retry ends where New ends")
        let firstQuestion = box(question).minY
        c.apply(.update(golden("v1-chat-empty.json")))
        layout(c)
        XCTAssertEqual(firstQuestion, box(view.emptyLabel).minY, accuracy: 2,
                       "the first question where No chats yet is")
        c.apply(.close(cause: 0))
    }

    /// Review of PR 1160: text outside the basic plane. The link's range is UTF-16 (the emoji is
    /// two units): a click on it opens it; a click on the "x" after it, or on the emoji, copies.
    func testTheLinkHitTestCountsUTF16() throws {
        let words = "😀 é https://a.b/ñ x"
        XCTAssertEqual((words as NSString).substring(with: NSRange(location: 5, length: 13)), "https://a.b/ñ")
        let (c, _) = try todoPanel(chat {
            self.turns($0).add(self.turn("turn:9", "done", answer: words, links: [["start": 5, "len": 13]]))
        })
        let answer = try XCTUnwrap(c.panel?.panelView.chatView.turn("turn:9")?.answer)
        for at in [5, 10, 17] {
            try press(answer, at: centre(answer.rect(of: NSRange(location: at, length: 1))))
        }
        XCTAssertEqual(intents, Array(repeating: intent("turn:9/link:0", "open"), count: 3))
        events = []
        try press(answer, at: centre(answer.rect(of: NSRange(location: 19, length: 1))))
        try press(answer, at: centre(answer.rect(of: NSRange(location: 0, length: 2))))
        XCTAssertEqual(intents, [intent("turn:9", "copy"), intent("turn:9", "copy")])
        c.apply(.close(cause: 0))
    }

    /// 5.7 (owner, 20 December 2026), AC-10: a click on a link sends `open` with the link's
    /// number in Rust's ranges and copies nothing; anywhere else on a finished answer, `copy`; a
    /// question, "Thinking…", a streaming or failed answer, a mail turn's address (plain text,
    /// so a copy) and the second click of a double-click send nothing more.
    func testAClickOnALinkOpensItAndElsewhereOnAFinishedAnswerCopies() throws {
        let (c, _) = try todoPanel(chat { self.mailTurn($0) })
        let chatView = try XCTUnwrap(c.panel?.panelView.chatView)
        let first = try XCTUnwrap(chatView.turn("turn:31"))
        try press(first.answer, at: centre(first.answer.rect(of: NSRange(location: 66 + 5, length: 1))))
        XCTAssertEqual(intents, [intent("turn:31/link:0", "open")])
        events = []
        try press(first.answer, at: centre(first.answer.rect(of: NSRange(location: 2, length: 1))))
        XCTAssertEqual(intents, [intent("turn:31", "copy")])
        events = []
        try press(first.answer, at: centre(first.answer.rect(of: NSRange(location: 2, length: 1))), count: 2)
        try press(first.question, at: centre(first.question.rect(of: NSRange(location: 2, length: 1))))
        let failed = try XCTUnwrap(chatView.turn("turn:32"))
        try press(failed.answer, at: centre(failed.answer.rect(of: NSRange(location: 2, length: 1))))
        XCTAssertEqual(intents, [])
        let mail = try XCTUnwrap(chatView.turn("turn:8"))
        let at = (mail.answer.text as NSString).range(of: "https://").location
        try press(mail.answer, at: centre(mail.answer.rect(of: NSRange(location: at + 3, length: 1))))
        XCTAssertEqual(intents, [intent("turn:8", "copy")])
        events = []
        // The link's number is its place in `links`: the second of two is `link:1`.
        c.apply(.update(chat {
            self.turns($0).add(self.turn("turn:9", "done", answer: "See https://a.example/x and https://b.example/y",
                                         links: [["start": 4, "len": 19], ["start": 28, "len": 19]]))
        }))
        layout(c)
        let two = try XCTUnwrap(chatView.turn("turn:9"))
        try press(two.answer, at: centre(two.answer.rect(of: NSRange(location: 32, length: 1))))
        XCTAssertEqual(intents, [intent("turn:9/link:1", "open")])
        events = []

        for (state, answer) in [("thinking", NSNull() as Any), ("streaming", "Revenue is" as Any), ("failed", "No answer." as Any)] {
            c.apply(.update(chat { self.turns($0).add(self.turn("turn:9", state, answer: answer)) }))
            layout(c)
            let last = try XCTUnwrap(chatView.turn("turn:9"))
            try press(last.answer, at: centre(last.answer.rect(of: NSRange(location: 1, length: 1))))
            XCTAssertEqual(intents, [], state)
        }
        // Rust sends links only on a done turn (interface.md); were a streaming turn to carry one,
        // Swift would draw it and open it all the same.
        c.apply(.update(chat {
            self.turns($0).add(self.turn("turn:9", "streaming", answer: "See https://a.example/x and",
                                         links: [["start": 4, "len": 21]]))
        }))
        layout(c)
        let streaming = try XCTUnwrap(chatView.turn("turn:9"))
        try press(streaming.answer, at: centre(streaming.answer.rect(of: NSRange(location: 10, length: 1))))
        XCTAssertEqual(intents, [intent("turn:9/link:0", "open")])
        events = []
        // Past the end of a line that ends in a link is not the link: a copy.
        c.apply(.update(chat {
            self.turns($0).add(self.turn("turn:9", "done", answer: "Open https://a.example/x", links: [["start": 5, "len": 19]]))
        }))
        layout(c)
        let ending = try XCTUnwrap(chatView.turn("turn:9"))
        let end = ending.answer.rect(of: NSRange(location: 23, length: 1))
        XCTAssertLessThan(end.maxX + 20, ending.answer.bounds.maxX)
        try press(ending.answer, at: NSPoint(x: end.maxX + 10, y: end.midY))
        XCTAssertEqual(intents, [intent("turn:9", "copy")])
        c.apply(.close(cause: 0))
    }

    /// 5.7, AC-10 (review of PR 1160): a click acts on its mouse-up, as a button does: a press on
    /// a finished answer dragged out of it before the release copies nothing, a press on a link
    /// released off that link opens nothing, and a press and release on the same link opens it.
    func testAPressDraggedOffAnAnswerOrALinkSendsNothing() throws {
        let (c, _) = try todoPanel(chat())
        let chatView = try XCTUnwrap(c.panel?.panelView.chatView)
        let first = try XCTUnwrap(chatView.turn("turn:31"))
        let text = centre(first.answer.rect(of: NSRange(location: 2, length: 1)))
        let link = centre(first.answer.rect(of: NSRange(location: 66 + 5, length: 1)))
        let outside = NSPoint(x: first.answer.bounds.midX, y: first.answer.bounds.maxY + 40)
        try press(first.answer, at: text, release: outside)
        try press(first.answer, at: link, release: outside)
        try press(first.answer, at: link, release: text)
        XCTAssertEqual(intents, [])
        try press(first.answer, at: link, release: centre(first.answer.rect(of: NSRange(location: 66 + 9, length: 1))))
        XCTAssertEqual(intents, [intent("turn:31/link:0", "open")])
        c.apply(.close(cause: 0))
    }

    /// 5.7: New and "Older chats in HyperMe" send their intents; Retry beside an ask's failure on
    /// Chat asks again (`ask` / `retry`), while To do's reads again (`note` / `retry`).
    func testNewOlderAndRetryOnChat() throws {
        let (c, _) = try todoPanel(chat { $0["note"] = "The question could not be sent."; $0["retry"] = true })
        let view = try XCTUnwrap(c.panel?.panelView)
        XCTAssertTrue(view.chatView.newButton.acceptsFirstMouse(for: nil))
        view.chatView.newButton.performClick(nil)
        view.chatView.olderButton.performClick(nil)
        XCTAssertFalse(view.retryButton.isHidden)
        view.retryButton.performClick(nil)
        XCTAssertEqual(intents, [intent("chat", "new"), intent("chat", "older"), intent("ask", "retry")])
        // The red line sits under the turns, not over them.
        let column = try XCTUnwrap(view.noteLine.superview as? NSStackView)
        XCTAssertEqual(column.arrangedSubviews.firstIndex(of: view.noteLine),
                       column.arrangedSubviews.firstIndex(of: view.chatView).map { $0 + 1 })
        events = []
        c.apply(.update(todo { $0["note"] = "Couldn't read your to-do list."; $0["retry"] = true }))
        view.retryButton.performClick(nil)
        XCTAssertEqual(intents, [intent("note", "retry")])
        c.apply(.close(cause: 0))
    }

    /// A thread long enough to scroll, its last turn in `state` with `answer`.
    private func longChat(_ state: String, _ answer: String) -> [UInt8] {
        chat {
            let turns = self.turns($0)
            for n in 0..<10 {
                turns.add(self.turn("turn:\(20 + n)", "done", question: "Question \(n)?",
                                    answer: "An answer of two lines or so, long enough to wrap at the panel's width once."))
            }
            turns.add(self.turn("turn:pending", state, answer: answer))
        }
    }

    private func y(_ chatView: QuickPanelChatView) -> CGFloat { chatView.scroll.contentView.bounds.minY }

    private func scroll(_ chatView: QuickPanelChatView, by dy: CGFloat) {
        let clip = chatView.scroll.contentView
        clip.scroll(to: NSPoint(x: 0, y: clip.bounds.minY + dy))
        chatView.scroll.reflectScrolledClipView(clip)
    }

    /// 5.7 (owner, 20 December 2026): Chat opens at its newest turn, on each opening and each
    /// switch to it; it follows an answer as it streams while at the end (a few points of slack),
    /// stops following once the user scrolled up, and keeps his place when nothing streams.
    func testChatOpensAtTheEndAndFollowsAStreamingAnswer() throws {
        let (c, _) = try todoPanel(longChat("streaming", "Revenue"))
        let chatView = try XCTUnwrap(c.panel?.panelView.chatView)
        layout(c)
        XCTAssertGreaterThan(chatView.scroll.documentView?.frame.height ?? 0, chatView.scroll.contentView.bounds.height * 2)
        XCTAssertTrue(chatView.atEnd, "a switch to Chat starts at the newest turn")
        XCTAssertGreaterThan(y(chatView), 0)
        // Streaming at the end: it follows.
        var words = "Revenue"
        for _ in 0..<4 {
            words += " is up four per cent on last week, with the new plan doing most of the work"
            c.apply(.update(longChat("streaming", words)))
            layout(c)
            XCTAssertTrue(chatView.atEnd, "it follows the answer")
        }
        // Within the slack it still follows.
        scroll(chatView, by: -(QuickPanelChatView.followSlack - 1))
        words += " and more"
        c.apply(.update(longChat("streaming", words + " and still more words to wrap onto another line")))
        layout(c)
        XCTAssertTrue(chatView.atEnd)
        // Scrolled up: it stays where he put it, through the stream and its end.
        scroll(chatView, by: -120)
        let kept = y(chatView)
        c.apply(.update(longChat("streaming", words + " and a last long sentence that wraps onto one more line here")))
        layout(c)
        XCTAssertEqual(y(chatView), kept)
        c.apply(.update(longChat("done", words + " and a last long sentence that wraps onto one more line here.")))
        layout(c)
        XCTAssertEqual(y(chatView), kept)
        XCTAssertFalse(chatView.atEnd)
        // Nothing streaming: a change keeps his place too.
        c.apply(.update(longChat("done", "Short now.")))
        layout(c)
        XCTAssertEqual(y(chatView), kept)
        // A switch to To do and back starts at the end again.
        c.apply(.update(todoModel))
        layout(c)
        c.apply(.update(longChat("done", "Short now.")))
        layout(c)
        XCTAssertTrue(chatView.atEnd)
        // So does a new opening, wherever the last one was left.
        scroll(chatView, by: -200)
        XCTAssertFalse(chatView.atEnd)
        c.apply(.close(cause: 0))
        c.apply(.open(model: longChat("done", "Short now."), frame: frame, side: 1, parented: false))
        layout(c)
        XCTAssertTrue(chatView.atEnd)
        c.apply(.close(cause: 0))
    }

    /// Review of PR 1160: a question the owner sends while scrolled up brings the list to its end,
    /// so his new question shows; while its answer streams, scrolling up still stops the follow.
    func testANewQuestionScrollsToTheEnd() throws {
        let (c, _) = try todoPanel(chat {
            let turns = self.turns($0)
            for n in 0..<10 {
                turns.add(self.turn("turn:\(20 + n)", "done", question: "Question \(n)?",
                                    answer: "An answer of two lines or so, long enough to wrap at the panel's width once."))
            }
        })
        let chatView = try XCTUnwrap(c.panel?.panelView.chatView)
        layout(c)
        scroll(chatView, by: -200)
        XCTAssertFalse(chatView.atEnd)
        c.apply(.update(longChat("thinking", "")))
        layout(c)
        XCTAssertTrue(chatView.atEnd, "his question shows")
        scroll(chatView, by: -150)
        let kept = y(chatView)
        c.apply(.update(longChat("streaming", "Revenue is up four per cent on last week, with the new plan doing the work")))
        layout(c)
        XCTAssertEqual(y(chatView), kept, "scrolled up while it streams: it stays")
        c.apply(.close(cause: 0))
    }

    /// Review of PR 1160: the box takes the cursor at Rust's caret and reports nothing on the way
    /// (AppKit selects the whole text first; reporting that moved Rust's caret to the end).
    func testTakingTheCursorKeepsRustsCaretAndReportsNothing() throws {
        let (c, _) = try todoPanel(todo {
            ($0["ask"] as! NSMutableDictionary).addEntries(from: ["text": "kept words", "caret": 2])
        })
        events = []
        c.apply(.focusBox(true))
        let editor = try XCTUnwrap(c.panel?.panelView.askField.currentEditor())
        XCTAssertEqual(editor.selectedRange, NSRange(location: 2, length: 0))
        XCTAssertFalse(events.contains { $0.kind == 3 }, "\(events)")
        // The next real move is reported from there.
        editor.selectedRange = NSRange(location: 3, length: 0)
        XCTAssertEqual(edited.map { $0["caret"] as? Int }, [3])
        c.apply(.close(cause: 0))
    }

    /// #1176, 5.5: a letter typed after ↵ before Rust's emptied box arrives stays, alone: the sent
    /// question does not come back with it, and Rust, which left out the edit made on the old
    /// text, is told the letter again on the new one. So on through a second ↵, and while a late
    /// model with the text from before ↵ (review of PR 1160) or a frame repeating the empty box
    /// (#1163) arrives.
    func testALetterTypedAfterReturnStaysAlone() throws {
        let (field, editor) = try boxOffScreen()
        let newline = #selector(NSResponder.insertNewline(_:))
        field.currentEvent = { self.returnKey() }
        type(editor, "hello")
        let hello = field.sent
        XCTAssertTrue(field.control(field, textView: editor, doCommandBy: newline))
        type(editor, "x")
        field.apply(try ask("hello", 5, 0, seen: hello))
        XCTAssertEqual(editor.string, "hellox", "a late model does not drop the x")
        reports = []
        field.apply(try ask("", 0, 1, seen: hello))
        XCTAssertEqual(editor.string, "x")
        XCTAssertEqual(editor.selectedRange(), NSRange(location: 1, length: 0))
        XCTAssertEqual(reports.last?.text, "x")
        XCTAssertEqual(reports.last?.rev, 1)
        field.apply(try ask("", 0, 1, seen: hello))
        XCTAssertEqual(editor.string, "x", "a frame from before Rust read the x")
        // Rust emptied the box again before it read the x sent again.
        type(editor, "y")
        field.apply(try ask("", 0, 2, seen: hello))
        XCTAssertEqual(editor.string, "xy")
    }

    /// #1176: dictated words that land while a letter is on its way keep both, at the caret.
    func testDictatedWordsAndALetterOnItsWayBothStay() throws {
        let (field, editor) = try boxOffScreen()
        type(editor, "Note: end")
        editor.setSelectedRange(NSRange(location: 5, length: 0))
        let seen = field.sent
        type(editor, "!")
        field.apply(try ask("Note: two words end", 15, 1, seen: seen))
        XCTAssertEqual(editor.string, "Note:! two words end")
        XCTAssertEqual(editor.selectedRange(), NSRange(location: 6, length: 0), "typing goes on after the !")
        XCTAssertEqual(reports.last?.text, "Note:! two words end")
    }

    /// #1176: a failed question's words come back with a letter on its way: both stay.
    func testAFailedQuestionsWordsAndALetterBothStay() throws {
        let (field, editor) = try boxOffScreen()
        type(editor, "hello")
        let hello = field.sent
        field.apply(try ask("", 0, 1, seen: hello))
        type(editor, "x")
        field.apply(try ask("hello", 5, 2, seen: hello))
        XCTAssertEqual(editor.string, "x hello")
        XCTAssertEqual(reports.last?.text, "x hello")
        XCTAssertEqual(reports.last?.rev, 2)
    }

    /// #1176: a model Rust made before the one the box has changes nothing: the sent question does
    /// not come back, and what is typed goes on being sent on the newer text.
    func testAModelOlderThanTheBoxsIsLeftOut() throws {
        let (field, editor) = try boxOffScreen()
        type(editor, "hello")
        let hello = field.sent
        field.apply(try ask("", 0, 1, seen: hello))
        type(editor, "x")
        field.apply(try ask("hello", 5, 0, seen: hello))
        XCTAssertEqual(editor.string, "x")
        type(editor, "y")
        XCTAssertEqual(reports.last?.text, "xy")
        XCTAssertEqual(reports.last?.rev, 1)
    }

    /// #1176: Rust's change waits for an unfinished accent, so "´" and then "e" is "é" alone.
    func testAnUnfinishedAccentIsFinishedBeforeRustsText() throws {
        let (field, editor) = try boxOffScreen()
        type(editor, "hello")
        let hello = field.sent
        editor.setMarkedText("´", selectedRange: NSRange(location: 1, length: 0), replacementRange: NSRange(location: NSNotFound, length: 0))
        XCTAssertTrue(editor.hasMarkedText())
        field.apply(try ask("", 0, 1, seen: hello))
        XCTAssertEqual(editor.string, "hello´")
        type(editor, "é")
        XCTAssertEqual(editor.string, "é")
        XCTAssertEqual(reports.last?.text, "é")
        XCTAssertEqual(reports.last?.rev, 1)
    }

    /// #1176: an accent finished by a click in the box lets Rust's text in at once, not at the next
    /// letter: AppKit reports a text change for it.
    func testAnAccentFinishedByAClickLetsRustsTextIn() throws {
        let (field, editor) = try boxOffScreen()
        type(editor, "hello")
        let hello = field.sent
        editor.setMarkedText("´", selectedRange: NSRange(location: 1, length: 0), replacementRange: NSRange(location: NSNotFound, length: 0))
        field.apply(try ask("", 0, 1, seen: hello))
        editor.unmarkText()
        editor.setSelectedRange(NSRange(location: 2, length: 0))
        RunLoop.main.run(until: Date().addingTimeInterval(0.05))
        XCTAssertEqual(editor.string, "´")
        XCTAssertEqual(reports.last?.text, "´")
        XCTAssertEqual(reports.last?.rev, 1)
    }

    /// #1176: letters typed and deleted while words land leave Rust the caret the box shows.
    func testTheCaretIsSentBackWhenOnlyItDiffers() throws {
        let (field, editor) = try boxOffScreen()
        var sent: [[Int]] = []
        type(editor, "hel")
        let seen = field.sent
        field.onEdited = { _, caret, rev, _ in sent.append([caret, rev]) }
        type(editor, "l")
        editor.deleteBackward(nil)
        field.apply(try ask("hel words", 9, 1, seen: seen))
        XCTAssertEqual(editor.string, "hel words")
        XCTAssertEqual(editor.selectedRange().location, 3)
        XCTAssertEqual(sent.last, [3, 1], "sent back on Rust's new text")
    }

    /// #1176: a new opening's box is Rust's as it is: a letter typed as the panel closed, which
    /// Rust never took, is not in it.
    func testANewOpeningDoesNotBringALostLetterBack() throws {
        let (c, field, editor) = try boxWithCursor()
        type(editor, "hello")
        let hello = field.sent
        type(editor, "x")
        c.apply(.close(cause: 1))
        c.apply(.open(model: box("", 0, 1, seen: hello), frame: frame, side: 1, parented: false))
        XCTAssertEqual(c.panel?.panelView.askField.shownText, "")
        c.apply(.close(cause: 1))
    }

    /// #1176, 5.5: letters, ↵ and dictated words in any order, with each side reading the other's
    /// messages late: once all are read both hold the same text, and each letter and word is, once,
    /// either in it or in a question that was sent. The Rust side is `AskBox`'s rules
    /// (`panel_chat.rs`: `typed`, `insert` at the caret, `clear`; a ↵ on an old `rev` sends nothing).
    func testNoWordIsLostOrDoubledWhateverArrivesLate() throws {
        var seed: UInt64 = 1176
        func random(_ n: Int) -> Int {
            seed = seed &* 6364136223846793005 &+ 1442695040888963407
            return Int(seed >> 33) % n
        }
        let marks = Array("abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789").map(String.init)
        for round in 0..<100 {
            let (field, editor) = try boxOffScreen()
            var rust = (text: "", caret: 0, rev: 0, seen: 0)
            var toRust: [() -> Void] = [], toSwift: [PanelAsk] = []
            var questions: [String] = [], used: [String] = []
            func draw() throws { toSwift.append(try ask(rust.text, rust.caret, rust.rev, seen: rust.seen)) }
            field.onEdited = { text, caret, rev, n in
                toRust.append { if rev == rust.rev { rust = (text, caret, rev, n) } }
            }
            field.currentEvent = { nil }
            field.onSubmit = { text, _, rev in
                toRust.append {
                    guard rev == rust.rev, !text.isEmpty else { return }
                    questions.append(text)
                    rust = ("", 0, rev + 1, rust.seen)
                    try? draw()
                }
            }
            func step(_ what: Int) throws {
                switch what {
                case 0, 1, 2:
                    editor.setSelectedRange(NSRange(location: random((editor.string as NSString).length + 1), length: 0))
                    used.append(marks[used.count])
                    type(editor, used.last!)
                case 3:
                    _ = field.control(field, textView: editor, doCommandBy: #selector(NSResponder.insertNewline(_:)))
                case 4:
                    used.append(marks[used.count])
                    let text = NSMutableString(string: rust.text)
                    text.insert(" \(used.last!) ", at: rust.caret)
                    rust = (text as String, rust.caret + 3, rust.rev + 1, rust.seen)
                    try draw()
                case 5: try draw()
                case 6, 7: if !toRust.isEmpty { toRust.removeFirst()() }
                default: if !toSwift.isEmpty { field.apply(toSwift.removeFirst()) }
                }
            }
            for _ in 0..<40 { try step(random(10)) }
            while !toRust.isEmpty || !toSwift.isEmpty { try step(toRust.isEmpty ? 8 : 6) }
            XCTAssertEqual(editor.string, rust.text, "round \(round)")
            XCTAssertEqual(editor.selectedRange().location, rust.caret, "round \(round): the caret")
            let all = (questions + [rust.text]).joined()
            for mark in used {
                XCTAssertEqual(all.components(separatedBy: mark).count, 2, "round \(round): '\(mark)' in \(all)")
            }
        }
    }

    /// #1176: what was typed goes on what Rust made of the same text.
    func testWhatWasTypedGoesOnRustsText() {
        // base, typed, its caret, Rust's, its caret, the result, its caret.
        let cases: [(String, String, Int, String, Int, String, Int)] = [
            ("hello", "hellox", 6, "", 0, "x", 1), // ↵, then a letter
            ("hello", "helloo", 6, "", 0, "o", 1), // the same letter as the last
            ("hello", "xhello", 1, "", 0, "x", 1), // typed at the start
            ("hello", "hell", 4, "", 0, "", 0), // a deletion inside the sent question
            ("hello", "x", 1, "", 0, "x", 1), // all of it typed over
            ("hello", "hello", 5, "", 0, "", 0), // nothing typed
            ("hel", "hell", 4, "hel words", 9, "hell words", 4), // dictated at the letter's place
            ("", "x", 1, "words", 5, "x words", 1),
            ("a b", "a bc", 4, "a words b", 7, "a words bc", 10), // after the words
            ("a b", "xa b", 1, "a words b", 7, "xa words b", 1), // before them
            ("hello", "hellox", 6, "words", 5, "x words", 1), // sent, then dictated, then read
            ("😀", "😀😁", 4, "", 0, "😁", 2), // the two share their first unit
        ]
        for (base, typed, caret, rust, rustCaret, text, at) in cases {
            var carry = AskCarry(base: base, rust: rust, caret: rustCaret)
            carry.edit(typed, caret: caret)
            let got = carry.result
            XCTAssertEqual(got.text, text, "\(base) / \(typed) / \(rust)")
            XCTAssertEqual(got.caret, at, "\(base) / \(typed) / \(rust)")
        }
    }

    /// #1163, 5.5: after ↵ the answer's frames carry Rust's cleared box again. A letter typed
    /// between them is not drawn over by the next frame, and its echo is drawn, so the box never
    /// shows nothing while Rust holds the letter. A change Rust makes on its own (a new `rev`: the
    /// clear after ↵, dictated words) is always drawn, even when it equals Rust's text before, and a
    /// ↵ that waits does not let a frame draw over a letter.
    func testAFrameRepeatingTheClearedBoxKeepsALetterTypedAfterReturn() throws {
        let (c, field, editor) = try boxWithCursor()
        let ask: (String, Int, Int) -> [UInt8] = { self.box($0, $1, $2, seen: field.sent) }
        let newline = #selector(NSResponder.insertNewline(_:))
        field.currentEvent = { self.returnKey() }
        type(editor, "hello")
        XCTAssertTrue(field.control(field, textView: editor, doCommandBy: newline))
        c.apply(.update(ask("", 0, 1)))
        XCTAssertEqual(editor.string, "", "Rust's clear after ↵ is drawn")
        type(editor, "x")
        c.apply(.update(ask("", 0, 1)))
        XCTAssertEqual(editor.string, "x", "a frame with the cleared box again does not drop the x")
        c.apply(.update(ask("x", 1, 1)))
        XCTAssertEqual(editor.string, "x")
        // A ↵ that waits (Rust clears nothing, its `rev` stays): a frame from before the next
        // letter does not draw over it.
        XCTAssertTrue(field.control(field, textView: editor, doCommandBy: newline))
        type(editor, "y")
        c.apply(.update(ask("x", 1, 1)))
        XCTAssertEqual(editor.string, "xy", "a frame from before y does not drop it")
        c.apply(.update(ask("xy", 2, 1)))
        // Rust's clear after ↵ is drawn even when the box was empty before it.
        c.apply(.update(ask("", 0, 2)))
        XCTAssertEqual(editor.string, "")
        type(editor, "q")
        XCTAssertTrue(field.control(field, textView: editor, doCommandBy: newline))
        c.apply(.update(ask("", 0, 3)))
        XCTAssertEqual(editor.string, "", "the clear after ↵ is drawn")
        // A failed question's words back (Rust), deleted by the user, then dictated again: the
        // dictation equals Rust's text before, and is drawn (review of #1175).
        c.apply(.update(ask("Hi", 2, 4)))
        XCTAssertEqual(editor.string, "Hi")
        editor.selectAll(nil)
        editor.deleteBackward(nil)
        XCTAssertEqual(editor.string, "")
        c.apply(.update(ask("Hi", 2, 5)))
        XCTAssertEqual(editor.string, "Hi", "dictated words equal to Rust's text before are drawn")
        c.apply(.close(cause: 0))
    }

    /// A key-down of Return for the box's `currentEvent`.
    private func returnKey(shift: Bool = false, repeated: Bool = false) -> NSEvent? {
        NSEvent.keyEvent(
            with: .keyDown, location: .zero, modifierFlags: shift ? [.shift] : [], timestamp: 0, windowNumber: 0,
            context: nil, characters: "\r", charactersIgnoringModifiers: "\r", isARepeat: repeated, keyCode: 36)
    }

    /// The box alone with the cursor, in a window that never shows; its edits go to `reports`.
    private func boxOffScreen() throws -> (QuickPanelAskField, NSTextView) {
        let window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 300, height: 40), styleMask: .titled, backing: .buffered, defer: true)
        window.isReleasedWhenClosed = false
        let field = QuickPanelAskField(frame: NSRect(x: 0, y: 0, width: 300, height: 30))
        field.delegate = field
        field.mayTakeCursor = { true }
        field.onEdited = { [weak self] text, _, rev, _ in self?.reports.append((text, rev)) }
        window.contentView?.addSubview(field)
        reports = []
        field.apply(try ask("", 0, 0, seen: 0))
        field.takeCursor(in: window, caret: 0)
        offScreen = window
        return (field, try XCTUnwrap(field.currentEditor() as? NSTextView))
    }

    private func ask(_ text: String, _ caret: Int, _ rev: Int, seen: Int) throws -> PanelAsk {
        try PanelModel.decode(box(text, caret, rev, seen: seen)).ask
    }

    /// A model whose box holds this, Swift's edit number `seen` the last in it.
    private func box(_ text: String, _ caret: Int, _ rev: Int, seen: Int) -> [UInt8] {
        todo {
            ($0["ask"] as! NSMutableDictionary)
                .addEntries(from: ["text": text, "caret": caret, "rev": rev, "seen": seen])
        }
    }

    private func type(_ editor: NSTextView, _ text: String) {
        editor.insertText(text, replacementRange: NSRange(location: NSNotFound, length: 0))
    }

    /// The panel open with the cursor in the box, as after Rust's `focus_box(true)`.
    private func boxWithCursor(_ model: [UInt8]? = nil) throws -> (QuickPanelController, QuickPanelAskField, NSTextView) {
        let (c, _) = try todoPanel(model)
        c.apply(.focusBox(true))
        let field = try XCTUnwrap(c.panel?.panelView.askField)
        let editor = try XCTUnwrap(field.currentEditor() as? NSTextView)
        events = []
        return (c, field, editor)
    }

    private var edited: [NSDictionary] { events.filter { $0.kind == 3 }.compactMap { object($0.json) } }

    /// 5.5, interface.md: every edit and every caret move sends `ask_edited` (kind 3) with the
    /// text and the caret in UTF-16; a move that changes nothing sends nothing.
    func testEveryEditAndCaretMoveIsReported() throws {
        let (c, _, editor) = try boxWithCursor()
        editor.insertText("a😀", replacementRange: NSRange(location: NSNotFound, length: 0))
        XCTAssertEqual(edited.last?["text"] as? String, "a😀")
        XCTAssertEqual(edited.last?["caret"] as? Int, 3, "UTF-16")
        events = []
        editor.setSelectedRange(NSRange(location: 1, length: 0))
        XCTAssertEqual(edited.map { $0["caret"] as? Int }, [1])
        XCTAssertEqual(edited.map { $0["text"] as? String }, ["a😀"])
        editor.setSelectedRange(NSRange(location: 1, length: 0))
        XCTAssertEqual(edited.count, 1)
        XCTAssertEqual(events.map(\.kind), [3])
        XCTAssertEqual(events[0].json, "{\"caret\":1,\"n\":2,\"rev\":0,\"text\":\"a😀\"}")
        c.apply(.close(cause: 0))
    }

    /// #1329, AC-1 (e2e run 51701225362: a letter after a click in the margin replaced the dictated
    /// words): a click in the box beside its text, which reaches the box and not its editor, puts
    /// the caret at the nearest letter and selects nothing; a drag from there selects as it goes.
    func testAClickBesideTheBoxsTextKeepsItsWords() throws {
        let words = "The meeting moved to Friday."
        let (c, field, editor) = try boxWithCursor()
        let panel = try XCTUnwrap(c.panel)
        type(editor, words)
        panel.layoutIfNeeded()
        let area = field.bounds
        func event(_ kind: NSEvent.EventType, _ point: NSPoint) throws -> NSEvent {
            try XCTUnwrap(NSEvent.mouseEvent(
                with: kind, location: field.convert(point, to: nil), modifierFlags: [], timestamp: 0,
                windowNumber: panel.windowNumber, context: nil, eventNumber: 0, clickCount: 1, pressure: 1))
        }
        func press(_ point: NSPoint) throws {
            let view = panel.panelView
            XCTAssertTrue(
                view.hitTest(view.convert(point, from: field)) === field, "the click reaches the box, not its editor")
            // AppKit's own path waits for the release.
            NSApp.postEvent(try event(.leftMouseUp, point), atStart: false)
            field.mouseDown(with: try event(.leftMouseDown, point))
            while NSApp.nextEvent(matching: .leftMouseUp, until: .distantPast, inMode: .default, dequeue: true) != nil {}
        }
        let left = NSPoint(x: 3, y: area.midY)
        // Left of the first letter, and above and below the line, past its last letter.
        let past = area.maxX - QuickPanelAskCell.trailing - 10
        for (point, caret) in [(left, 0), (NSPoint(x: past, y: 2), 28), (NSPoint(x: past, y: area.maxY - 2), 28)] {
            editor.setSelectedRange(NSRange(location: 5, length: 0))
            events = []
            try press(point)
            XCTAssertTrue(field.currentEditor() === editor, "the box keeps the cursor")
            XCTAssertEqual(editor.selectedRange(), NSRange(location: caret, length: 0), "a click at \(point)")
            XCTAssertEqual(edited.last?["caret"] as? Int, caret, "Rust hears the caret")
        }
        try press(left)
        type(editor, "x")
        XCTAssertEqual(editor.string, "x" + words, "a letter after the click loses none of the words")
        try press(left)
        field.mouseDragged(with: try event(.leftMouseDragged, NSPoint(x: past, y: area.midY)))
        XCTAssertEqual(editor.selectedRange(), NSRange(location: 0, length: 29), "a drag from the margin selects")
        // Words that land while the button is down are not selected by the rest of the drag.
        try press(left)
        c.apply(.update(box("Hi. " + editor.string, 4, 1, seen: field.sent)))
        XCTAssertEqual(editor.string, "Hi. x" + words)
        field.mouseDragged(with: try event(.leftMouseDragged, NSPoint(x: past, y: area.midY)))
        XCTAssertEqual(editor.selectedRange(), NSRange(location: 4, length: 0), "the drag ended")
        c.apply(.update(box("x" + words, 0, 2, seen: field.sent)))
        // An accent or an input method's text is unfinished: a click beside it leaves it alone.
        editor.setSelectedRange(NSRange(location: 29, length: 0))
        editor.setMarkedText("´", selectedRange: NSRange(location: 1, length: 0), replacementRange: NSRange(location: NSNotFound, length: 0))
        try press(left)
        XCTAssertTrue(editor.hasMarkedText())
        XCTAssertEqual(editor.string, "x" + words + "´")
        editor.unmarkText()
        c.apply(.close(cause: 0))
    }

    /// 5.5, 7.6: ↵ sends `ask_submit` (kind 4) with the text and whether the key repeats; ⇧↵ and
    /// ⌃↵ make a new line in the box and are never sent.
    func testReturnSubmitsAndShiftReturnMakesANewLine() throws {
        let (c, field, editor) = try boxWithCursor()
        editor.insertText("hi", replacementRange: NSRange(location: NSNotFound, length: 0))
        events = []
        let newline = #selector(NSResponder.insertNewline(_:))
        field.currentEvent = { self.returnKey(shift: true) }
        XCTAssertTrue(field.control(field, textView: editor, doCommandBy: newline))
        XCTAssertEqual(editor.string, "hi\n")
        XCTAssertTrue(field.control(field, textView: editor, doCommandBy: #selector(NSResponder.insertLineBreak(_:))))
        XCTAssertEqual(editor.string, "hi\n\n")
        XCTAssertFalse(events.contains { $0.kind == 4 })
        XCTAssertEqual(edited.last?["text"] as? String, "hi\n\n")
        events = []
        field.currentEvent = { self.returnKey() }
        XCTAssertTrue(field.control(field, textView: editor, doCommandBy: newline))
        field.currentEvent = { self.returnKey(repeated: true) }
        XCTAssertTrue(field.control(field, textView: editor, doCommandBy: newline))
        XCTAssertEqual(events.map(\.kind), [4, 4])
        XCTAssertEqual(events.map(\.json), ["{\"repeat\":false,\"rev\":0,\"text\":\"hi\\n\\n\"}", "{\"repeat\":true,\"rev\":0,\"text\":\"hi\\n\\n\"}"])
        XCTAssertEqual(editor.string, "hi\n\n", "Rust clears the box, not Swift")
        c.apply(.close(cause: 0))
        // Without the cursor ↵ is not the box's.
        let c2 = makeController()
        open(c2)
        let other = try XCTUnwrap(c2.panel?.panelView.askField)
        events = []
        XCTAssertFalse(other.control(other, textView: NSTextView(), doCommandBy: newline))
        XCTAssertTrue(events.isEmpty)
        c2.apply(.close(cause: 0))
    }

    /// 5.5: Rust's text and caret reach the box (a dictation's words at the caret) without taking
    /// the cursor or being sent back; a late model that brings back a text the box sent is not
    /// drawn over what was typed since; without the cursor the text is simply drawn; when the box
    /// takes the cursor the caret is Rust's.
    func testRustsTextReachesTheBoxWithoutTakingTheCursor() throws {
        let (c, field, editor) = try boxWithCursor()
        let ask: (String, Int, Int) -> [UInt8] = { self.box($0, $1, $2, seen: field.sent) }
        editor.insertText("a", replacementRange: NSRange(location: NSNotFound, length: 0))
        editor.insertText("b", replacementRange: NSRange(location: NSNotFound, length: 0))
        events = []
        c.apply(.update(ask("a", 1, 0)))
        XCTAssertEqual(editor.string, "ab", "a late model is not drawn")
        c.apply(.update(ask("ab", 2, 0)))
        XCTAssertEqual(editor.string, "ab")
        editor.setSelectedRange(NSRange(location: 1, length: 0))
        events = []
        c.apply(.update(ask("a hello b", 8, 1)))
        XCTAssertEqual(editor.string, "a hello b")
        XCTAssertEqual(editor.selectedRange(), NSRange(location: 8, length: 0))
        XCTAssertTrue(c.panel?.firstResponder === editor, "the cursor stays in the box")
        XCTAssertTrue(events.isEmpty, "Rust's own text is not sent back")
        XCTAssertEqual(keyCalls, 1)
        // Rust clears it after a question.
        c.apply(.update(ask("", 0, 2)))
        XCTAssertEqual(editor.string, "")
        c.apply(.focusBox(false))
        XCTAssertNil(field.currentEditor())
        c.apply(.update(ask("kept", 2, 3)))
        XCTAssertEqual(field.stringValue, "kept")
        c.apply(.focusBox(true))
        XCTAssertEqual((field.currentEditor() as? NSTextView)?.selectedRange(), NSRange(location: 2, length: 0))
        c.apply(.close(cause: 0))
    }

    /// 5.5 (Q-7): the box is one line, grows to three for long or several lines, then scrolls;
    /// "Listening…" or "Writing…" shows under it, in the secondary colour, only while there is one.
    func testTheBoxGrowsToThreeLinesAndShowsItsPhaseLine() throws {
        let ask: (String, String) -> [UInt8] = { text, line in
            self.todo { ($0["ask"] as! NSMutableDictionary).addEntries(from: ["text": text, "line": line]) }
        }
        let (c, _) = try todoPanel()
        let view = try XCTUnwrap(c.panel?.panelView)
        func height(_ text: String) -> CGFloat {
            c.apply(.update(ask(text, "")))
            layout(c)
            return view.askField.frame.height
        }
        XCTAssertEqual(height(""), Tokens.Size.controlHeightLarge)
        XCTAssertEqual(height("Short question"), Tokens.Size.controlHeightLarge)
        let two = height("One\nTwo")
        let three = height("One\nTwo\nThree")
        XCTAssertGreaterThan(two, Tokens.Size.controlHeightLarge)
        XCTAssertGreaterThan(three, two)
        XCTAssertEqual(height("One\nTwo\nThree\nFour\nFive"), three, "then it scrolls")
        XCTAssertEqual(height(String(repeating: "a long pasted question ", count: 30)), three)
        XCTAssertFalse(view.askField.usesSingleLineMode)
        XCTAssertTrue(view.askField.cell?.wraps ?? false)
        XCTAssertTrue(view.askLine.isHidden)
        c.apply(.update(ask("", "Listening…")))
        layout(c)
        XCTAssertFalse(view.askLine.isHidden)
        XCTAssertEqual(view.askLine.stringValue, "Listening…")
        XCTAssertEqual(view.askLine.textColor, Tokens.Color.labelSecondary)
        XCTAssertEqual(view.askLine.accessibilityIdentifier(), "ask-line")
        // The rig finds the box by this id (spec 1049 AC-9, AC-10; e2e::panel_dictation_into_box).
        XCTAssertEqual(view.askField.accessibilityIdentifier(), "ask")
        XCTAssertGreaterThan(view.askField.frame.minY, view.askLine.frame.maxY - 1, "under the box")
        c.apply(.update(ask("", "")))
        XCTAssertTrue(view.askLine.isHidden)
        XCTAssertNil(view.askLine.toolTip)
        c.apply(.close(cause: 0))
    }

    /// #1329, AC-1, AC-2: the microphone is at the box's end on every tab; a click asks Rust and
    /// takes no cursor itself; with the cursor in the box the caret and the typed text stay where
    /// they are, also when Rust answers with `focus_box`; it is in the recording colour while the
    /// box listens, says whether it is on, and never takes the cursor from the box.
    func testTheMicrophoneAsksRustAndKeepsTheBoxsCursor() throws {
        let (c, _) = try todoPanel()
        let view = try XCTUnwrap(c.panel?.panelView)
        let mic = view.askMicrophone
        let click = ["row_id": "ask", "action": "dictate"] as NSDictionary
        for name in ["v1-todo.json", "v1-chat.json", "v1-dictations.json"] {
            c.apply(.update(golden(name)))
            layout(c)
            let (box, button) = (view.askField.frame, mic.frame)
            XCTAssertEqual(view.convert(box, from: view.askField.superview).maxX - button.maxX, Tokens.Space.n1, name)
            XCTAssertTrue(view.hitTest(NSPoint(x: button.midX, y: button.midY)) === mic, name)
            events = []
            mic.performClick(nil)
            XCTAssertEqual(events.map(\.kind), [1], name)
            XCTAssertEqual(object(events[0].json), click, name)
            XCTAssertEqual(mic.state, .off, "a click alone does not turn it on")
            XCTAssertEqual(keyCalls, 0, name)
        }
        XCTAssertTrue(mic.acceptsFirstMouse(for: nil), "a click works on a panel that is not key")
        XCTAssertFalse(mic.acceptsFirstResponder)
        XCTAssertEqual(mic.accessibilityLabel(), "Dictate")
        XCTAssertEqual(mic.accessibilityIdentifier(), "ask-microphone")

        c.apply(.update(todo { _ in }))
        c.apply(.focusBox(true))
        let editor = try XCTUnwrap(view.askField.currentEditor() as? NSTextView)
        editor.insertText("Note: end", replacementRange: NSRange(location: NSNotFound, length: 0))
        editor.setSelectedRange(NSRange(location: 6, length: 0))
        mic.performClick(nil)
        c.apply(.focusBox(true))
        XCTAssertTrue(c.panel?.firstResponder === editor, "the cursor stays in the box")
        XCTAssertEqual(editor.string, "Note: end")
        XCTAssertEqual(editor.selectedRange(), NSRange(location: 6, length: 0))

        for (phase, on) in [("idle", false), ("listening", true), ("writing", false), ("working", false)] {
            c.apply(.update(todo { ($0["ask"] as! NSMutableDictionary)["phase"] = phase }))
            // As drawn, at the left side of the glyph's capsule: red while it listens, else grey.
            let rep = try XCTUnwrap(mic.bitmapImageRepForCachingDisplay(in: mic.bounds))
            mic.cacheDisplay(in: mic.bounds, to: rep)
            let scale = CGFloat(rep.pixelsWide) / mic.bounds.width
            let drawn = try XCTUnwrap(rep.colorAt(x: Int(7.5 * scale), y: Int(8 * scale)))
            XCTAssertGreaterThan(drawn.alphaComponent, 0.3, phase)
            XCTAssertEqual(drawn.redComponent - drawn.greenComponent > 0.3, on, "\(phase): \(drawn)")
            // The cell's is what another process reads; the view's own is empty for any button.
            XCTAssertEqual(mic.cell?.accessibilityValue() as? Int, on ? 1 : 0, phase)
        }
        c.apply(.close(cause: 0))
    }

    /// #1329, AC-1: the box and its microphone stay where they are as its line comes and goes, so
    /// a second click in the same place ends the dictation.
    func testTheMicrophoneStaysPutWhileTheBoxListens() throws {
        let (c, _) = try todoPanel()
        layout(c)
        let view = try XCTUnwrap(c.panel?.panelView)
        let (mic, box) = (view.askMicrophone.frame, view.askField.frame)
        XCTAssertGreaterThan(mic.height, 0)
        for (phase, line) in [("listening", "Listening…"), ("writing", "Writing…"), ("idle", "")] {
            c.apply(.update(todo {
                ($0["ask"] as! NSMutableDictionary).addEntries(from: ["phase": phase, "line": line])
            }))
            layout(c)
            XCTAssertEqual(view.askMicrophone.frame, mic, phase)
            XCTAssertEqual(view.askField.frame, box, phase)
            guard !line.isEmpty else { continue }
            XCTAssertGreaterThanOrEqual(view.askLine.frame.minY, 0, phase)
            let text = try XCTUnwrap(view.askField.cell).drawingRect(forBounds: view.askField.bounds)
            XCTAssertEqual(
                view.askField.convert(text, to: view).minX,
                view.askLine.convert(view.askLine.bounds, to: view).minX, "one text edge")
        }
        c.apply(.close(cause: 0))
    }

    /// #1329, AC-1: the box's text ends before the microphone, and its height is measured at that
    /// width, so no word is under the button or in a line the box has no room for.
    func testTheBoxsTextEndsBeforeTheMicrophone() throws {
        let (c, _) = try todoPanel()
        layout(c)
        let view = try XCTUnwrap(c.panel?.panelView)
        let field = view.askField
        let text = try XCTUnwrap(field.cell).drawingRect(forBounds: field.bounds)
        XCTAssertLessThanOrEqual(field.convert(text, to: view).maxX, view.askMicrophone.frame.minX)
        // One line up to the microphone, two past it.
        let font = try XCTUnwrap(field.font)
        func width(_ s: String) -> CGFloat { NSAttributedString(string: s, attributes: [.font: font]).size().width }
        var words = "a"
        while width(words + " a") < text.width - 4 { words += " a" }
        for (s, tall) in [(words, false), (words + " aaa", true)] {
            c.apply(.update(todo { ($0["ask"] as! NSMutableDictionary)["text"] = s }))
            layout(c)
            XCTAssertEqual(field.frame.height > Tokens.Size.controlHeightLarge, tall, "\(s.count)")
        }
        c.apply(.close(cause: 0))
    }

    /// #1329, AC-1: the cursor does not move the box's text, and what is typed has all the box's
    /// lines and ends before the microphone. The editor's own frame is measured: AppKit gives it
    /// the whole box unless the cell says otherwise, and then one line of three.
    func testTheTypedTextStaysWhereTheBoxDrawsIt() throws {
        let (c, _) = try todoPanel()
        layout(c)
        let view = try XCTUnwrap(c.panel?.panelView)
        let field = view.askField
        let atRest = try XCTUnwrap(field.cell).drawingRect(forBounds: field.bounds)
        c.apply(.focusBox(true))
        layout(c)
        let editor = try XCTUnwrap(field.currentEditor() as? NSTextView)
        func typed() -> NSRect { editor.convert(editor.bounds, to: field) }
        XCTAssertEqual(typed(), atRest, "the cursor came")
        editor.insertText(
            Array(repeating: "a long question", count: 9).joined(separator: " "),
            replacementRange: NSRange(location: NSNotFound, length: 0))
        layout(c)
        let shown = editor.convert(editor.visibleRect, to: field)
        XCTAssertGreaterThanOrEqual(shown.height, 3 * QuickPanelAskCell.lineHeight, "three lines show")
        XCTAssertLessThanOrEqual(field.convert(typed(), to: view).maxX, view.askMicrophone.frame.minX)
        c.apply(.close(cause: 0))
    }

    /// #1329, AC-3, AC-4: the placeholder is in the secondary label colour; the accent border and
    /// the focus ring show around the box exactly while it has the cursor, whoever takes it away.
    func testTheBoxShowsTheFocusRingWhileItHasTheCursor() throws {
        let (c, _) = try todoPanel()
        layout(c)
        let view = try XCTUnwrap(c.panel?.panelView)
        let hint = try XCTUnwrap(view.askField.placeholderAttributedString)
        XCTAssertEqual(
            hint.attribute(.foregroundColor, at: 0, effectiveRange: nil) as? NSColor,
            Tokens.Color.labelSecondary)
        func rings(_ on: Bool, _ when: String) {
            XCTAssertEqual(view.askRing.isHidden, !on, when)
            XCTAssertEqual(view.askField.layer?.borderWidth, on ? Tokens.Size.borderWidth : 0, when)
        }
        rings(false, "at rest")
        c.apply(.focusBox(true))
        rings(true, "with the cursor")
        let box = view.convert(view.askField.frame, from: view.askField.superview)
        XCTAssertEqual(
            view.askRing.frame, box.insetBy(dx: -Tokens.Size.focusRingWidth, dy: -Tokens.Size.focusRingWidth))
        XCTAssertEqual(view.askRing.layer?.borderColor, Tokens.Color.focusRing.cgColor)
        c.apply(.focusBox(false))
        rings(false, "Rust took the cursor back")
        c.apply(.focusBox(true))
        c.panel?.resignKey()
        rings(false, "the panel stopped being key")
        // Closed with the cursor in the box, Rust's `focus_box(false)` never coming.
        c.apply(.focusBox(true))
        c.apply(.close(cause: 0))
        open(c)
        rings(false, "opened again")
        XCTAssertNil(view.askField.currentEditor())
        c.apply(.close(cause: 0))
    }

    /// 5.5 (Rust, slice 5): the line under the box carries any quiet dictation message ("Nothing
    /// heard", "Copied", an edit's), in the secondary colour at the web sheet's size; a long one
    /// wraps to two lines at most, then ends with "…", its whole text in the tooltip.
    func testTheLineUnderTheBoxIsAnyQuietMessageInTwoLinesAtMost() throws {
        let ask: (String) -> [UInt8] = { line in
            self.todo { ($0["ask"] as! NSMutableDictionary)["line"] = line }
        }
        let (c, _) = try todoPanel()
        let view = try XCTUnwrap(c.panel?.panelView)
        let line = view.askLine
        XCTAssertEqual(line.font?.pointSize, Tokens.Text.subheadline)
        XCTAssertEqual(line.textColor, Tokens.Color.labelSecondary)
        for message in ["Nothing heard", "Copied"] {
            c.apply(.update(ask(message)))
            layout(c)
            XCTAssertFalse(line.isHidden)
            XCTAssertEqual(line.stringValue, message)
            XCTAssertEqual(line.toolTip, message)
        }
        let oneLine = line.frame.height
        let long = "Your words were kept as raw text because the cleanup provider did not answer in time; "
            + "they are in History, and the cleaned text will replace them when the provider answers again."
        c.apply(.update(ask(long)))
        layout(c)
        XCTAssertEqual(line.stringValue, long)
        XCTAssertEqual(line.toolTip, long, "the whole text in the tooltip")
        XCTAssertEqual(line.maximumNumberOfLines, 2)
        XCTAssertTrue(line.cell?.truncatesLastVisibleLine ?? false, "ends with …")
        XCTAssertGreaterThan(line.frame.height, oneLine * 1.5, "it wraps")
        XCTAssertLessThan(line.frame.height, oneLine * 2.5, "to two lines at most")
        XCTAssertLessThanOrEqual(line.frame.maxX, view.bounds.maxX - Tokens.Space.n3)
        c.apply(.close(cause: 0))
    }

    /// Rust, slice 5 (interface.md): a dictation's failure is the red `note` with no Retry on
    /// every tab: To do, Chat (empty or with turns) and Dictations.
    func testADictationFailureIsTheRedLineOnEveryTab() throws {
        let failure = "Couldn't reach the speech service"
        let note: (NSMutableDictionary) -> Void = { $0["note"] = failure; $0["retry"] = false }
        let (c, _) = try todoPanel()
        let view = try XCTUnwrap(c.panel?.panelView)
        for (name, model) in [
            ("to do", todo(note)), ("chat", chat("v1-chat.json", note)),
            ("chat empty", chat("v1-chat-empty.json", note)), ("dictations", dictations(note)),
        ] {
            c.apply(.update(model))
            layout(c)
            XCTAssertFalse(view.noteLine.isHidden, name)
            XCTAssertFalse(view.noteLabel.isHidden, name)
            XCTAssertEqual(view.noteLabel.stringValue, failure, name)
            XCTAssertEqual(view.noteLabel.textColor, Tokens.Color.redText, name)
            XCTAssertTrue(view.retryButton.isHidden, "\(name): no Retry")
            XCTAssertGreaterThan(view.noteLine.frame.height, 0, name)
        }
        c.apply(.close(cause: 0))
    }

    // MARK: Slice 6: the hop, the grip and screens (5.2, 5.3)

    /// The panel open on `side` (at `at`, else `frame`), a child of `bubble`'s when there is one,
    /// with the test's clock and Reduce motion `reduced`; the events of the opening are cleared.
    private func movingPanel(
        bubble: BubbleController? = nil, geometry: HmPanelGeometry? = nil, side: UInt8 = 1,
        at panelFrame: NSRect? = nil, reduced: Bool = false
    ) throws -> (QuickPanelController, QuickPanel) {
        let c = makeController(bubble: bubble, geometry: geometry)
        clock = ManualClock()
        let time = clock
        c.schedule = time.schedule
        c.clock = { time.now }
        c.reduceMotion = { reduced }
        c.apply(.open(
            model: emptyModel, frame: panelFrame ?? frame, side: side, parented: bubble != nil))
        let panel = try XCTUnwrap(c.panel)
        events = []
        return (c, panel)
    }

    /// The hop's motion on the panel's content, if one runs.
    private func hopMotion(_ panel: QuickPanel) -> CAAnimationGroup? {
        panel.panelView.layer?.animation(forKey: QuickPanelHop.key) as? CAAnimationGroup
    }

    private func part(_ group: CAAnimationGroup?, _ keyPath: String) -> CABasicAnimation? {
        group?.animations?.compactMap { $0 as? CABasicAnimation }.first { $0.keyPath == keyPath }
    }

    private func number(_ value: Any?) -> Double? { (value as? NSNumber)?.doubleValue }

    /// A mouse event of `type` for `view`'s window; the grip reads the pointer from its `pointer`.
    private func mouse(_ type: NSEvent.EventType, _ view: NSView, clicks: Int = 1) throws -> NSEvent {
        try XCTUnwrap(NSEvent.mouseEvent(
            with: type, location: .zero, modifierFlags: [], timestamp: 0,
            windowNumber: view.window?.windowNumber ?? 0, context: nil, eventNumber: 0,
            clickCount: clicks, pressure: 1))
    }

    /// AC-5, AC-6 (R-4, R-7, 5.2, R-54): each sample of Hyper's drag calls Rust's geometry function
    /// once, with the context, Hyper's frame from the press plus the pointer, the panel at its
    /// offset from that frame, the side, the time and the last hop's time. When it answers
    /// "hopped", the hop runs, `placed` carries the new side once, Hyper turns to it at once, and
    /// the panel shows at the new frame at its offset from Hyper's frame as AppKit holds it.
    func testSampleDragCallsGeometryOncePerSample() throws {
        let bubble = makeBubble()
        bubble.apply(.sheetOpen(true, side: 1))
        let (c, panel) = try movingPanel(bubble: bubble, geometry: fakeGeometryFunction)
        let context: [Double] = [1, 982, 420, 520, 1, 0, 0, 1512, 913]
        c.setGeometryContext(context)
        let hyper = bubble.panel.frame
        let answer = NSRect(x: hyper.maxX + 18, y: hyper.minY, width: 400, height: 500)
        fakeGeometry = FakeGeometry(hopFrom: 1, frame: answer, side: 3)
        let start = NSPoint(x: hyper.midX, y: hyper.midY)
        bubble.pressBegan(at: start)
        bubble.beginDrag()
        for dx in [10.0, 20.0, 30.0] {
            clock.advance(0.016)
            bubble.sampleDrag(at: NSPoint(x: start.x + dx, y: start.y + 5))
        }
        let calls = fakeGeometry.calls
        XCTAssertEqual(calls.count, 3, "one call per sample")
        XCTAssertEqual(calls.map(\.context), [context, context, context])
        XCTAssertEqual(calls.map(\.hyper), [10.0, 20.0, 30.0].map { hyper.offsetBy(dx: $0, dy: 5) })
        XCTAssertEqual(calls[0].panel, frame.offsetBy(dx: 10, dy: 5), "the panel at its offset from it")
        XCTAssertEqual(calls[1].panel, answer.offsetBy(dx: 10, dy: 0), "where it hops to, during the hop")
        XCTAssertEqual(calls.map(\.side), [1, 3, 3])
        for (call, ms) in zip(calls, [16.0, 32.0, 48.0]) { XCTAssertEqual(call.now, ms, accuracy: 1e-6) }
        XCTAssertEqual(calls[0].lastHop, -1, "no hop yet")
        XCTAssertEqual(calls[1].lastHop, calls[0].now, "the hop's time, for the 400 ms hold")
        let placed = events.filter { $0.kind == 10 }
        XCTAssertEqual(placed.count, 1, "one placed per hop")
        let json = try XCTUnwrap(object(placed[0].json))
        XCTAssertEqual(json["side"] as? String, "up_right")
        XCTAssertEqual((json["frame"] as? NSDictionary)?["x"] as? Double, answer.minX - 10)
        XCTAssertEqual(bubble.state.sheetSide, .upRight, "Hyper turns at once (R-54)")
        XCTAssertTrue(c.hopping)
        XCTAssertEqual(panel.frame, answer.offsetBy(dx: -10, dy: -5), "on its new side at once (#1441)")
        clock.advance(QuickPanelHop.into)
        XCTAssertFalse(c.hopping)
        XCTAssertEqual(panel.frame, answer.offsetBy(dx: -10, dy: -5))
        XCTAssertTrue(panel.parent === bubble.panel, "still Hyper's child")
        XCTAssertTrue(bubble.dragging)
        bubble.pressEnded(at: start)
        c.apply(.close(cause: 0))
    }

    /// 5.3 (spec 391 R-38): the grip is in the corner farthest from Hyper: by the side beside it,
    /// and straight above or below on the side the panel leans to (top left when centred, as
    /// `geometry::layout`), drawn in that corner whatever the size. A hop moves it to the new far
    /// corner with the panel.
    func testGripCornerFollowsTheSide() throws {
        let bubble = makeBubble()
        let (c, panel) = try movingPanel(bubble: bubble)
        let view = panel.panelView
        let grip = view.grip
        let hyper = bubble.panel.frame
        func placed(_ side: UInt8, x: CGFloat) -> QuickPanelCorner {
            c.apply(.place(
                frame: NSRect(x: x, y: hyper.maxY + 8, width: 420, height: 520), side: side, hop: false))
            return grip.corner
        }
        XCTAssertEqual(grip.corner, .topLeft)
        XCTAssertTrue(grip.superview === view)
        XCTAssertFalse(grip.isHidden)
        XCTAssertEqual(placed(3, x: hyper.maxX + 8), .topRight)
        XCTAssertEqual(placed(4, x: hyper.minX - 428), .bottomLeft)
        XCTAssertEqual(placed(6, x: hyper.maxX + 8), .bottomRight)
        XCTAssertEqual(placed(2, x: hyper.maxX - 420), .topLeft, "above, leaning left")
        XCTAssertEqual(placed(2, x: hyper.minX), .topRight, "above, leaning right")
        XCTAssertEqual(placed(2, x: hyper.midX - 210), .topLeft, "centred above")
        XCTAssertEqual(placed(5, x: hyper.minX), .bottomRight, "below, leaning right")
        XCTAssertEqual(placed(5, x: hyper.maxX - 420), .bottomLeft, "below, leaning left")

        c.apply(.place(
            frame: NSRect(x: hyper.maxX + 8, y: hyper.maxY + 8, width: 360, height: 400), side: 6, hop: false))
        clock.advance(QuickPanelHop.spring)
        XCTAssertEqual(panel.frame.size, NSSize(width: 360, height: 400))
        XCTAssertEqual(grip.frame.maxX, view.bounds.maxX)
        XCTAssertEqual(grip.frame.minY, view.bounds.minY)

        c.apply(.place(
            frame: NSRect(x: hyper.minX - 368, y: hyper.maxY + 8, width: 360, height: 400), side: 1, hop: true))
        XCTAssertEqual(grip.corner, .topLeft)
        XCTAssertEqual(grip.frame.minX, view.bounds.minX)
        XCTAssertEqual(grip.frame.maxY, view.bounds.maxY)
        clock.advance(QuickPanelHop.into)
        c.apply(.close(cause: 0))
    }

    /// 5.3 (R-38, R-42): dragging the grip reports the size the pointer asks for, from the size at
    /// the press, on every move (`done` false) and once more at the release (`done` true). Swift
    /// changes no frame by itself and never takes the keyboard. Rust's place during the drag is
    /// applied at once, with no spring, so the grip stays under the pointer. On a top-left grip a
    /// move left and up makes the panel bigger.
    func testGripDragReportsResizedThenDone() throws {
        let (c, panel) = try movingPanel(side: 6)
        let grip = panel.panelView.grip
        XCTAssertEqual(grip.corner, .bottomRight)
        pointer = NSPoint(x: 500, y: 500)
        grip.pointer = { [unowned self] _ in self.pointer }
        grip.mouseDown(with: try mouse(.leftMouseDown, grip))
        pointer = NSPoint(x: 520, y: 470)
        grip.mouseDragged(with: try mouse(.leftMouseDragged, grip))
        pointer = NSPoint(x: 540, y: 490)
        grip.mouseDragged(with: try mouse(.leftMouseDragged, grip))
        grip.mouseUp(with: try mouse(.leftMouseUp, grip))
        XCTAssertEqual(events.map(\.kind), [8, 8, 8])
        XCTAssertEqual(events.map(\.json), [
            "{\"done\":false,\"h\":550,\"w\":440}",
            "{\"done\":false,\"h\":530,\"w\":460}",
            "{\"done\":true,\"h\":530,\"w\":460}",
        ])
        XCTAssertEqual(panel.frame, frame, "Swift resizes nothing by itself")
        XCTAssertEqual(keyCalls, 0)
        XCTAssertFalse(panel.canBecomeKey)

        grip.mouseDown(with: try mouse(.leftMouseDown, grip))
        pointer = NSPoint(x: 560, y: 490)
        grip.mouseDragged(with: try mouse(.leftMouseDragged, grip))
        let wider = NSRect(x: frame.minX, y: frame.minY, width: 440, height: 520)
        c.apply(.place(frame: wider, side: 6, hop: false))
        XCTAssertEqual(panel.frame, wider, "Rust's answer, at once")
        XCTAssertEqual(clock.pending, 0, "no spring while the grip is dragged")
        grip.mouseUp(with: try mouse(.leftMouseUp, grip))

        c.apply(.place(frame: frame, side: 1, hop: false))
        clock.advance(QuickPanelHop.spring)
        XCTAssertEqual(grip.corner, .topLeft)
        events = []
        pointer = NSPoint(x: 100, y: 100)
        grip.mouseDown(with: try mouse(.leftMouseDown, grip))
        pointer = NSPoint(x: 80, y: 130)
        grip.mouseDragged(with: try mouse(.leftMouseDragged, grip))
        grip.mouseUp(with: try mouse(.leftMouseUp, grip))
        XCTAssertEqual(events.map(\.json), [
            "{\"done\":false,\"h\":550,\"w\":440}", "{\"done\":true,\"h\":550,\"w\":440}",
        ])
        c.apply(.close(cause: 0))
    }

    /// 5.3 (R-38; interface.md, "Resize, hop and drop"): on a panel centred over Hyper, straight
    /// above or below, Rust keeps the middle and grows the panel evenly both ways, so the grip's
    /// size counts the move across twice to stay under the pointer; leaning to one side, once.
    func testGripDragOnACentredPanelCountsTheMoveAcrossTwice() throws {
        let bubble = makeBubble()
        let (c, panel) = try movingPanel(bubble: bubble)
        let grip = panel.panelView.grip
        let hyper = bubble.panel.frame
        grip.pointer = { [unowned self] _ in self.pointer }
        func drag(at x: CGFloat) throws -> [String] {
            c.apply(.place(
                frame: NSRect(x: x, y: hyper.maxY + 8, width: 420, height: 520), side: 2, hop: false))
            clock.advance(QuickPanelHop.spring)
            events = []
            pointer = NSPoint(x: 500, y: 500)
            grip.mouseDown(with: try mouse(.leftMouseDown, grip))
            pointer = NSPoint(x: 480, y: 510)
            grip.mouseDragged(with: try mouse(.leftMouseDragged, grip))
            grip.mouseUp(with: try mouse(.leftMouseUp, grip))
            return events.map(\.json)
        }
        XCTAssertEqual(try drag(at: hyper.midX - 210), [
            "{\"done\":false,\"h\":530,\"w\":460}", "{\"done\":true,\"h\":530,\"w\":460}",
        ], "centred above: 20 pt left is 40 pt wider")
        XCTAssertEqual(grip.corner, .topLeft)
        XCTAssertEqual(try drag(at: hyper.maxX - 420), [
            "{\"done\":false,\"h\":530,\"w\":440}", "{\"done\":true,\"h\":530,\"w\":440}",
        ], "leaning left: the right edge stays, 20 pt left is 20 pt wider")
        c.apply(.close(cause: 0))
    }

    /// 5.2 "Drop", 5.3 (R-38; reviews of PR 1232): a panel centred above Hyper that slides during
    /// the drag leans to the other side from then on: its grip is in the new far corner, and counts
    /// the move across once. At the drop, before Rust hears of it, one last sample, then `placed`
    /// says where the panel is and where Hyper was.
    func testASlideMovesTheGripAndTheDropSaysWhereThePanelIs() throws {
        let bubble = makeBubble()
        let hyper = bubble.panel.frame
        let above = NSRect(x: hyper.midX - 210, y: hyper.maxY + 8, width: 420, height: 520)
        let (c, panel) = try movingPanel(
            bubble: bubble, geometry: fakeGeometryFunction, side: 2, at: above)
        let grip = panel.panelView.grip
        c.setGeometryContext([1, 982, 420, 520, 1, 0, 0, 1512, 913])
        XCTAssertEqual(grip.corner, .topLeft)
        XCTAssertTrue(grip.centred)
        let slid = above.offsetBy(dx: 150, dy: 0)
        fakeGeometry = FakeGeometry(hopFrom: 2, frame: slid, side: 2)
        let start = NSPoint(x: hyper.midX, y: hyper.midY)
        bubble.pressBegan(at: start)
        bubble.beginDrag()
        bubble.sampleDrag(at: start)
        XCTAssertEqual(panel.frame, slid)
        XCTAssertFalse(c.hopping)
        XCTAssertEqual(grip.corner, .topRight, "it leans right now")
        XCTAssertFalse(grip.centred)
        XCTAssertEqual(events.map(\.kind), [], "a slide sends nothing")
        bubble.pressEnded(at: start)
        XCTAssertEqual(fakeGeometry.calls.count, 2, "the drop is the last sample")
        XCTAssertEqual(events.map(\.kind), [10])
        let said = try XCTUnwrap(object(events[0].json))
        XCTAssertEqual(said["side"] as? String, "above")
        XCTAssertEqual((said["frame"] as? NSDictionary)?["x"] as? Double, slid.minX)
        XCTAssertEqual((said["hyper"] as? NSDictionary)?["x"] as? Double, hyper.minX)

        events = []
        grip.pointer = { [unowned self] _ in self.pointer }
        pointer = NSPoint(x: 500, y: 500)
        grip.mouseDown(with: try mouse(.leftMouseDown, grip))
        pointer = NSPoint(x: 520, y: 500)
        grip.mouseDragged(with: try mouse(.leftMouseDragged, grip))
        XCTAssertEqual(events.map(\.json), ["{\"done\":false,\"h\":520,\"w\":440}"])
        c.apply(.close(cause: 0))
    }

    /// 5.3 (R-38; review of PR 1232): the grip keeps its corner and its count from the press to the
    /// release, when a panel wider than its side slides at the margin and its middle passes
    /// Hyper's; Rust's answer to the release puts it in the far corner, with no spring.
    func testTheGripKeepsItsCornerUntilTheRelease() throws {
        let bubble = makeBubble()
        let hyper = bubble.panel.frame
        let above = NSRect(x: hyper.midX - 210, y: hyper.maxY + 8, width: 420, height: 520)
        let (c, panel) = try movingPanel(bubble: bubble, side: 2, at: above)
        let grip = panel.panelView.grip
        grip.pointer = { [unowned self] _ in self.pointer }
        pointer = NSPoint(x: 500, y: 500)
        grip.mouseDown(with: try mouse(.leftMouseDown, grip))
        pointer = NSPoint(x: 400, y: 500)
        grip.mouseDragged(with: try mouse(.leftMouseDragged, grip))
        let slid = NSRect(x: hyper.midX - 250, y: above.minY, width: 620, height: 520)
        c.apply(.place(frame: slid, side: 2, hop: false))
        XCTAssertEqual(grip.corner, .topLeft)
        events = []
        pointer = NSPoint(x: 399, y: 500)
        grip.mouseDragged(with: try mouse(.leftMouseDragged, grip))
        grip.mouseUp(with: try mouse(.leftMouseUp, grip))
        XCTAssertEqual(events.map(\.json), [
            "{\"done\":false,\"h\":520,\"w\":622}", "{\"done\":true,\"h\":520,\"w\":622}",
        ])
        let last = NSRect(x: slid.minX, y: slid.minY, width: 622, height: 520)
        c.apply(.place(frame: last, side: 2, hop: false))
        XCTAssertEqual(panel.frame, last, "at once: only the reset springs")
        XCTAssertEqual(clock.pending, 0)
        XCTAssertEqual(grip.corner, .topRight)
        c.apply(.close(cause: 0))
    }

    /// 5.3 (R-41; review of PR 1232): a click on the grip that moves less than half a point asks for
    /// nothing, so a panel shown smaller for lack of room never saves that size; out and back does.
    func testAGripClickThatHardlyMovesAsksForNothing() throws {
        let (c, panel) = try movingPanel(
            bubble: makeBubble(), side: 1, at: NSRect(x: offscreen, y: offscreen, width: 420, height: 520))
        let grip = panel.panelView.grip
        grip.pointer = { [unowned self] _ in self.pointer }
        events = []
        pointer = NSPoint(x: 500, y: 500)
        grip.mouseDown(with: try mouse(.leftMouseDown, grip))
        pointer = NSPoint(x: 500.3, y: 500)
        grip.mouseDragged(with: try mouse(.leftMouseDragged, grip))
        grip.mouseUp(with: try mouse(.leftMouseUp, grip))
        XCTAssertEqual(events.map(\.kind), [])
        pointer = NSPoint(x: 500, y: 500)
        grip.mouseDown(with: try mouse(.leftMouseDown, grip))
        for x in [490.0, 500.0] {
            pointer = NSPoint(x: x, y: 500)
            grip.mouseDragged(with: try mouse(.leftMouseDragged, grip))
        }
        grip.mouseUp(with: try mouse(.leftMouseUp, grip))
        XCTAssertEqual(events.map(\.json), [
            "{\"done\":false,\"h\":520,\"w\":430}", "{\"done\":false,\"h\":520,\"w\":420}",
            "{\"done\":true,\"h\":520,\"w\":420}",
        ])
        c.apply(.close(cause: 0))
    }

    /// 5.3: a double-click on the grip reports `grip_reset`, with no bytes and no size (a click
    /// that does not move sends nothing). Rust's place at 420 by 520 then springs there over
    /// 180 ms, reported at once; with Reduce motion it is there at once.
    func testDoubleClickOnGripIsReset() throws {
        for reduced in [false, true] {
            let small = NSRect(x: frame.minX, y: frame.minY, width: 360, height: 400)
            let (c, panel) = try movingPanel(at: small, reduced: reduced)
            let grip = panel.panelView.grip
            grip.mouseDown(with: try mouse(.leftMouseDown, grip))
            grip.mouseUp(with: try mouse(.leftMouseUp, grip))
            grip.mouseDown(with: try mouse(.leftMouseDown, grip, clicks: 2))
            grip.mouseUp(with: try mouse(.leftMouseUp, grip, clicks: 2))
            XCTAssertEqual(events.map(\.kind), [9])
            XCTAssertEqual(events.first?.json, "")
            let reset = NSRect(x: small.minX, y: small.maxY - 520, width: 420, height: 520)
            c.apply(.place(frame: reset, side: 1, hop: false))
            let placed = try XCTUnwrap(object(events.last?.json ?? ""))
            XCTAssertEqual((placed["frame"] as? NSDictionary)?["h"] as? Double, 520)
            if reduced {
                XCTAssertEqual(panel.frame, reset, "Reduce motion: at once")
                XCTAssertEqual(clock.pending, 0)
            } else {
                XCTAssertEqual(panel.frame, small, "it springs from where it was")
                clock.advance(QuickPanelHop.spring / 2)
                XCTAssertNotEqual(panel.frame, small)
                XCTAssertNotEqual(panel.frame, reset)
                clock.advance(QuickPanelHop.spring / 2)
                XCTAssertEqual(panel.frame, reset)
                XCTAssertEqual(clock.pending, 0)
            }
            c.apply(.close(cause: 0))
        }
    }

    /// AC-11 (5.2, #1441): the hop is one step: the panel is on its new side at once, and its content
    /// slides in 16 pt and fades in there over 120 ms. In two halves the second one waited for a timer
    /// that came late, and for 80 to 180 ms the screen showed no panel. Rust's place with `hop` runs
    /// it too, and `placed` goes at its start. The grip's reset springs 180 ms.
    func testHopTimings() throws {
        XCTAssertEqual(QuickPanelHop.into, 0.12)
        XCTAssertEqual(QuickPanelHop.distance, 16)
        XCTAssertEqual(QuickPanelHop.spring, 0.18)
        let right = frame.offsetBy(dx: 524, dy: 0)
        let (c, panel) = try movingPanel(side: 1)
        let timers = clock.delays.count
        c.apply(.place(frame: right, side: 3, hop: true))
        XCTAssertEqual(panel.frame, right, "no time on the old side")
        XCTAssertEqual(events.map(\.kind), [10])
        XCTAssertEqual(object(events[0].json)?["side"] as? String, "up_right")
        let into = try XCTUnwrap(hopMotion(panel))
        XCTAssertEqual(into.duration, QuickPanelHop.into)
        XCTAssertEqual(controlPoints(into.timingFunction), Tokens.Motion.easing)
        XCTAssertEqual(number(part(into, "opacity")?.fromValue), 0.01, "never from nothing, as the opening (#1243)")
        XCTAssertEqual(number(part(into, "opacity")?.toValue), 1)
        XCTAssertEqual(number(part(into, "transform.translation.x")?.fromValue), 16, "from away on the new side")
        XCTAssertEqual(number(part(into, "transform.translation.x")?.toValue), 0)
        XCTAssertEqual(number(part(into, "transform.translation.y")?.fromValue), 0)
        XCTAssertFalse(panel.hasShadow, "none while it fades")
        XCTAssertEqual(Array(clock.delays.dropFirst(timers)), [QuickPanelHop.into], "one timer, its end")
        clock.advance(QuickPanelHop.into)
        XCTAssertNil(hopMotion(panel))
        XCTAssertFalse(c.hopping)
        XCTAssertTrue(panel.hasShadow)
        XCTAssertEqual(clock.pending, 0)
        c.apply(.close(cause: 0))
    }

    /// 5.2 "Drop" (#1441): Hyper let go while the hop still shows, with and without Reduce motion:
    /// `placed` says where the panel is, on its new side, and the hop ends there.
    func testADropDuringAHopSaysWhereThePanelIs() throws {
        for reduced in [false, true] {
            let bubble = makeBubble()
            let (c, panel) = try movingPanel(
                bubble: bubble, geometry: fakeGeometryFunction, reduced: reduced)
            c.setGeometryContext([1, 982, 420, 520, 1, 0, 0, 1512, 913])
            let hyper = bubble.panel.frame
            let right = NSRect(x: hyper.maxX + 18, y: hyper.minY, width: 400, height: 500)
            fakeGeometry = FakeGeometry(hopFrom: 1, frame: right, side: 3)
            let start = NSPoint(x: hyper.midX, y: hyper.midY)
            bubble.pressBegan(at: start)
            bubble.beginDrag()
            bubble.sampleDrag(at: start)
            clock.advance(0.016)
            XCTAssertTrue(c.hopping)
            XCTAssertEqual(panel.frame, right)
            events = []
            bubble.pressEnded(at: start)
            let said = try XCTUnwrap(object(try XCTUnwrap(events.first { $0.kind == 10 }).json))
            XCTAssertEqual(said["side"] as? String, "up_right")
            XCTAssertEqual((said["frame"] as? NSDictionary)?["x"] as? Double, right.minX)
            clock.advance(QuickPanelHop.into)
            XCTAssertFalse(c.hopping)
            XCTAssertNil(hopMotion(panel))
            c.apply(.close(cause: 0))
        }
    }

    /// 5.2, #1235, #1441: a side with no room sends the panel back while its hop still shows: it is in
    /// the last place at once, with one timer, and lands once.
    func testAHopDuringAHopEndsInTheLastPlace() throws {
        let (c, panel) = try movingPanel(side: 1)
        c.apply(.place(frame: frame.offsetBy(dx: 524, dy: 0), side: 3, hop: true))
        clock.advance(QuickPanelHop.into / 2)
        c.apply(.place(frame: frame, side: 1, hop: true))
        XCTAssertEqual(panel.frame, frame)
        XCTAssertEqual(events.compactMap { object($0.json)?["side"] as? String }, ["up_right", "up_left"])
        XCTAssertEqual(clock.pending, 1, "the first hop's end is cancelled")
        clock.advance(QuickPanelHop.into / 2)
        XCTAssertTrue(c.hopping, "the second hop has its whole time")
        XCTAssertFalse(panel.hasShadow)
        clock.advance(QuickPanelHop.into / 2)
        XCTAssertFalse(c.hopping)
        XCTAssertNil(hopMotion(panel))
        XCTAssertTrue(panel.hasShadow)
        XCTAssertEqual(clock.pending, 0)
        c.apply(.close(cause: 0))
    }

    /// AC-11 (5.2, #1243): with Reduce motion the hop is one step: the panel is on its new side at
    /// once and fades in there over 100 ms, with nothing sliding and no timer before it shows. In two
    /// halves the second one waited for a timer that came late.
    func testAReducedHopIsOneStep() throws {
        let right = frame.offsetBy(dx: 524, dy: 0)
        let (c, panel) = try movingPanel(side: 1, reduced: true)
        let timers = clock.delays.count
        c.apply(.place(frame: right, side: 3, hop: true))
        XCTAssertEqual(panel.frame, right, "no time on the old side")
        XCTAssertEqual(events.map(\.kind), [10])
        XCTAssertEqual(object(events[0].json)?["side"] as? String, "up_right")
        let fade = try XCTUnwrap(hopMotion(panel))
        XCTAssertEqual(fade.duration, 0.1)
        XCTAssertEqual(controlPoints(fade.timingFunction), Tokens.Motion.easing)
        XCTAssertEqual(number(part(fade, "opacity")?.fromValue), 0.01)
        XCTAssertEqual(number(part(fade, "opacity")?.toValue), 1)
        XCTAssertNil(part(fade, "transform.translation.x"), "nothing slides")
        XCTAssertNil(part(fade, "transform.translation.y"))
        XCTAssertFalse(panel.hasShadow, "none while it fades")
        XCTAssertEqual(Array(clock.delays.dropFirst(timers)), [0.1], "one timer, its end")
        clock.advance(0.1)
        XCTAssertNil(hopMotion(panel))
        XCTAssertFalse(c.hopping)
        XCTAssertTrue(panel.hasShadow)
        XCTAssertEqual(clock.pending, 0)
        c.apply(.close(cause: 0))
    }

    /// 5.8: after a hop and its 120 ms nothing runs, no animation and no timer, and the panel is
    /// whole again (opaque, its content unmoved, its shadow back). Closed during a hop, it lands
    /// at once and leaves nothing running.
    func testNoAnimationAtRestAfterAHop() throws {
        let (c, panel) = try movingPanel()
        c.apply(.place(frame: frame.offsetBy(dx: 524, dy: 0), side: 3, hop: true))
        XCTAssertFalse(panel.hasShadow, "no shadow left behind while the panel fades")
        clock.advance(1)
        XCTAssertEqual(running(c), [])
        XCTAssertEqual(clock.pending, 0)
        XCTAssertFalse(c.hopping)
        XCTAssertTrue(panel.hasShadow)
        XCTAssertEqual(panel.panelView.layer?.opacity, 1)
        XCTAssertTrue(CATransform3DIsIdentity(panel.panelView.layer?.transform ?? CATransform3DIdentity))

        c.apply(.place(frame: frame, side: 1, hop: true))
        clock.advance(0.04)
        c.apply(.close(cause: 0))
        XCTAssertEqual(clock.pending, 0)
        XCTAssertEqual(running(c), [])
        XCTAssertFalse(c.hopping)
        XCTAssertTrue(panel.hasShadow)
        XCTAssertEqual(panel.frame, frame)
    }

    /// 5.2 (screens): after a screen change the context Swift holds may name screens that are gone,
    /// so no sample calls the geometry function until Rust sends the new one (it does on every
    /// screen change, `mac::bubble_moved`); with the panel closed nothing watches the screens (R-5).
    func testAScreenChangeWaitsForTheNewContext() throws {
        let bubble = makeBubble()
        let (c, _) = try movingPanel(bubble: bubble, geometry: fakeGeometryFunction)
        XCTAssertTrue(c.watchingScreens)
        let context: [Double] = [1, 982, 420, 520, 1, 0, 0, 1512, 913]
        c.setGeometryContext(context)
        fakeGeometry = FakeGeometry()
        let start = NSPoint(x: bubble.panel.frame.midX, y: bubble.panel.frame.midY)
        bubble.pressBegan(at: start)
        bubble.beginDrag()
        bubble.sampleDrag(at: start)
        XCTAssertEqual(fakeGeometry.calls.count, 1)
        NotificationCenter.default.post(
            name: NSApplication.didChangeScreenParametersNotification, object: nil)
        bubble.sampleDrag(at: start)
        XCTAssertEqual(fakeGeometry.calls.count, 1, "the old screens are not used")
        let two: [Double] = [1, 982, 420, 520, 2, 0, 0, 1512, 913, 1512, 0, 1920, 1050]
        c.setGeometryContext(two)
        bubble.sampleDrag(at: start)
        XCTAssertEqual(fakeGeometry.calls.count, 2)
        XCTAssertEqual(fakeGeometry.calls.last?.context, two)
        bubble.pressEnded(at: start)
        c.apply(.close(cause: 0))
        XCTAssertFalse(c.watchingScreens)
    }

    // MARK: #1243: the open, the close and the tabs' motions (5.1, 5.7)

    /// A closed panel, built, whose open and close move, with the test's clock.
    private func showingPanel(
        bubble: BubbleController? = nil, reduced: Bool = false
    ) throws -> (QuickPanelController, QuickPanel) {
        let (c, panel) = try movingPanel(bubble: bubble, reduced: reduced)
        c.apply(.close(cause: 0))
        c.movesOpenAndClose = true
        return (c, panel)
    }

    private func showMotion(_ panel: QuickPanel) -> CAAnimationGroup? {
        panel.panelView.layer?.animation(forKey: QuickPanelShow.key) as? CAAnimationGroup
    }

    private func scales(_ group: CAAnimationGroup) -> [CATransform3D] {
        let part = group.animations?.first { ($0 as? CAPropertyAnimation)?.keyPath == "transform" }
        return ((part as? CAKeyframeAnimation)?.values as? [NSValue])?.map(\.caTransform3DValue) ?? []
    }

    /// AC-11 (5.1, R-32, #1243): the panel opens with its content drawn, in a 180 ms spring from
    /// scale 0.94 with a fade that ends at 120 ms, and is whole and still after it; it closes in
    /// 140 ms, ease-in, to 0.96 with a fade, then is ordered out. With Reduce motion both are a
    /// 100 ms fade with nothing scaled.
    func testOpenAndCloseMotions() throws {
        for reduced in [false, true] {
            let (c, panel) = try showingPanel(reduced: reduced)
            c.apply(.open(model: todoModel, frame: frame, side: 1, parented: false))
            XCTAssertTrue(panel.isVisible)
            XCTAssertEqual(panel.panelView.rowList.rows.count, 8, "its content is in the first frame")
            let opens = try XCTUnwrap(showMotion(panel))
            XCTAssertEqual(opens.duration, reduced ? 0.1 : 0.18)
            XCTAssertEqual(clock.delays.last, opens.duration)
            let fadeIn = try XCTUnwrap(part(opens, "opacity"))
            XCTAssertEqual(fadeIn.duration, reduced ? 0.1 : 0.12)
            XCTAssertEqual(number(fadeIn.fromValue), 0.01, "never from nothing: that was not drawn")
            XCTAssertEqual(number(fadeIn.toValue), 1)
            let grows = scales(opens).map(\.m11)
            if reduced {
                XCTAssertEqual(grows, [], "nothing is scaled")
            } else {
                XCTAssertEqual(try XCTUnwrap(grows.first), 0.94, accuracy: 1e-9)
                XCTAssertEqual(try XCTUnwrap(grows.last), 1, accuracy: 1e-9)
                XCTAssertEqual(grows, grows.sorted(), "it never passes its size")
                let anchor = try XCTUnwrap(panel.panelView.layer?.anchorPoint)
                let first = QuickPanelShow.scaled(
                    0.94, about: NSPoint(x: frame.width, y: 0), in: frame.size, anchor: anchor)
                XCTAssertTrue(
                    try CATransform3DEqualToTransform(XCTUnwrap(scales(opens).first), first),
                    "up and to the left of Hyper, from its bottom right corner")
            }
            XCTAssertFalse(panel.hasShadow, "the shadow does not scale with the content")
            clock.advance(opens.duration)
            XCTAssertEqual(running(c), [])
            XCTAssertEqual(clock.pending, 0)
            XCTAssertTrue(panel.hasShadow)

            c.apply(.close(cause: 0))
            XCTAssertTrue(panel.isVisible, "still on screen while it fades")
            let closes = try XCTUnwrap(showMotion(panel))
            XCTAssertEqual(closes.duration, reduced ? 0.1 : 0.14)
            XCTAssertEqual(clock.delays.last, closes.duration)
            let fadeOut = try XCTUnwrap(part(closes, "opacity"))
            XCTAssertEqual(fadeOut.duration, closes.duration)
            XCTAssertEqual(number(fadeOut.fromValue), 1)
            XCTAssertEqual(number(fadeOut.toValue), 0)
            if reduced {
                XCTAssertTrue(scales(closes).isEmpty, "nothing is scaled")
            } else {
                XCTAssertEqual(scales(closes).map(\.m11), [1, 0.96])
                XCTAssertEqual(
                    controlPoints(closes.timingFunction),
                    controlPoints(CAMediaTimingFunction(name: .easeIn)))
            }
            clock.advance(closes.duration - 0.001)
            XCTAssertTrue(panel.isVisible)
            clock.advance(0.001)
            XCTAssertFalse(panel.isVisible)
            XCTAssertEqual(running(c), [])
            XCTAssertEqual(clock.pending, 0)
            XCTAssertTrue(panel.hasShadow)
            XCTAssertTrue(panel.panelView.takesPointer)
        }
    }

    /// 5.1: it scales from the corner nearest Hyper on each side; straight above or below, from the
    /// place on its edge over Hyper's middle.
    func testItOpensFromTheCornerNearestHyper() {
        let panel = NSRect(x: 100, y: 100, width: 420, height: 520)
        let hyper = NSRect(x: 180, y: 0, width: 96, height: 96)
        let corners: [(UInt8, NSPoint)] = [
            (1, NSPoint(x: 420, y: 0)), (2, NSPoint(x: 128, y: 0)), (3, NSPoint(x: 0, y: 0)),
            (4, NSPoint(x: 420, y: 520)), (5, NSPoint(x: 128, y: 520)), (6, NSPoint(x: 0, y: 520)),
        ]
        for (side, corner) in corners {
            XCTAssertEqual(QuickPanelShow.corner(side: side, panel: panel, hyper: hyper), corner, "side \(side)")
        }
        XCTAssertEqual(QuickPanelShow.corner(side: 2, panel: panel, hyper: nil).x, 210, "no Hyper: its middle")
        // That corner stays where it is while the rest is scaled, wherever the layer's anchor is.
        for anchor in [NSPoint.zero, NSPoint(x: 0.5, y: 0.5)] {
            let corner = NSPoint(x: 420, y: 0)
            let t = QuickPanelShow.scaled(0.94, about: corner, in: panel.size, anchor: anchor)
            let x = corner.x - anchor.x * 420, y = corner.y - anchor.y * 520
            XCTAssertEqual(x * t.m11 + t.m41, x, accuracy: 1e-9)
            XCTAssertEqual(y * t.m22 + t.m42, y, accuracy: 1e-9)
        }
    }

    /// R-5, 5.1: while it fades out the panel is closed for everything but the eye: not Hyper's
    /// child, not watching the screens, no key, no pointer, and no place or focus is taken.
    func testWhileItFadesOutThePanelIsClosed() throws {
        let bubble = makeBubble()
        let (c, panel) = try showingPanel(bubble: bubble)
        open(c, parented: true)
        clock.advance(1)
        c.apply(.focusBox(true))
        events = []
        keyCalls = 0
        c.apply(.close(cause: 0))
        XCTAssertTrue(panel.isVisible)
        XCTAssertFalse(c.shows)
        XCTAssertNil(panel.parent)
        let middle = NSPoint(x: frame.width / 2, y: frame.height / 2)
        XCTAssertNil(panel.panelView.hitTest(middle))
        XCTAssertFalse(c.watchingScreens)
        XCTAssertFalse(panel.canBecomeKey)
        c.apply(.place(frame: frame.offsetBy(dx: 50, dy: 0), side: 3, hop: true))
        c.apply(.focusBox(true))
        XCTAssertFalse(panel.canBecomeKey)
        XCTAssertEqual(keyCalls, 0)
        XCTAssertEqual(panel.frame, frame)
        XCTAssertTrue(events.isEmpty)
        clock.advance(0.14)
        XCTAssertFalse(panel.isVisible)
    }

    /// R-14b, R-11: a card, a Draft or a pill that takes the panel's place never shows beside it:
    /// the close with that cause has no motion, and ends one already fading.
    func testWhatTakesItsPlaceEndsItAtOnce() throws {
        let (c, panel) = try showingPanel()
        for fading in [false, true] {
            open(c)
            clock.advance(1)
            if fading {
                c.apply(.close(cause: 0))
                clock.advance(0.05)
            }
            c.apply(.close(cause: QuickPanelShow.replaced))
            XCTAssertFalse(panel.isVisible)
            XCTAssertEqual(running(c), [])
            XCTAssertEqual(clock.pending, 0)
            XCTAssertTrue(panel.hasShadow)
        }
    }

    /// #1266 with 5.1: the panel closed while key is key until Rust passes the keyboard on, so a paste
    /// asked for during the fade must hear it, or its ⌘V goes to the fading panel.
    func testAFadingPanelStillKeyCountsAsKey() throws {
        let (c, panel) = try showingPanel()
        var key = true
        c.hasKey = { _ in key }
        open(c)
        clock.advance(1)
        c.apply(.close(cause: 0))
        XCTAssertTrue(panel.isVisible, "it fades out")
        XCTAssertFalse(c.shows)
        XCTAssertTrue(c.keyOrWaiting)
        key = false
        XCTAssertFalse(c.keyOrWaiting)
    }

    /// 5.1, 5.4 (review of PR 1149): opened again while it fades out, it stays on screen, starts at
    /// rest, and the fade's end does not order it out.
    func testOpenedAgainWhileItFadesOut() throws {
        let bubble = makeBubble()
        let (c, panel) = try showingPanel(bubble: bubble)
        let list = panel.panelView.rowList
        list.schedule = clock.schedule
        let opens = PanelCommand.open(model: todoModel, frame: frame, side: 1, parented: true)
        c.apply(opens)
        clock.advance(1)
        let mail = try XCTUnwrap(list.row("mail:14"))
        mail.mouseEntered(with: NSEvent())
        clock.advance(1)
        XCTAssertTrue(mail.grown)
        c.apply(.close(cause: 0))
        clock.advance(0.05)
        c.apply(opens)
        XCTAssertTrue(c.shows)
        XCTAssertNotNil(panel.panelView.hitTest(NSPoint(x: frame.width / 2, y: frame.height / 2)))
        XCTAssertTrue(panel.parent === bubble.panel)
        XCTAssertFalse(list.row("mail:14")?.grown ?? true, "nothing grown from the last opening")
        XCTAssertEqual(showMotion(panel)?.duration, 0.18)
        clock.advance(1)
        XCTAssertTrue(panel.isVisible)
        XCTAssertTrue(c.watchingScreens, "turned on again")
        XCTAssertEqual(running(c), [])
        XCTAssertEqual(clock.pending, 0)
        c.apply(.close(cause: 0))
        clock.advance(1)
    }

    /// R-5 (review of #1243): a mail row the pointer enters while the panel fades out leaves no
    /// timer behind, so it does not grow on a hidden panel.
    func testARowEnteredDuringTheFadeDoesNotGrowAfterIt() throws {
        let (c, panel) = try showingPanel()
        let list = panel.panelView.rowList
        list.schedule = clock.schedule
        c.apply(.open(model: todoModel, frame: frame, side: 1, parented: false))
        clock.advance(1)
        c.apply(.close(cause: 0))
        try XCTUnwrap(list.row("mail:14")).mouseEntered(with: NSEvent())
        XCTAssertEqual(clock.pending, 2, "the fade and the row's wait")
        clock.advance(0.15)
        XCTAssertFalse(panel.isVisible)
        XCTAssertEqual(clock.pending, 0)
        clock.advance(1)
        XCTAssertFalse(list.row("mail:14")?.grown ?? true)
    }

    /// 5.1 (review of #1243): a close during the opening, and an opening during the close, start from
    /// how the panel looks at that moment, so nothing jumps; from rest they start whole or at 0.94.
    func testOpenAndCloseTakeOverFromEachOther() throws {
        let (c, panel) = try showingPanel()
        c.presented = { _ in (opacity: 0.6, scale: 0.97) }
        func starts() throws -> (opacity: CGFloat?, scale: CGFloat) {
            let motion = try XCTUnwrap(showMotion(panel))
            let fade = motion.animations?.compactMap { $0 as? CABasicAnimation }.first
            return (fade?.fromValue as? CGFloat, try XCTUnwrap(scales(motion).first).m11)
        }
        func check(_ opacity: CGFloat, _ scale: CGFloat, _ what: String) throws {
            let start = try starts()
            XCTAssertEqual(try XCTUnwrap(start.opacity), opacity, accuracy: 1e-6, what)
            XCTAssertEqual(start.scale, scale, accuracy: 1e-6, what)
        }
        let opens = PanelCommand.open(model: todoModel, frame: frame, side: 1, parented: false)
        c.apply(opens)
        try check(0.01, 0.94, "opened from rest")
        clock.advance(0.03)
        c.apply(.close(cause: 0))
        try check(0.6, 0.97, "closed while it opens")
        clock.advance(0.03)
        c.apply(opens)
        try check(0.6, 0.97, "opened while it closes")
        clock.advance(1)
        XCTAssertTrue(panel.isVisible)
        c.apply(.close(cause: 0))
        try check(1, 1, "closed from rest")
        // Opened again at the very end of the close, when almost nothing of it is left.
        c.presented = { _ in (opacity: 0, scale: 0.96) }
        c.apply(opens)
        try check(0.01, 0.96, "opened as the close ends")
        c.apply(.close(cause: 0))
        try check(0, 0.96, "closed as it starts to open")
        clock.advance(1)
        XCTAssertFalse(panel.isVisible)
        XCTAssertEqual(clock.pending, 0)
    }

    /// AC-11 (5.7, #1243): a switch of tab moves the filled segment from the old one's place and
    /// width to the new one's in a 180 ms spring and cross-fades the content in 120 ms, with no
    /// slide; with Reduce motion the segment fades in 100 ms and the content changes at once.
    /// Neither runs for a model on the same tab, and nothing is left after them.
    func testTabMotions() throws {
        let chat = todo { $0["tab"] = 2 }
        for reduced in [false, true] {
            let (c, _) = try todoPanel(reduced: reduced)
            let view = try XCTUnwrap(c.panel?.panelView)
            let fill = try XCTUnwrap(view.tabFill.layer)
            let old = fill.position
            c.apply(.update(todoModel))
            XCTAssertEqual(running(c), [], "the same tab")
            c.apply(.update(chat))
            XCTAssertEqual(view.tabFill.frame, view.segments[2].frame)
            let moves = try XCTUnwrap(fill.animation(forKey: QuickPanelView.segmentKey))
            XCTAssertNotEqual(running(c), [], "a motion is seen")
            let fades = view.content.layer?.animation(forKey: kCATransition) as? CATransition
            // A frame drawn before the motion begins would show the new tab whole.
            XCTAssertEqual(moves.fillMode, .backwards)
            if reduced {
                XCTAssertEqual((moves as? CABasicAnimation)?.keyPath, "opacity")
                XCTAssertEqual(moves.duration, 0.1)
                XCTAssertNil(fades)
            } else {
                XCTAssertEqual(moves.duration, 0.18)
                let parts = ((moves as? CAAnimationGroup)?.animations ?? []).compactMap { $0 as? CAKeyframeAnimation }
                XCTAssertEqual(parts.map(\.keyPath), ["position", "bounds"])
                XCTAssertEqual((parts.first?.values?.first as? NSValue)?.pointValue, old)
                XCTAssertEqual((parts.first?.values?.last as? NSValue)?.pointValue, fill.position)
                XCTAssertEqual(fades?.type, .fade)
                XCTAssertEqual(fades?.duration, 0.12)
                XCTAssertEqual(fades?.fillMode, .backwards)
            }
            clock.advance(0.18)
            XCTAssertEqual(running(c), [])
            XCTAssertEqual(clock.pending, 0)
            // Closed in the middle of a switch, nothing runs while hidden (R-5).
            c.apply(.update(todoModel))
            c.apply(.close(cause: 0))
            XCTAssertEqual(running(c), [])
            XCTAssertEqual(clock.pending, 0)
        }
    }

    /// #1243 (default, owner may veto): To do's count appearing or going in the same update as a switch
    /// of tab builds the tabs again, so that switch has no motion: the new tab is there at once, and
    /// the next switch moves again.
    func testATabSwitchWithACountComingOrGoingHasNoMotion() throws {
        func counted(_ n: Int?, tab: Int) -> [UInt8] {
            todo {
                (($0["tabs"] as? NSMutableArray)?[0] as? NSMutableDictionary)?["count"] = n.map { $0 as Any } ?? NSNull()
                $0["tab"] = tab
            }
        }
        let (c, _) = try todoPanel(counted(4, tab: 0))
        let view = try XCTUnwrap(c.panel?.panelView)
        for (count, tab) in [(nil, 2), (4, 0)] as [(Int?, Int)] {
            c.apply(.update(counted(count, tab: tab)))
            let what = "count \(String(describing: count)), tab \(tab)"
            XCTAssertNil(view.tabFill.layer?.animation(forKey: QuickPanelView.segmentKey), what)
            XCTAssertNil(view.content.layer?.animation(forKey: kCATransition), what)
            // The new tabs get their places in the layout before the next frame.
            view.layoutSubtreeIfNeeded()
            XCTAssertGreaterThan(view.segments[tab].frame.width, 0, what)
            XCTAssertEqual(view.tabFill.frame, view.segments[tab].frame, what)
        }
        c.apply(.update(counted(4, tab: 2)))
        XCTAssertNotNil(view.tabFill.layer?.animation(forKey: QuickPanelView.segmentKey), "a switch alone moves")
        c.apply(.close(cause: 0))
    }
}

/// What the fake geometry function was asked and what it answers: a C function captures nothing,
/// so both live here. Tests run on the main thread, one at a time.
nonisolated(unsafe) var fakeGeometry = FakeGeometry()

struct FakeGeometry {
    struct Call {
        var context: [Double]
        var hyper: NSRect
        var panel: NSRect
        var side: UInt8
        var now: Double
        var lastHop: Double
    }
    var calls: [Call] = []
    /// While the panel is on this side it goes to `frame` on `side`: a hop, or with the same side a
    /// slide or a shrink; otherwise "no change".
    var hopFrom: UInt8 = 0
    var frame = NSRect.zero
    var side: UInt8 = 0
}

/// Stands in for Rust's `quick_panel::panel_geometry` (interface.md, "The geometry function").
func fakeGeometryFunction(
    _ context: UnsafePointer<Double>?, _ count: Int,
    _ hx: Double, _ hy: Double, _ hw: Double, _ hh: Double,
    _ px: Double, _ py: Double, _ pw: Double, _ ph: Double,
    _ side: UInt8, _ now: Double, _ lastHop: Double,
    _ outFrame: UnsafeMutablePointer<Double>?, _ outSide: UnsafeMutablePointer<UInt8>?
) -> UInt8 {
    fakeGeometry.calls.append(FakeGeometry.Call(
        context: context.map { Array(UnsafeBufferPointer(start: $0, count: count)) } ?? [],
        hyper: NSRect(x: hx, y: hy, width: hw, height: hh),
        panel: NSRect(x: px, y: py, width: pw, height: ph), side: side, now: now, lastHop: lastHop))
    guard side == fakeGeometry.hopFrom, let outFrame, let outSide else { return 0 }
    let f = fakeGeometry.frame
    outFrame[0] = f.minX
    outFrame[1] = f.minY
    outFrame[2] = f.width
    outFrame[3] = f.height
    outSide.pointee = fakeGeometry.side
    return fakeGeometry.side == side ? 1 : 2
}

/// The test's own time for the row list: timers and the ends of animations run only when the test
/// advances it, in order.
@MainActor
final class ManualClock {
    private(set) var now: TimeInterval = 0
    /// Every delay asked for, in order.
    private(set) var delays: [TimeInterval] = []
    private var timers: [(at: TimeInterval, n: Int, work: @MainActor () -> Void)] = []
    private var count = 0
    /// Timers not yet run nor cancelled.
    var pending: Int { timers.count }

    var schedule: QuickPanelSchedule {
        { [unowned self] delay, work in
            self.count += 1
            let n = self.count
            self.delays.append(delay)
            self.timers.append((self.now + delay, n, work))
            return { [weak self] in self?.timers.removeAll { $0.n == n } }
        }
    }

    func advance(_ seconds: TimeInterval) {
        let end = now + seconds
        while let next = timers.filter({ $0.at <= end + 1e-9 }).min(by: { ($0.at, $0.n) < ($1.at, $1.n) }) {
            timers.removeAll { $0.n == next.n }
            now = max(now, next.at)
            next.work()
        }
        now = end
    }
}
