// The quick panel's controller (spec 1049, interface.md): applies Rust's commands, holds them
// during a drag of Hyper, and reports the panel's events. Nothing is built before the first open,
// and nothing runs while the panel is hidden (R-5).
import AppKit

/// A command from Rust (`hm_panel_*`). Frames are AppKit screen points, bottom-left origin.
enum PanelCommand {
    case open(model: [UInt8], frame: NSRect, side: UInt8, parented: Bool)
    case update([UInt8])
    case place(frame: NSRect, side: UInt8, hop: Bool)
    case close(cause: UInt8)
    case focusBox(Bool)
}

/// The event kinds of interface.md, "Events, Swift to Rust".
enum PanelEventKind: UInt8 {
    case intent = 1, tab, askEdited, askSubmit, askFocus, askRelease, pointerOver, resized,
        gripReset, placed, dismissed, askEscape
}

/// A side's name in `placed`, by the byte `hm_bubble_set_sheet_open` uses (1 to 6).
let panelSideNames = ["up_left", "above", "up_right", "down_left", "below", "down_right"]

private struct TabEvent: Encodable { let n: Int }
private struct IntentEvent: Encodable {
    let rowId: String
    let action: String
    private enum CodingKeys: String, CodingKey { case rowId = "row_id", action }
}
private struct PointerOverEvent: Encodable { let over: Bool }
private struct AskEditedEvent: Encodable {
    let text: String
    /// A UTF-16 offset in `text`.
    let caret: Int
}
private struct AskSubmitEvent: Encodable {
    let text: String
    let isRepeat: Bool
    private enum CodingKeys: String, CodingKey { case text, isRepeat = "repeat" }
}
private struct PlacedFrame: Encodable { let x, y, w, h: Double }
private struct PlacedEvent: Encodable {
    let frame: PlacedFrame
    let side: String
}

@MainActor
final class QuickPanelController {
    /// The panel, built on the first open and kept (ordered out) after a close.
    private(set) var panel: QuickPanel?
    private(set) var model: PanelModel?
    /// Rust's geometry context, as last sent (interface.md, "The geometry function").
    private(set) var geometryContext: [Double] = []
    /// Rust's geometry function. Slice 2 only keeps it: slice 6 calls it once per sample of
    /// Hyper's drag (`BubbleController.sampleDrag`), with `geometryContext`, to hop or shrink.
    let geometry: HmPanelGeometry?
    /// Takes the keyboard without activating HyperMe (a non-activating panel), on Rust's
    /// `focus_box(true)` only. Giving it back is Rust's `pass_key_on` (`give_keyboard_back`),
    /// after `focus_box(false)` lets go. Tests replace it, so a test never takes the keyboard
    /// from the app the user types in.
    var takeKey: @MainActor (QuickPanel) -> Void = { $0.makeKey() }

    private let emitBytes: (UInt8, [UInt8]) -> Void
    private let bubble: @MainActor () -> BubbleController?
    /// Commands that came during a drag of Hyper, run in order after the drop (5.2, AC-6a).
    private var pending: [PanelCommand] = []
    /// The global mouse-down monitor, only while the panel shows.
    private var outside: Any?
    var watchingOutside: Bool { outside != nil }
    /// The press on the ask box, seen before AppKit dispatches it (`pressedInPanel`).
    private var presses: Any?
    var watchingPresses: Bool { presses != nil }
    /// Set while Swift itself moves the keyboard away, so that is not reported as `ask_release`.
    private var releasing = false

    init(
        emit: @escaping (UInt8, [UInt8]) -> Void, geometry: HmPanelGeometry?,
        bubble: @escaping @MainActor () -> BubbleController? = { sharedController }
    ) {
        emitBytes = emit
        self.geometry = geometry
        self.bubble = bubble
    }

    func setGeometryContext(_ values: [Double]) { geometryContext = values }

    // MARK: Commands

    func apply(_ command: PanelCommand) {
        if let bubble = bubble(), bubble.dragging {
            // A place during a drag is dropped, as Hyper's own are (#518); the rest waits.
            if case .place = command { return }
            pending.append(command)
            bubble.onDrop = { [weak self] in self?.dropped() }
            return
        }
        switch command {
        case .open(let bytes, let frame, let side, let parented):
            guard valid(frame, side), let model = try? PanelModel.decode(bytes) else { return }
            open(model, frame: frame, side: side, parented: parented)
        case .update(let bytes):
            guard let panel, let model = try? PanelModel.decode(bytes) else { return }
            self.model = model
            panel.panelView.draw(model)
        case .place(let frame, let side, _):
            // `hop` drives section 5.2's hop motion, which slice 6 adds.
            guard let panel, panel.isVisible, valid(frame, side) else { return }
            panel.setFrame(frame, display: true)
            emitPlaced(side)
        case .close:
            close()
        case .focusBox(let on):
            guard let panel, panel.isVisible else { return }
            focusBox(on, panel)
        }
    }

    private func dropped() {
        bubble()?.onDrop = nil
        let queued = pending
        pending = []
        queued.forEach(apply)
    }

    private func valid(_ frame: NSRect, _ side: UInt8) -> Bool {
        (1...6).contains(side) && frame.origin.x.isFinite && frame.origin.y.isFinite
            && frame.width.isFinite && frame.height.isFinite && frame.width > 0 && frame.height > 0
    }

    private func open(_ model: PanelModel, frame: NSRect, side: UInt8, parented: Bool) {
        let panel = self.panel ?? build(frame)
        self.model = model
        // A new opening starts at rest (5.4): nothing grown or hovered from the last one. Slice 6's
        // close fade must keep this for a reopen during the fade (review of PR 1149).
        if !panel.isVisible { panel.panelView.rowList.reopened() }
        // The content is in the first frame (R-32): drawn before the panel is ordered in.
        panel.panelView.draw(model)
        panel.setFrame(frame, display: true)
        // Each opening starts with nothing selected (5.4), at the list's top; Chat at its newest
        // turn (5.7).
        if model.selected == nil { panel.panelView.rowList.toTop() }
        if !panel.panelView.chatView.isHidden { panel.panelView.chatView.toTheEnd() }
        panel.orderFrontRegardless()
        // A child of Hyper's panel, so the window server moves both together (5.2); none when
        // Hyper is hidden (R-14c).
        if parented, let parent = bubble()?.panel, parent.isVisible {
            if panel.parent !== parent { parent.addChildWindow(panel, ordered: .above) }
        } else {
            panel.parent?.removeChildWindow(panel)
        }
        watchOutside(true)
        watchPresses(true)
        emitPlaced(side)
    }

    private func build(_ frame: NSRect) -> QuickPanel {
        let panel = QuickPanel(frame: frame)
        panel.onResignKey = { [weak self] in self?.resigned() }
        panel.panelView.onTab = { [weak self] n in self?.emit(.tab, TabEvent(n: n)) }
        let intent: (String, String) -> Void = { [weak self] row, action in
            self?.emit(.intent, IntentEvent(rowId: row, action: action))
        }
        panel.panelView.rowList.onIntent = intent
        panel.panelView.chatView.onIntent = intent
        panel.panelView.onIntent = intent
        panel.panelView.onPointer = { [weak self] over in
            self?.emit(.pointerOver, PointerOverEvent(over: over))
        }
        panel.panelView.askField.mayTakeCursor = { [weak panel] in panel?.allowsKey ?? false }
        panel.panelView.askField.onRequest = { [weak self] in self?.emit(.askFocus) }
        panel.panelView.askField.onEscape = { [weak self] in self?.emit(.askEscape) }
        panel.panelView.askField.onEdited = { [weak self] text, caret in
            self?.emit(.askEdited, AskEditedEvent(text: text, caret: caret))
        }
        panel.panelView.askField.onSubmit = { [weak self] text, isRepeat in
            self?.emit(.askSubmit, AskSubmitEvent(text: text, isRepeat: isRepeat))
        }
        self.panel = panel
        return panel
    }

    private func close() {
        guard let panel, panel.isVisible || panel.parent != nil else { return }
        watchOutside(false)
        watchPresses(false)
        releasing = true
        panel.allowsKey = false
        panel.parent?.removeChildWindow(panel)
        panel.orderOut(nil)
        releasing = false
    }

    private func focusBox(_ on: Bool, _ panel: QuickPanel) {
        if on {
            panel.allowsKey = true
            takeKey(panel)
            panel.panelView.askField.takeCursor(in: panel, caret: model?.ask.caret)
        } else {
            releasing = true
            panel.makeFirstResponder(nil)
            panel.allowsKey = false
            releasing = false
        }
    }

    /// The panel stopped being key: if Rust did not ask for it, the box lets go and Rust hears it.
    private func resigned() {
        guard let panel, !releasing, panel.allowsKey else { return }
        panel.allowsKey = false
        panel.makeFirstResponder(nil)
        emit(.askRelease)
    }

    // MARK: Outside clicks

    /// A global monitor sees presses in other apps only, and only while the panel shows; it needs
    /// no Accessibility permission (mouse events only).
    private func watchOutside(_ on: Bool) {
        if on, outside == nil {
            outside = NSEvent.addGlobalMonitorForEvents(matching: [.leftMouseDown]) { [weak self] _ in
                MainActor.assumeIsolated { self?.clickedOutside() }
            }
        } else if !on, let monitor = outside {
            NSEvent.removeMonitor(monitor)
            outside = nil
        }
    }

    /// A local monitor: it sees the app's own presses before the panel dispatches them.
    private func watchPresses(_ on: Bool) {
        if on, presses == nil {
            presses = NSEvent.addLocalMonitorForEvents(matching: [.leftMouseDown]) { [weak self] event in
                let window = event.windowNumber, at = event.locationInWindow
                let taken = MainActor.assumeIsolated { self?.takesPress(window: window, at: at) ?? false }
                return taken ? nil : event
            }
        } else if !on, let monitor = presses {
            NSEvent.removeMonitor(monitor)
            presses = nil
        }
    }

    /// A press on the ask box while the panel may not be key is the box's request (`ask_focus`,
    /// 5.4), sent from here and taken: AppKit never handed that press to the field of a panel that
    /// is not key, so Rust never heard it (e2e::panel_dictation_into_box, "no ask_focus", and
    /// live::panel_ask_box_cursor, 21 December 2026). Once the box may take the cursor, a press
    /// goes on to the field as AppKit's own (the caret where it lands). Any other press goes on.
    func pressedInPanel(_ event: NSEvent) -> NSEvent? {
        takesPress(window: event.windowNumber, at: event.locationInWindow) ? nil : event
    }

    /// Whether the press in window `window`, at `at` in its coordinates, is the box's request
    /// (and sends it).
    private func takesPress(window: Int, at: NSPoint) -> Bool {
        guard let panel, window == panel.windowNumber, !panel.allowsKey else { return false }
        let field = panel.panelView.askField
        guard !field.isHiddenOrHasHiddenAncestor, field.bounds.contains(field.convert(at, from: nil)) else {
            return false
        }
        emit(.askFocus)
        return true
    }

    func clickedOutside() {
        guard panel?.isVisible == true else { return }
        emit(.dismissed)
    }

    // MARK: Events

    private func emitPlaced(_ side: UInt8) {
        guard let panel else { return }
        let f = panel.frame
        emit(.placed, PlacedEvent(
            frame: PlacedFrame(x: f.minX, y: f.minY, w: f.width, h: f.height),
            side: panelSideNames[Int(side) - 1]))
    }

    /// An event with nothing to say carries no bytes (interface.md; `quick_panel::decode`).
    private func emit(_ kind: PanelEventKind) { emitBytes(kind.rawValue, []) }

    private func emit<T: Encodable>(_ kind: PanelEventKind, _ value: T) {
        let encoder = JSONEncoder()
        // A link's row id has a "/" (`turn:7/link:0`), sent as it is.
        encoder.outputFormatting = [.sortedKeys, .withoutEscapingSlashes]
        guard let data = try? encoder.encode(value) else { return }
        emitBytes(kind.rawValue, Array(data))
    }
}
