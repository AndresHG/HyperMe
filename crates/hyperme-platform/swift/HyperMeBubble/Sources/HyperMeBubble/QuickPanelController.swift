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
        gripReset, placed
    // 11 was `dismissed`, no longer sent (issue 1213): Hyper's monitor closes the panel.
    case askEscape = 12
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
    /// The `rev` of the text it was typed on, and its number.
    let rev, n: Int
}
private struct AskSubmitEvent: Encodable {
    let text: String
    let isRepeat: Bool
    /// The `rev` of the text it was pressed on.
    let rev: Int
    private enum CodingKeys: String, CodingKey { case text, isRepeat = "repeat", rev }
}
private struct ResizedEvent: Encodable {
    let w, h: Double
    let done: Bool
}
private struct PlacedFrame: Encodable {
    let x, y, w, h: Double
    init(_ f: NSRect) {
        x = f.minX
        y = f.minY
        w = f.width
        h = f.height
    }
}
private struct PlacedEvent: Encodable {
    let frame: PlacedFrame
    let side: String
    /// Hyper's frame then, when the panel is its child (interface.md, `placed`).
    let hyper: PlacedFrame?
}

/// Room for the geometry function's answer, made once: a sample of a drag allocates nothing.
private final class GeometryAnswer {
    let frame = UnsafeMutablePointer<Double>.allocate(capacity: 4)
    let side = UnsafeMutablePointer<UInt8>.allocate(capacity: 1)

    deinit {
        frame.deallocate()
        side.deallocate()
    }
}

/// A hop under way (5.2): where the panel goes, and from where Hyper was then.
private struct Hop {
    /// The new frame, at Hyper's frame `anchor` (AppKit's), when the panel is Hyper's child.
    var target: NSRect
    var anchor: NSPoint?
    let from: UInt8
    let to: UInt8
    /// The panel shows on the new side.
    var arrived = false
    var cancel: () -> Void = {}
}

/// A spring to a new size (5.3, the grip's reset), one step a display frame.
private struct Spring {
    let from: NSRect
    let to: NSRect
    var step = 0
    var cancel: () -> Void = {}
}

/// The panel opening or closing (5.1). While it closes it is only a picture that fades: closed for
/// Rust and for every command.
private struct Showing {
    let closing: Bool
    var cancel: () -> Void = {}
}

@MainActor
final class QuickPanelController {
    /// The panel, built on the first open and kept (ordered out) after a close.
    private(set) var panel: QuickPanel?
    private(set) var model: PanelModel?
    /// Rust's geometry context, as last sent (interface.md, "The geometry function").
    private(set) var geometryContext: [Double] = []
    /// Rust's geometry function, called once per sample of Hyper's drag
    /// (`BubbleController.sampleDrag`) with `geometryContext`, to hop or shrink (5.2, R-4).
    let geometry: HmPanelGeometry?
    /// The side the panel is on (a byte, 1 to 6), as Rust last placed it or a hop moved it.
    private(set) var side: UInt8 = 0
    /// One-shot timers for the hop and the spring; tests replace it to drive time by hand.
    var schedule: QuickPanelSchedule = quickPanelTimer
    /// The time now, seconds since boot (the geometry function's `now`).
    var clock: @MainActor () -> TimeInterval = { ProcessInfo.processInfo.systemUptime }
    var reduceMotion: @MainActor () -> Bool = { NSWorkspace.shared.accessibilityDisplayShouldReduceMotion }
    /// The last hop's time in ms, −1 when none since the opening (the 400 ms hold is Rust's).
    private var lastHopMs = -1.0
    private let answer = GeometryAnswer()
    private var hop: Hop?
    var hopping: Bool { hop != nil }
    private var spring: Spring?
    private var showing: Showing?
    /// The panel is open: on screen, and not on its way out.
    var shows: Bool { panel?.isVisible == true && showing?.closing != true }
    /// Off in the tests that are not about the open and the close: both are at once.
    var movesOpenAndClose = true
    /// A layer's opacity and scale as drawn now; the tests give their own.
    var presented: (CALayer) -> QuickPanelShow.Look? = { layer in
        layer.presentation().map { (CGFloat($0.opacity), $0.transform.m11) }
    }
    /// The grip was double-clicked: Rust's next place springs to its size (5.3), and only that one.
    private var resetting = false
    /// A screen changed since Rust last sent the context: its screens may be gone, so no sample
    /// calls the geometry function until Rust sends the new one (it does on every screen change).
    private var contextStale = false
    /// The screen-change observer, only while the panel shows (R-5).
    private var screens: Any?
    var watchingScreens: Bool { screens != nil }
    /// Takes the keyboard without activating HyperMe (a non-activating panel), on Rust's
    /// `focus_box(true)` only. Giving it back is Rust's `pass_key_on` (`give_keyboard_back`),
    /// after `focus_box(false)` lets go. Tests replace it, so a test never takes the keyboard
    /// from the app the user types in.
    var takeKey: @MainActor (QuickPanel) -> Void = { $0.makeKey() }
    /// Whether the panel is the key window; tests replace it with `takeKey`.
    var hasKey: @MainActor (QuickPanel) -> Bool = { $0.isKeyWindow }

    private let emitBytes: (UInt8, [UInt8]) -> Void
    private let bubble: @MainActor () -> BubbleController?
    /// Commands that came during a drag of Hyper, run in order after the drop (5.2, AC-6a).
    private var pending: [PanelCommand] = []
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

    func setGeometryContext(_ values: [Double]) {
        geometryContext = values
        contextStale = false
    }

    /// Whether the panel is the key window, or becomes it when Hyper, now dragged, is dropped
    /// (`hm_panel_is_key`, issue 1266). Also while it fades out: until Rust passes the keyboard
    /// on, a paste would go to it.
    var keyOrWaiting: Bool { panel.map(hasKey) == true || pending.contains(where: claimsKey) }

    private func claimsKey(_ command: PanelCommand) -> Bool {
        if case .focusBox(true) = command { return true }
        return false
    }

    // MARK: Commands

    func apply(_ command: PanelCommand) {
        if let bubble = bubble(), bubble.dragging {
            // A place during a drag is dropped, as Hyper's own are (#518); the rest waits.
            if case .place = command { return }
            // Letting go cancels a claim that still waits: run at the drop, it would make the
            // panel key after Rust passed the keyboard on (issue 1266).
            if case .focusBox(false) = command { pending.removeAll(where: claimsKey) }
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
            panel.panelView.draw(model, moves: shows)
        case .place(let frame, let side, let hops):
            guard let panel, shows, valid(frame, side) else { return }
            if hops {
                // As after a glide: the same motion as a hop during a drag (5.2).
                lastHopMs = clock() * 1000
                resetting = false
                hop(panel, to: frame, side: side)
                return
            }
            settle()
            self.side = side
            // Only the grip's reset springs; Rust's answers to the grip's drag, the one after its
            // release too, follow the pointer at once (5.3).
            let springs = resetting && frame.size != panel.frame.size && !reduceMotion()
            resetting = false
            if springs {
                spring(panel, to: frame)
            } else {
                panel.setFrame(frame, display: true)
            }
            placeGrip(panel, frame: frame)
            emitPlaced(frame, side)
        case .close(let cause):
            close(atOnce: cause == QuickPanelShow.replaced)
        case .focusBox(let on):
            guard let panel, shows else { return }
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
        // Opened again while it fades out: it stays on screen and opens from how it looks now.
        let from = looksNow(panel)
        let appears = !shows
        if let fading = showing, fading.closing {
            fading.cancel()
            showing = nil
            panel.panelView.takesPointer = true
        }
        settle()
        self.model = model
        self.side = side
        lastHopMs = -1
        // A new opening starts at rest (5.4): nothing grown or hovered from the last one, also when
        // it was still fading out (review of PR 1149).
        if appears { panel.panelView.rowList.reopened() }
        // Rust emptied the box when the panel closed, so nothing typed before that comes back.
        panel.panelView.askField.forget()
        // Nor is the microphone still hovered from the last one: a window that goes away under
        // the pointer reports no exit.
        if appears { panel.panelView.askMicrophone.hovered = false }
        // The content is in the first frame (R-32): drawn before the panel is ordered in.
        panel.panelView.draw(model)
        panel.setFrame(frame, display: true)
        placeGrip(panel, frame: frame)
        // Each opening starts with nothing selected (5.4), at the list's top; Chat at its newest
        // turn (5.7).
        if model.selected == nil { panel.panelView.rowList.toTop() }
        if !panel.panelView.chatView.isHidden { panel.panelView.chatView.toTheEnd() }
        // Before it is ordered in, so its first frame is the motion's first.
        if appears { show(panel, closing: false, from: from) }
        panel.orderFrontRegardless()
        // A child of Hyper's panel, so the window server moves both together (5.2); none when
        // Hyper is hidden (R-14c).
        if parented, let bubble = bubble(), bubble.panel.isVisible {
            if panel.parent !== bubble.panel { bubble.panel.addChildWindow(panel, ordered: .above) }
            // Hyper's drag moves the panel with it; each sample may hop or shrink it (5.2).
            bubble.onDragSample = { [weak self] hyper in self?.follow(hyper) }
            bubble.onDragDropped = { [weak self] hyper in self?.dragDropped(hyper) }
        } else {
            panel.parent?.removeChildWindow(panel)
        }
        watchScreens(true)
        emitPlaced(frame, side)
        // Click to the first frame with content (spec 1049 AC-13).
        DrawnMark.write("drawn panel", in: panel.panelView)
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
        panel.panelView.askField.onEdited = { [weak self] text, caret, rev, n in
            self?.emit(.askEdited, AskEditedEvent(text: text, caret: caret, rev: rev, n: n))
        }
        panel.panelView.askField.onSubmit = { [weak self] text, isRepeat, rev in
            self?.emit(.askSubmit, AskSubmitEvent(text: text, isRepeat: isRepeat, rev: rev))
        }
        panel.panelView.grip.onResize = { [weak self] size, done in
            self?.resetting = false
            self?.emit(.resized, ResizedEvent(w: size.width, h: size.height, done: done))
        }
        panel.panelView.grip.onReset = { [weak self] in
            self?.resetting = true
            self?.emit(.gripReset)
        }
        self.panel = panel
        return panel
    }

    /// Closes the panel: at once what it does, and `atOnce` or after its fade (5.1) its window.
    private func close(atOnce: Bool) {
        guard let panel, panel.isVisible || panel.parent != nil else { return }
        if showing?.closing == true {
            // Something takes its place before the fade ended (R-14b).
            if atOnce { settleShowing() }
            return
        }
        // Closed while it still opens: it closes from how it looks now.
        let from = looksNow(panel)
        settle()
        panel.panelView.settleTabs()
        resetting = false
        panel.panelView.grip.letGo()
        if let bubble = bubble(), panel.parent === bubble.panel {
            bubble.onDragSample = nil
            bubble.onDragDropped = nil
        }
        watchScreens(false)
        releasing = true
        panel.allowsKey = false
        // Rust empties the box as the panel closes: nothing typed before goes on what comes next.
        panel.panelView.askField.forget()
        // A window ordered out keeps its cursor: the next opening would show the focus ring.
        panel.makeFirstResponder(nil)
        panel.parent?.removeChildWindow(panel)
        if atOnce || !panel.isVisible || !movesOpenAndClose {
            panel.orderOut(nil)
        } else {
            panel.panelView.takesPointer = false
            show(panel, closing: true, from: from)
        }
        releasing = false
    }

    /// How the panel's content looks on screen while its open or close runs; `nil` with neither.
    private func looksNow(_ panel: QuickPanel) -> QuickPanelShow.Look? {
        showing == nil ? nil : panel.panelView.layer.flatMap(presented)
    }

    /// Starts the open or the close on the panel's content (5.1); its end is `settleShowing`.
    private func show(
        _ panel: QuickPanel, closing: Bool, from: QuickPanelShow.Look?
    ) {
        guard movesOpenAndClose, let layer = panel.panelView.layer else { return }
        let motion = QuickPanelShow.motion(
            closing: closing, reduced: reduceMotion(),
            corner: QuickPanelShow.corner(side: side, panel: panel.frame, hyper: bubble()?.panel.frame),
            size: panel.frame.size, anchor: layer.anchorPoint, from: from)
        // The window's shadow does not follow its content, as in the hop: none while it moves.
        panel.hasShadow = false
        layer.add(motion, forKey: QuickPanelShow.key)
        showing = Showing(closing: closing)
        showing?.cancel = schedule(motion.duration) { [weak self] in self?.settleShowing() }
    }

    /// Ends the open or the close: the panel is whole, or off the screen.
    private func settleShowing() {
        guard let running = showing, let panel else { return }
        running.cancel()
        showing = nil
        if running.closing {
            panel.orderOut(nil)
            panel.panelView.takesPointer = true
            // A row the pointer entered during the fade has a timer: none runs while hidden (R-5).
            panel.panelView.rowList.reopened()
        }
        panel.panelView.layer?.removeAnimation(forKey: QuickPanelShow.key)
        panel.hasShadow = true
        panel.invalidateShadow()
    }

    private func focusBox(_ on: Bool, _ panel: QuickPanel) {
        if on {
            panel.allowsKey = true
            takeKey(panel)
            // A click on the microphone with the cursor in the box: the caret stays where it is
            // (the model's may be older than what was typed).
            guard panel.panelView.askField.currentEditor() == nil else { return }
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

    // MARK: Hyper's drag, the hop and the spring (5.2, 5.3)

    /// One sample of Hyper's drag, `estimate` being Hyper's frame from the press plus the pointer
    /// (5.2). The geometry function decides, from that frame, whether the panel stays, moves
    /// (slides or shrinks) or hops; the panel is then set from Hyper's frame as AppKit holds it, at
    /// the offset the answer gives, which is how the window server keeps a child in place (slice 0).
    /// No allocation: the call and, when the answer changes something, one frame.
    func follow(_ estimate: NSRect) {
        // Only as Hyper's child: opened while Hyper was hidden, nothing moves it (R-14c).
        guard let geometry, let panel, shows, !contextStale, (1...6).contains(side),
              let parent = panel.parent, let bubble = bubble(), parent === bubble.panel else { return }
        // A spring moves the panel to frames of its own: ended where it was going, first.
        settleSpring()
        let hyper = parent.frame
        let dx = estimate.minX - hyper.minX
        let dy = estimate.minY - hyper.minY
        // Where the panel is meant to be: during a hop, where it goes.
        let now = hop.flatMap { $0.arrived ? nil : target($0) } ?? panel.frame
        let ms = clock() * 1000
        let code = geometryContext.withUnsafeBufferPointer { context in
            geometry(
                context.baseAddress, context.count,
                estimate.minX, estimate.minY, estimate.width, estimate.height,
                now.minX + dx, now.minY + dy, now.width, now.height,
                side, ms, lastHopMs, answer.frame, answer.side)
        }
        guard code == 1 || code == 2 else { return }
        let frame = NSRect(
            x: answer.frame[0] - dx, y: answer.frame[1] - dy, width: answer.frame[2], height: answer.frame[3])
        let to = answer.side.pointee
        guard valid(frame, to) else { return }
        if code == 2 {
            lastHopMs = ms
            hop(panel, to: frame, side: to)
        } else if var running = hop, !running.arrived {
            running.target = frame
            running.anchor = hyper.origin
            hop = running
        } else {
            // Slid along the edge or shrunk to the room, at once (5.8).
            panel.setFrame(frame, display: true)
            // A slide changes which side of Hyper the panel leans to.
            placeGrip(panel, frame: frame)
        }
    }

    /// Hyper was let go at `hyper` (5.2, "Drop"): one last sample there, then where the panel is, or
    /// where its hop is taking it, for Rust. A slide's offset depends on the whole way, so only
    /// Swift knows it.
    private func dragDropped(_ hyper: NSRect) {
        follow(hyper)
        guard let panel, shows, (1...6).contains(side) else { return }
        emitPlaced(hop.flatMap { $0.arrived ? nil : target($0) } ?? panel.frame, side)
    }

    /// The hop (5.2): the panel's content slides away from Hyper and fades out, the panel moves to
    /// `frame` on `side`, and its content slides in and fades in; with Reduce motion it moves at once
    /// and fades in. `placed` goes at once, with the new side, and Hyper turns to it (R-54).
    private func hop(_ panel: QuickPanel, to frame: NSRect, side new: UInt8) {
        settle()
        let from = side
        side = new
        hop = Hop(
            target: frame, anchor: panel.parent != nil ? bubble()?.panel.frame.origin : nil,
            from: from, to: new)
        let reduced = reduceMotion()
        // The window's shadow does not fade with its content: none while it does.
        panel.hasShadow = false
        if reduced {
            // One step: the halves' timer came about 100 ms late (#1243, run 51651939801).
            arrive()
        } else {
            animate(panel, opacity: (1, 0), away: (0, 1), on: from, reduced: false)
            hop?.cancel = schedule(QuickPanelHop.out) { [weak self] in self?.arrive() }
        }
        emitPlaced(frame, new)
        bubble()?.turnToPanel(new)
    }

    /// Where a hop's panel goes, moved as Hyper moved since (AppKit's frame).
    private func target(_ hop: Hop) -> NSRect {
        guard let anchor = hop.anchor, let now = bubble()?.panel.frame.origin else { return hop.target }
        return hop.target.offsetBy(dx: now.x - anchor.x, dy: now.y - anchor.y)
    }

    /// The hop's middle, or its start with Reduce motion: the panel shows on its new side, its grip
    /// in the new far corner.
    private func arrive() {
        guard var running = hop, let panel else { return }
        let frame = target(running)
        let reduced = reduceMotion()
        animate(panel, opacity: (QuickPanelShow.openOpacity, 1), away: (1, 0), on: running.to, reduced: reduced)
        // The fade reaches the screen before the window moves: in one step the panel was whole until
        // now, and would show whole on its new side for a frame.
        if reduced { CATransaction.flush() }
        panel.setFrame(frame, display: true)
        placeGrip(panel, frame: frame)
        running.arrived = true
        running.cancel = schedule(reduced ? QuickPanelHop.reduced : QuickPanelHop.into) { [weak self] in
            self?.landed()
        }
        hop = running
    }

    private func landed() {
        guard let panel else { return }
        hop = nil
        panel.panelView.layer?.removeAnimation(forKey: QuickPanelHop.key)
        panel.hasShadow = true
        panel.invalidateShadow()
    }

    /// One half of the hop, or its one step with Reduce motion, on the panel's content: its opacity, and its distance away from Hyper
    /// on `side` as a share of 16 pt (none with Reduce motion), eased. The model values stay as
    /// they are (opaque, in place): the animation holds its end until the next half, or `landed`.
    private func animate(
        _ panel: QuickPanel, opacity: (CGFloat, CGFloat), away: (CGFloat, CGFloat), on side: UInt8,
        reduced: Bool
    ) {
        guard let hop, let layer = panel.panelView.layer else { return }
        let fade = CABasicAnimation(keyPath: "opacity")
        fade.fromValue = opacity.0
        fade.toValue = opacity.1
        var parts = [fade]
        if !reduced {
            let direction = QuickPanelHop.away(from: hop.from, to: hop.to, on: side)
            for (axis, unit) in [("x", direction.dx), ("y", direction.dy)] {
                let slide = CABasicAnimation(keyPath: "transform.translation." + axis)
                slide.fromValue = unit * QuickPanelHop.distance * away.0
                slide.toValue = unit * QuickPanelHop.distance * away.1
                parts.append(slide)
            }
        }
        let group = CAAnimationGroup()
        group.animations = parts
        group.duration = reduced ? QuickPanelHop.reduced : (opacity.0 > opacity.1 ? QuickPanelHop.out : QuickPanelHop.into)
        group.timingFunction = QuickPanelMotion.easing
        group.fillMode = .both
        group.isRemovedOnCompletion = false
        layer.add(group, forKey: QuickPanelHop.key)
    }

    /// Springs the panel from where it is to `frame` over 180 ms, one step a display frame.
    private func spring(_ panel: QuickPanel, to frame: NSRect) {
        spring = Spring(from: panel.frame, to: frame)
        spring?.cancel = schedule(springTick) { [weak self] in self?.springStep() }
    }

    private var springSteps: Int { Int((QuickPanelHop.spring * 60).rounded(.up)) }
    private var springTick: TimeInterval { QuickPanelHop.spring / Double(springSteps) }

    /// The spring's next frame; at its end the panel is exactly where Rust put it.
    private func springStep() {
        guard var running = spring, let panel else { return }
        running.step += 1
        guard running.step < springSteps else {
            spring = nil
            panel.setFrame(running.to, display: true)
            return
        }
        let p = CGFloat(QuickPanelHop.springProgress(Double(running.step) / Double(springSteps)))
        let (a, b) = (running.from, running.to)
        panel.setFrame(NSRect(
            x: a.minX + (b.minX - a.minX) * p, y: a.minY + (b.minY - a.minY) * p,
            width: a.width + (b.width - a.width) * p, height: a.height + (b.height - a.height) * p),
            display: true)
        running.cancel = schedule(springTick) { [weak self] in self?.springStep() }
        spring = running
    }

    /// Ends an opening, a hop or a spring at once, where it was going: before a new place, an
    /// opening or a close, so nothing is left running (5.8).
    private func settle() {
        settleShowing()
        settleSpring()
        guard let running = hop, let panel else { return }
        running.cancel()
        if !running.arrived {
            let frame = target(running)
            panel.setFrame(frame, display: true)
            placeGrip(panel, frame: frame)
        }
        landed()
    }

    private func settleSpring() {
        guard let running = spring else { return }
        running.cancel()
        spring = nil
        panel?.setFrame(running.to, display: true)
    }

    /// The grip into the corner farthest from Hyper for the side (5.3), not while it is dragged:
    /// Rust's answer to the release puts it right.
    private func placeGrip(_ panel: QuickPanel, frame: NSRect) {
        guard !panel.panelView.grip.dragging else { return }
        let hyper = bubble()?.panel.frame
        panel.panelView.grip.corner = gripCorner(side: side, panel: frame, hyper: hyper)
        panel.panelView.grip.centred = gripCentred(side: side, panel: frame, hyper: hyper)
    }

    /// While the panel shows, a screen change makes the context stale until Rust sends the new one.
    private func watchScreens(_ on: Bool) {
        if on, screens == nil {
            screens = NotificationCenter.default.addObserver(
                forName: NSApplication.didChangeScreenParametersNotification, object: nil, queue: .main
            ) { [weak self] _ in
                MainActor.assumeIsolated { self?.contextStale = true }
            }
        } else if !on, let observer = screens {
            NotificationCenter.default.removeObserver(observer)
            screens = nil
        }
    }

    // MARK: Events

    /// Where Swift put the panel, or is putting it (a hop, a spring), and on which side.
    private func emitPlaced(_ f: NSRect, _ side: UInt8) {
        emit(.placed, PlacedEvent(
            frame: PlacedFrame(f), side: panelSideNames[Int(side) - 1],
            hyper: (panel?.parent?.frame).map(PlacedFrame.init)))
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
