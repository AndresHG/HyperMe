// Spec 1049, AC-11 (To do's part): the quick panel rendered offscreen on To do with content, empty,
// and with a grown mail row, at the default size (420 by 520) and the smallest (360 by 400),
// against reference images (compared as OffscreenRender.swift compares; drawn by AppKit's
// `cacheDisplay`, the panel being a tree of views). The panel's material is drawn as a flat colour
// (the pill's background), since an `NSVisualEffectView` does not render offscreen faithfully; the
// live captures of AC-12 hold the real material. As for the bubble, the references are made on the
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

    private static let sizes: [(name: String, size: CGSize)] = [
        ("420x520", CGSize(width: 420, height: 520)), ("360x400", CGSize(width: 360, height: 400)),
    ]

    private static func cases() throws -> [(name: String, model: [UInt8])] {
        [
            ("todo", try todo()),
            ("todo-empty", try todo {
                $0["rows"] = NSArray()
                for key in ["more", "done_line", "selected", "offer"] { $0[key] = NSNull() }
                ($0["tabs"] as? NSArray)?.firstObject.map { ($0 as? NSMutableDictionary)?["count"] = 0 }
            }),
            // The mail row grown, as when the keys select it (5.6).
            ("todo-mail-grown", try todo { $0["selected"] = "mail:14" }),
            // The panel keys let go ("Click to choose") and the red error line (5.4, 7.6).
            ("todo-released-note", try todo {
                $0["held"] = false
                $0["note"] = "Couldn't reach Gmail. Check the connection and try again; the list "
                    + "shows what it had the last time it was read."
            }),
        ]
    }

    /// The panel opened off every screen at `size` with `model` drawn, every row's motion ended.
    private func render(_ model: [UInt8], size: CGSize) throws -> CGImage {
        _ = NSApplication.shared
        let c = QuickPanelController(emit: { _, _ in }, geometry: nil, bubble: { nil })
        let frame = NSRect(origin: NSPoint(x: -20_000, y: -20_000), size: size)
        c.apply(.open(model: try Self.golden("v1-empty.json"), frame: frame, side: 1, parented: false))
        let panel = try XCTUnwrap(c.panel)
        let view = panel.panelView
        view.rowList.reduceMotion = { false }
        // No timer: the render is the state each change settles in.
        view.rowList.schedule = { _, _ in {} }
        c.apply(.update(model))
        panel.contentView?.layoutSubtreeIfNeeded()
        panel.displayIfNeeded()
        layerTree(try XCTUnwrap(view.layer)).forEach { $0.removeAllAnimations() }
        // AppKit's own drawing of the view tree, at 2x whatever the screen: CARenderer on the
        // view's layer draws image views' contents upside down.
        let rep = try XCTUnwrap(NSBitmapImageRep(
            bitmapDataPlanes: nil, pixelsWide: Int(size.width * OffscreenRender.scale),
            pixelsHigh: Int(size.height * OffscreenRender.scale), bitsPerSample: 8, samplesPerPixel: 4,
            hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0))
        rep.size = size
        view.cacheDisplay(in: view.bounds, to: rep)
        c.apply(.close(cause: 0))
        return try XCTUnwrap(rep.cgImage)
    }

    /// AC-11: each To do state at each size matches its reference within the tolerance.
    func testEachTodoStateMatchesItsReference() throws {
        var worst = (0.0, "")
        defer { print("Quick panel renders: largest difference \(worst.0 * 100)% of pixels (\(worst.1))") }
        for c in try Self.cases() {
            for s in Self.sizes {
                let name = "panel-\(c.name)-\(s.name).png"
                let image = try render(c.model, size: s.size)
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
}
