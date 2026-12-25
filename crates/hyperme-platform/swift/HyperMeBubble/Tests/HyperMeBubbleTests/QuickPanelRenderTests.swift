// Spec 1049, AC-11 (To do's, Dictations' and Chat's parts): the quick panel rendered offscreen on To
// do with content, empty, with a grown mail row, the offer in its row's note place, the error line
// with Retry, and with a mail row selected under Reduce motion; on Dictations with content, empty,
// and a failed dictation with Retry selected; on Chat with a thread, empty, an answer streaming and a
// failed answer with the ask's Retry; slice 6: the grip in each corner and a hop's start, middle and
// end; at the default size (420 by 520) and the smallest (360 by 400),
// against reference images (compared as OffscreenRender.swift compares; drawn by AppKit's
// `cacheDisplay`, the panel being a tree of views). The panel is flat, in the web sheet's colours
// (7.3), so an offscreen render has the colours the screen has; its shadow is only on screen. As for
// the bubble, the references are made on the
// CI runner by the "Approve images" workflow (`HYPER_RECORD=1 swift test --filter RenderTests`),
// never on a developer's Mac (spec 671, R-25), and each render is listed in
// Tests/HyperReferences/renders.txt.
import AppKit
import QuartzCore
import XCTest

@testable import HyperMeBubble

@MainActor
final class QuickPanelRenderTests: XCTestCase {
    private static let folder = URL(fileURLWithPath: #filePath)
        .deletingLastPathComponent().appendingPathComponent("panel-model")

    private static func golden(_ name: String) throws -> [UInt8] {
        Array(try Data(contentsOf: folder.appendingPathComponent(name)))
    }

    /// To do's golden model with `edit` applied to its JSON object.
    private static func todo(_ edit: (NSMutableDictionary) -> Void = { _ in }) throws -> [UInt8] {
        let object = try XCTUnwrap(JSONSerialization.jsonObject(
            with: Data(golden("v1-todo.json")), options: [.mutableContainers]) as? NSMutableDictionary)
        edit(object)
        return Array(try JSONSerialization.data(withJSONObject: object))
    }

    /// Dictations' golden model with `edit` applied to its JSON object.
    private static func dictations(_ edit: (NSMutableDictionary) -> Void = { _ in }) throws -> [UInt8] {
        let object = try XCTUnwrap(JSONSerialization.jsonObject(
            with: Data(golden("v1-dictations.json")), options: [.mutableContainers]) as? NSMutableDictionary)
        edit(object)
        return Array(try JSONSerialization.data(withJSONObject: object))
    }

    /// A golden model of `name` with `edit` applied to its JSON object.
    private static func model(_ name: String, _ edit: (NSMutableDictionary) -> Void = { _ in }) throws -> [UInt8] {
        let object = try XCTUnwrap(JSONSerialization.jsonObject(
            with: Data(golden(name)), options: [.mutableContainers]) as? NSMutableDictionary)
        edit(object)
        return Array(try JSONSerialization.data(withJSONObject: object))
    }

    private static let sizes: [(name: String, size: CGSize)] = [
        ("420x520", CGSize(width: 420, height: 520)), ("360x400", CGSize(width: 360, height: 400)),
    ]

    /// To do with nothing to do.
    private static func emptyTodo() throws -> [UInt8] {
        try todo {
            $0["rows"] = NSArray()
            for key in ["more", "done_line", "selected", "offer"] { $0[key] = NSNull() }
            ($0["tabs"] as? NSArray)?.firstObject.map { ($0 as? NSMutableDictionary)?["count"] = NSNull() }
        }
    }

    /// The cases drawn with Reduce motion off: each looks different from the others.
    private static func cases() throws -> [(name: String, model: [UInt8])] {
        [
            ("todo", try todo()),
            // Nothing to do: Rust sends no count (5.7, "only when there is a number").
            ("todo-empty", try emptyTodo()),
            // Two to-dos put off below the thin line, and one above grown to show Remind me later
            // (specs/1291-alerts, AC-15).
            ("todo-put-off", try model("v1-todo-put-off.json") {
                for key in ["remind", "pick"] { $0[key] = NSNull() }
                $0["selected"] = "task:12"
                ($0["ask"] as? NSMutableDictionary)?.addEntries(from: ["placeholder": "Ask Hyper", "line": ""])
            }),
            // The mail row grown, as when the keys select it (5.6).
            ("todo-mail-grown", try todo { $0["selected"] = "mail:14" }),
            // The GitHub offer in its row's note place (5.6), on its own: nothing selected and ↵
            // not yet able to answer it.
            ("todo-offer", try todo {
                $0["selected"] = NSNull()
                ($0["offer"] as? NSMutableDictionary)?["keys"] = false
            }),
            // To do could not be read: the red line with Retry at its end, no rows and no empty
            // line, the keys held (7.6, frame C).
            ("todo-note-retry", try todo {
                $0["rows"] = NSMutableArray()
                $0["selected"] = NSNull()
                $0["more"] = NSNull()
                $0["done_line"] = NSNull()
                (($0["tabs"] as? NSArray)?[0] as? NSMutableDictionary)?["count"] = NSNull()
                $0["note"] = "Couldn't read your to-do list."
                $0["retry"] = true
            }),
            // The panel keys let go ("Click to choose") and a failed action's red line, whole at
            // 360 pt, with no Retry (5.4, 7.6).
            ("todo-released-note", try todo {
                $0["held"] = false
                $0["note"] = "Couldn't reach Gmail. Showing the last list."
            }),
            // Dictations (5.7): one line each, the long one cut with "…", the time on the right,
            // the newest selected, "Copied" after its click.
            ("dictations", try dictations()),
            // No dictations: spec 391 R-22's line.
            ("dictations-empty", try dictations {
                $0["rows"] = NSArray()
                $0["selected"] = NSNull()
                $0["info"] = NSNull()
            }),
            // A failed dictation, selected: its words in the warning orange, with Retry.
            ("dictations-failed", try dictations {
                $0["rows"] = NSArray(array: [($0["rows"] as? NSArray)?.lastObject].compactMap { $0 })
                $0["selected"] = "dictation:39"
                $0["info"] = NSNull()
            }),
            // Chat (5.7): a thread opened at its newest turn, a link drawn as a link, a mail turn's
            // address as plain text, "Older chats in HyperMe" and New, "Copied" after a click.
            ("chat", try model("v1-chat.json") { $0["info"] = "Copied" }),
            // No chats yet: spec 391 R-22's line.
            ("chat-empty", try model("v1-chat-empty.json")),
            // A question answered as it streams, "Writing…" under the box: no New.
            ("chat-streaming", try model("v1-chat-streaming.json") {
                ($0["ask"] as? NSMutableDictionary)?["line"] = "Writing…"
            }),
            // A failed answer in the warning colour, and the ask's red line with Retry.
            ("chat-failed", try model("v1-chat.json") {
                let turns = ($0["chat"] as? NSMutableDictionary)?["turns"] as? NSMutableArray
                turns?.add([
                    "id": "turn:9", "question": "And what changed since last week?",
                    "answer": "The model did not answer in time.", "state": "failed", "links": [], "plain": false,
                ] as NSDictionary)
                $0["note"] = "The question could not be sent."
                $0["retry"] = true
            }),
            // A question with no words back yet: a done turn, then "Thinking…" in the secondary
            // colour, and no New while it runs (Rust's streaming file, its pending turn not yet
            // answered).
            ("chat-thinking", try model("v1-chat-streaming.json") {
                let turns = ($0["chat"] as? NSMutableDictionary)?["turns"] as? NSMutableArray
                turns?.removeObject(at: 1)
                (turns?.lastObject as? NSMutableDictionary)?.addEntries(from: ["answer": NSNull(), "state": "thinking"])
                ($0["ask"] as? NSMutableDictionary)?.addEntries(from: ["phase": "working", "line": ""])
            }),
            // The ask box listening to a dictation (5.5, Q-7): "Listening…" under the empty box.
            ("chat-listening", try model("v1-chat.json") {
                ($0["ask"] as? NSMutableDictionary)?.addEntries(from: [
                    "phase": "listening", "line": "Listening…", "text": "", "caret": 0,
                ])
                $0["info"] = NSNull()
            }),
            // A mail thread's turn (spec 381 R-27): its address in plain text, never a link, under
            // a turn whose link is drawn as one.
            ("chat-mail", try model("v1-chat.json") {
                let turns = ($0["chat"] as? NSMutableDictionary)?["turns"] as? NSMutableArray
                turns?.replaceObject(at: 1, with: [
                    "id": "turn:33", "question": "Summarise the thread with Sam",
                    "answer": "Sam asks to move lunch to Thursday at 13:00; the thread is at https://mail.google.com/mail/u/0/#inbox/1.",
                    "state": "done", "links": [], "plain": true,
                ] as NSDictionary)
                $0["info"] = NSNull()
            }),
        ]
    }

    /// AC-11 with Reduce motion (R-14, 5.6, 5.8): To do drawn, then the mail row selected, and the
    /// frame taken at once, before any timer or animation runs: the row is already fully grown.
    private static let reduceMotion = "todo-reduce-motion"

    /// Every render, `before` drawn first when there is one.
    private static func renders() throws
        -> [(name: String, model: [UInt8], before: [UInt8]?, reduced: Bool, cursor: Bool)]
    {
        try cases().map { ($0.name, $0.model, nil, false, false) } + [
            (reduceMotion, try todo { $0["selected"] = "mail:14" }, try todo(), true, false),
            // #1329, AC-5: the cursor in the box, with its ring.
            ("todo-ask-cursor", try todo {
                ($0["ask"] as? NSMutableDictionary)?.addEntries(from: ["text": "And on Friday?", "caret": 14])
            }, nil, false, true),
            // Three lines typed, all of them shown and clear of the microphone.
            ("todo-ask-lines", try todo {
                let text = Array(repeating: "And what is left for Friday?", count: 5).joined(separator: " ")
                ($0["ask"] as? NSMutableDictionary)?.addEntries(from: ["text": text, "caret": text.count])
            }, nil, false, true),
            // What a click on the microphone gives: the ring, the red glyph and the line together.
            ("todo-ask-listening", try todo {
                ($0["ask"] as? NSMutableDictionary)?.addEntries(from: ["phase": "listening", "line": "Listening…"])
            }, nil, false, true),
        ]
    }

    /// The panel opened off every screen at `size` with `model` drawn (after `before`, when given),
    /// with Reduce motion `reduced`; no timer runs, so the image is the state the change leaves at
    /// once. `seen` gets the view the image is of, while the panel is still open.
    private func render(
        _ model: [UInt8], size: CGSize, before: [UInt8]? = nil, reduced: Bool = false, side: UInt8 = 1,
        cursor: Bool = false, seen: (QuickPanelView) throws -> Void = { _ in }
    ) throws -> CGImage {
        _ = NSApplication.shared
        let c = kept(QuickPanelController(emit: { _, _ in }, geometry: nil, bubble: { nil }))
        c.takeKey = { _ in }
        c.movesOpenAndClose = false
        let frame = NSRect(origin: NSPoint(x: -20_000, y: -20_000), size: size)
        c.apply(.open(model: try Self.golden("v1-empty.json"), frame: frame, side: side, parented: false))
        let panel = try XCTUnwrap(c.panel)
        let view = panel.panelView
        view.rowList.reduceMotion = { reduced }
        // No timer: the render is the state each change settles in.
        view.rowList.schedule = { _, _ in {} }
        if let before {
            c.apply(.update(before))
            panel.contentView?.layoutSubtreeIfNeeded()
        }
        c.apply(.update(model))
        if cursor {
            c.apply(.focusBox(true))
            // The caret blinks: it is not in the image.
            (view.askField.currentEditor() as? NSTextView)?.insertionPointColor = .clear
        }
        panel.contentView?.layoutSubtreeIfNeeded()
        panel.displayIfNeeded()
        layerTree(try XCTUnwrap(view.layer)).forEach { $0.removeAllAnimations() }
        // AppKit's own drawing of the view tree, at 2x whatever the screen: CARenderer on the
        // view's layer draws image views' contents upside down.
        func drawn() throws -> NSBitmapImageRep {
            let rep = try XCTUnwrap(NSBitmapImageRep(
                bitmapDataPlanes: nil, pixelsWide: Int(size.width * OffscreenRender.scale),
                pixelsHigh: Int(size.height * OffscreenRender.scale), bitsPerSample: 8, samplesPerPixel: 4,
                hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0))
            rep.size = size
            view.cacheDisplay(in: view.bounds, to: rep)
            return rep
        }
        // The image is the second drawing: hidden after a first one, the inner views stay out of it;
        // hidden before any, the labels still came out twice (run 51733878450; why is not known).
        _ = try drawn()
        Self.paintTextOnce(view)
        let rep = try drawn()
        try seen(view)
        c.apply(.close(cause: 0))
        return try XCTUnwrap(rep.cgImage)
    }

    /// AppKit's `cacheDisplay` paints a label's text twice (#1501): the label paints it, and so does
    /// a view of AppKit's own inside it, so text of 55% comes out at 80%. The screen has it once.
    /// Those inner views are hidden for the image, a button's title being such a label too; the box
    /// that has the cursor keeps its editor.
    private static func paintTextOnce(_ view: NSView) {
        for part in view.subviews {
            if let label = part as? NSTextField, label.currentEditor() == nil {
                label.subviews.forEach { $0.isHidden = true }
            } else {
                paintTextOnce(part)
            }
        }
    }

    /// `color` drawn over the grey `under` (0 to 1), as a level of 255.
    private static func level(_ color: NSColor, over under: CGFloat) -> Int {
        Int(((color.redComponent * color.alphaComponent + under * (1 - color.alphaComponent)) * 255).rounded())
    }

    /// AC-11, #1501: a row's title and the grey texts (a label, a button's title, the ask box's
    /// placeholder) are drawn in their token's colour, not a lighter one: the brightest pixel in
    /// each one's place is the token over what is behind it.
    func testTheTextHasItsTokensColour() throws {
        var places: [(name: String, rect: CGRect)] = []
        let image = try render(try Self.todo(), size: Self.sizes[0].size) { view in
            let sprint = try XCTUnwrap(view.rowList.row("task:16"))
            let review = try XCTUnwrap(view.rowList.row("waiting:connector:gmail")?.buttons["review"])
            for (name, part) in [
                ("title", sprint.titleLabel), ("note", sprint.noteLabel), ("button", review),
                ("placeholder", view.askField),
            ] as [(String, NSView)] {
                let r = part.convert(part.bounds, to: view)
                places.append((name, CGRect(
                    x: r.minX, y: view.isFlipped ? r.minY : view.bounds.height - r.maxY,
                    width: r.width, height: r.height)))
            }
        }
        let panel = Tokens.Color.contentBg.redComponent
        let box = CGFloat(Self.level(Tokens.Color.fill, over: panel)) / 255
        let want = [
            "title": Self.level(Tokens.Color.label, over: panel),
            "note": Self.level(Tokens.Color.labelSecondary, over: panel),
            "button": Self.level(Tokens.Color.labelSecondary, over: panel),
            "placeholder": Self.level(Tokens.Color.labelSecondary, over: box),
        ]
        let pixels = OffscreenRender.pixels(image)
        for (name, rect) in places {
            let r = rect.applying(.init(scaleX: OffscreenRender.scale, y: OffscreenRender.scale))
                .integral.intersection(CGRect(x: 0, y: 0, width: image.width, height: image.height))
            var brightest = 0
            for y in Int(r.minY)..<Int(r.maxY) {
                for x in Int(r.minX)..<Int(r.maxX) {
                    brightest = max(brightest, Int(pixels[(y * image.width + x) * 4]))
                }
            }
            XCTAssertEqual(Double(brightest), Double(try XCTUnwrap(want[name])), accuracy: 6, name)
        }
    }

    /// AC-11: each To do state at each size matches its reference within the tolerance.
    func testEachTodoStateMatchesItsReference() throws {
        var worst = (0.0, "")
        defer { print("Quick panel renders: largest difference \(worst.0 * 100)% of pixels (\(worst.1))") }
        for c in try Self.renders() {
            for s in Self.sizes {
                let name = "panel-\(c.name)-\(s.name).png"
                let image = try render(c.model, size: s.size, before: c.before, reduced: c.reduced, cursor: c.cursor)
                try OffscreenRender.writeOut(image, name)
                if OffscreenRender.record {
                    try OffscreenRender.write(image, reference: name)
                    continue
                }
                let off = OffscreenRender.difference(image, try OffscreenRender.reference(name))
                OffscreenRender.compared(name, with: name, difference: off)
                if off > worst.0 { worst = (off, name) }
                XCTAssertLessThanOrEqual(off, OffscreenRender.pixelTolerance, "\(name): \(off * 100)% of pixels differ")
            }
        }
    }

    /// The share of a corner's pixels that may differ. The grip draws 18% of its corner,
    /// and 0.01% of the panel: over the whole image, a missing one is within the tolerance.
    private static let cornerTolerance = 0.02

    /// The largest difference in any of the panel's four corners, each the grip's own square.
    private func cornerDifference(_ a: CGImage, _ b: CGImage) throws -> Double {
        let side = QuickPanelGrip.size * OffscreenRender.scale
        let (right, bottom) = (CGFloat(a.width) - side, CGFloat(a.height) - side)
        return try [(0, 0), (right, 0), (0, bottom), (right, bottom)].map { x, y in
            let corner = CGRect(x: x, y: y, width: side, height: side)
            return OffscreenRender.difference(
                try XCTUnwrap(a.cropping(to: corner)), try XCTUnwrap(b.cropping(to: corner)))
        }.max() ?? 1
    }

    /// Compares `image` with its reference `name`, whole and corner by corner, or records it
    /// (`HYPER_RECORD=1`, on the runner).
    private func check(_ image: CGImage, _ name: String) throws {
        try OffscreenRender.writeOut(image, name)
        if OffscreenRender.record {
            try OffscreenRender.write(image, reference: name)
            return
        }
        let reference = try OffscreenRender.reference(name)
        let off = OffscreenRender.difference(image, reference)
        OffscreenRender.compared(name, with: name, difference: off)
        XCTAssertLessThanOrEqual(off, OffscreenRender.pixelTolerance, "\(name): \(off * 100)% of pixels differ")
        let corner = try cornerDifference(image, reference)
        XCTAssertLessThanOrEqual(corner, Self.cornerTolerance, "\(name): \(corner * 100)% of a corner differs")
    }

    // MARK: Slice 6: the grip and the hop (AC-11, 5.2, 5.3)

    /// The grip's four corners, by the side that puts it there (Hyper's far corner, R-38).
    private static let gripSides: [(name: String, side: UInt8)] = [
        ("top-left", 1), ("top-right", 3), ("bottom-left", 4), ("bottom-right", 6),
    ]

    /// A hop from Hyper's up-left to its up-right, on the new side all along (#1441): its start (a
    /// quarter in), middle (halfway in) and end (at rest).
    private static let hopTimes: [(name: String, t: TimeInterval)] = [
        ("start", QuickPanelHop.into / 4), ("middle", QuickPanelHop.into / 2), ("end", QuickPanelHop.into),
    ]

    /// The hop at `t` as the screen shows it: the panel at rest on its new side, drawn at the
    /// hop's opacity and moved away from Hyper inside the panel's own window, which clips it.
    private func hopFrame(_ t: TimeInterval, size: CGSize) throws -> CGImage {
        let look = QuickPanelHop.look(at: t)
        let side: UInt8 = 3
        let image = try render(try Self.todo(), size: size, side: side)
        let away = QuickPanelHop.away(from: 1, to: 3, on: side)
        let context = try XCTUnwrap(CGContext(
            data: nil, width: image.width, height: image.height, bitsPerComponent: 8, bytesPerRow: 0,
            space: image.colorSpace ?? CGColorSpaceCreateDeviceRGB(),
            bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue))
        context.setAlpha(look.opacity)
        let s = OffscreenRender.scale
        context.draw(image, in: CGRect(
            x: away.dx * look.distance * s, y: away.dy * look.distance * s,
            width: CGFloat(image.width), height: CGFloat(image.height)))
        return try XCTUnwrap(context.makeImage())
    }

    /// AC-11 (5.3, 5.2): the grip in each corner (on To do with nothing to do) and a hop's start,
    /// middle and end (on To do), at the default and smallest sizes, against their references;
    /// at each size every one of them looks different from the others, the grips by their corners.
    func testTheGripAndTheHopMatchTheirReferences() throws {
        for s in Self.sizes {
            var images: [(name: String, image: CGImage)] = []
            for g in Self.gripSides {
                images.append(("panel-grip-\(g.name)-\(s.name).png", try render(try Self.emptyTodo(), size: s.size, side: g.side)))
            }
            for h in Self.hopTimes {
                images.append(("panel-hop-\(h.name)-\(s.name).png", try hopFrame(h.t, size: s.size)))
            }
            for i in images.indices {
                try check(images[i].image, images[i].name)
                for j in images.indices where j > i {
                    let whole = OffscreenRender.difference(images[i].image, images[j].image)
                    let corner = try cornerDifference(images[i].image, images[j].image)
                    XCTAssertTrue(
                        whole > OffscreenRender.pixelTolerance || corner > Self.cornerTolerance,
                        "\(images[i].name) and \(images[j].name): \(whole), corner \(corner)")
                }
            }
        }
    }

    /// AC-11: the states look different from each other at each size (a row list that drew
    /// nothing, or a mail row that never grew, fails here without any reference).
    func testTheTodoStatesLookDifferent() throws {
        let cases = try Self.cases()
        for s in Self.sizes {
            let images = try cases.map { try render($0.model, size: s.size) }
            for i in images.indices {
                for j in images.indices where j > i {
                    XCTAssertGreaterThan(
                        OffscreenRender.difference(images[i], images[j]), OffscreenRender.pixelTolerance,
                        "\(cases[i].name) and \(cases[j].name) at \(s.name)")
                }
            }
        }
    }

    /// AC-11 with Reduce motion (R-14): the frame taken right after the mail row is selected shows
    /// it as fully grown as the settled grown row, and not as the list before the selection.
    func testUnderReduceMotionTheSelectedMailRowIsGrownAtOnce() throws {
        let grown = try Self.todo { $0["selected"] = "mail:14" }
        for s in Self.sizes {
            let reduced = try render(grown, size: s.size, before: try Self.todo(), reduced: true)
            let settled = try render(grown, size: s.size)
            let plain = try render(try Self.todo(), size: s.size)
            XCTAssertLessThanOrEqual(
                OffscreenRender.difference(reduced, settled), OffscreenRender.pixelTolerance,
                "at \(s.name) the row is fully grown at once")
            XCTAssertGreaterThan(
                OffscreenRender.difference(reduced, plain), OffscreenRender.pixelTolerance,
                "at \(s.name) the selection grew the row")
        }
    }
}
