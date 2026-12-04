// The native bubble (spec 391, D-8, R-45 to R-47): a non-activating panel, its layers, its drag,
// and the events it reports. It decides nothing about what HyperMe does: Rust says what a click
// means, where the bubble goes and what it shows. Slice 1 draws a plain placeholder that fills the
// 60 pt cell; the look is slice 9.
import AppKit
import QuartzCore

/// What the bubble reports to Rust (design.md, "The interface"). Coordinates are AppKit screen
/// points, bottom-left origin.
public enum BubbleEventKind: UInt8, Sendable {
    case entered = 1
    case left = 2
    case click = 3
    case rightClick = 4
    case dragStarted = 5
    case dragEnded = 6
    case screensChanged = 7
    /// A press in another app while the sheet is open (spec 391, R-43): Rust closes the sheet.
    case clickedOutside = 8
}

public struct BubbleEvent: Equatable, Sendable {
    public var kind: BubbleEventKind
    /// The right-click's point, or the frame the bubble was let go at.
    public var x = 0.0
    public var y = 0.0
    public var width = 0.0
    public var height = 0.0
    /// The display id (`NSScreenNumber`) of the screen the bubble was let go on; 0 if none.
    public var screen: UInt32 = 0
}

public enum BubbleActivity: UInt8, Sendable {
    case idle = 0
    case listening = 1
    case working = 2
    /// Briefly after a finished dictation, then idle (Rust holds the idle back).
    case done = 3
    /// Briefly after a failed dictation, then idle.
    case error = 4
}

/// What Rust asks of the bubble (R-47).
public enum BubbleCommand: Equatable, Sendable {
    case show(Bool)
    case place(x: Double, y: Double, glideMs: UInt32)
    case label(String?)
    case ring(on: Bool, breathe: Bool)
    /// The sheet open or closed and, while open, where it lies from the bubble (R-10), so Hyper
    /// can look at it: the C interface's byte, read with `HyperPanel(raw:)` (0 is none).
    case sheetOpen(Bool, side: UInt8 = 0)
    case activity(BubbleActivity)
    /// The voice level while listening, 0 to 1, at most 30 times a second.
    case level(Float)

    /// The activity and the level only recolour or animate the bubble, so they are shown at once,
    /// even mid-drag.
    var isActivity: Bool {
        switch self {
        case .activity, .level: true
        default: false
        }
    }
}

extension HyperPanel {
    /// The sheet's side as Rust sends it across the C interface: 1 to 6 for upLeft, above,
    /// upRight, downLeft, below and downRight; anything else is none.
    init?(raw: UInt8) {
        switch raw {
        case 1: self = .upLeft
        case 2: self = .above
        case 3: self = .upRight
        case 4: self = .downLeft
        case 5: self = .below
        case 6: self = .downRight
        default: return nil
        }
    }
}

/// What the bubble shows: each command changes its own field and nothing else (AC-20).
public struct DrawnState: Equatable, Sendable {
    public var shown = false
    public var origin = NSPoint.zero
    public var label: String?
    public var ringOn = false
    public var breathe = false
    public var sheetOpen = false
    /// Where the open sheet lies from the bubble; nil while it is closed.
    var sheetSide: HyperPanel?
    public var activity = BubbleActivity.idle
    public var level: Float = 0
}

/// The bubble's cell, as `hyperme_core::geometry::CELL`.
let cell: CGFloat = 60
/// The placeholder's diameter, 2 pt inside the cell.
let dotSize: CGFloat = cell - 4
/// A press that moves no more than this is a click (R-8, `geometry::CLICK_SLOP`).
let clickSlop: CGFloat = 4

/// Just below the Dock: above ordinary and floating windows, but under a revealed auto-hide Dock
/// and the menu bar, which keep their clicks (review of PR 413; `.statusBar` covered both).
let bubbleLevel = NSWindow.Level(rawValue: Int(CGWindowLevelForKey(.dockWindow)) - 1)

/// The bubble's window: never key or main, so a click on it never takes the keyboard from the app
/// the user is typing in (R-2, R-45).
final class BubblePanel: NSPanel {
    override var canBecomeKey: Bool { false }
    override var canBecomeMain: Bool { false }
}

/// The hover label's distance from the bubble's cell, and its margin inside the usable area.
let labelGap: CGFloat = 8
let labelMargin: CGFloat = 12

/// Where the hover label goes (R-3, slice 1b): above the bubble when the bubble is in the lower
/// half of its screen's usable area, below it otherwise; centred on it and slid only as far as
/// needed to stay 12 pt inside. All in AppKit screen points.
func labelFrame(bubble: NSRect, size: NSSize, visible: NSRect) -> NSRect {
    let above = bubble.midY < visible.midY
    let y = above ? bubble.maxY + labelGap : bubble.minY - labelGap - size.height
    let x = min(
        max(bubble.midX - size.width / 2, visible.minX + labelMargin),
        visible.maxX - labelMargin - size.width)
    return NSRect(x: x, y: y, width: size.width, height: size.height)
}

/// The hover label: Rust's text in a small capsule, in its own panel beside the bubble that never
/// takes the keyboard or a click (R-2, R-3). Its look is kept minimal for the style coordinator to
/// restyle.
final class LabelPanel: NSPanel {
    override var canBecomeKey: Bool { false }
    override var canBecomeMain: Bool { false }
    let text = NSTextField(labelWithString: "")
    private let padding = NSSize(width: 10, height: 5)

    init() {
        super.init(
            contentRect: NSRect(x: 0, y: 0, width: 10, height: 10),
            styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: true)
        isFloatingPanel = true
        becomesKeyOnlyIfNeeded = true
        hidesOnDeactivate = false
        ignoresMouseEvents = true
        level = bubbleLevel
        collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .stationary, .ignoresCycle]
        isOpaque = false
        backgroundColor = .clear
        hasShadow = false
        animationBehavior = .none
        let content = NSView()
        content.wantsLayer = true
        content.layer?.backgroundColor = NSColor(srgbRed: 0.11, green: 0.11, blue: 0.13, alpha: 0.92)
            .cgColor
        text.font = .systemFont(ofSize: 12, weight: .medium)
        text.textColor = .white
        text.lineBreakMode = .byTruncatingTail
        content.addSubview(text)
        contentView = content
    }

    /// Sets the text and returns the capsule's size for it.
    func fit(_ string: String) -> NSSize {
        text.stringValue = string
        let natural = text.intrinsicContentSize
        let size = NSSize(
            width: ceil(natural.width) + padding.width * 2,
            height: ceil(natural.height) + padding.height * 2)
        text.frame = NSRect(
            x: padding.width, y: padding.height, width: ceil(natural.width),
            height: ceil(natural.height))
        contentView?.layer?.cornerRadius = size.height / 2
        return size
    }
}

@MainActor
public final class BubbleController {
    let panel: BubblePanel
    let view: BubbleView
    /// The hover label's panel, ordered in only while Rust sends a label (R-3).
    let labelPanel = LabelPanel()
    /// Whether the label is on screen: Rust sent one, the bubble shows and no drag runs.
    var labelShowing: Bool { labelPanel.isVisible }
    var labelText: String { labelPanel.text.stringValue }
    public private(set) var state = DrawnState()
    private let emit: (BubbleEvent) -> Void
    /// The press in progress: where it began and where the panel was then.
    private var press: (start: NSPoint, origin: NSPoint)?
    private var dragging = false
    /// Commands that came during a drag, applied when it ends (R-47).
    private var pending: [BubbleCommand] = []
    /// Developer probe for the gate (AC-23): each step of a drag with the pointer, the cell and
    /// the time of the event it answers.
    var dragProbe: ((NSPoint, NSPoint, TimeInterval) -> Void)?
    /// The timestamp of the event the drag loop is handling (seconds since boot).
    var eventTime: TimeInterval = 0
    private var screens: NSObjectProtocol?
    /// The global mouse-down monitor, only while the sheet is open (design.md, "Idle cost").
    private var outside: Any?
    var watchingOutside: Bool { outside != nil }
    #if HYPER_SPIKE
    /// The Hyper spike's driver: only in a gate391 build, with `HYPERME_HYPER_SPIKE`.
    private var spike: HyperSpike?
    #endif

    public init(emit: @escaping (BubbleEvent) -> Void) {
        self.emit = emit
        panel = BubblePanel(
            contentRect: NSRect(x: 0, y: 0, width: panelSide, height: panelSide),
            styleMask: [.borderless, .nonactivatingPanel],
            backing: .buffered,
            defer: true)
        panel.isFloatingPanel = true
        panel.becomesKeyOnlyIfNeeded = true
        panel.hidesOnDeactivate = false
        panel.level = bubbleLevel
        panel.collectionBehavior = [
            .canJoinAllSpaces, .fullScreenAuxiliary, .stationary, .ignoresCycle,
        ]
        panel.isOpaque = false
        panel.backgroundColor = .clear
        panel.hasShadow = false
        // Past the click slop the window server drags the bubble (`performDrag`, the drag below);
        // nothing else moves it: there is no title bar and the background does not drag.
        panel.isMovable = true
        panel.isMovableByWindowBackground = false
        panel.animationBehavior = .none
        view = BubbleView(frame: NSRect(x: 0, y: 0, width: panelSide, height: panelSide))
        panel.contentView = view
        view.controller = self
        view.draw(state)
        #if HYPER_SPIKE
        if let log = HyperSpike.logPath { spike = HyperSpike(host: view, log: log) }
        #endif
        screens = NotificationCenter.default.addObserver(
            forName: NSApplication.didChangeScreenParametersNotification, object: nil,
            queue: .main
        ) { [weak self] _ in
            MainActor.assumeIsolated { self?.emit(BubbleEvent(kind: .screensChanged)) }
        }
    }

    // MARK: Commands

    public func apply(_ command: BubbleCommand) {
        // The activity only recolours the bubble, so it is shown at once, even mid-drag: the
        // bubble never looks idle while a dictation records (review of PR 429).
        if dragging, !command.isActivity {
            pending.append(command)
            return
        }
        switch command {
        case .show(let on):
            state.shown = on
            if on {
                // Ordered in without being made key or activating the app (R-2).
                panel.orderFrontRegardless()
            } else {
                panel.orderOut(nil)
            }
        case .place(let x, let y, let glideMs):
            state.origin = NSPoint(x: x, y: y)
            move(to: state.origin, glide: Double(glideMs) / 1000)
        case .label(let text):
            state.label = text
        case .ring(let on, let breathe):
            state.ringOn = on
            state.breathe = breathe
        case .sheetOpen(let open, let side):
            state.sheetOpen = open
            state.sheetSide = open ? HyperPanel(raw: side) : nil
            watchOutside(open)
        case .level(let level):
            // Only while listening: a level queued before Listening or after it is dropped, and
            // one that is not a number (NaN passes min and max) is never drawn.
            guard state.activity == .listening, level.isFinite else { return }
            state.level = min(max(level, 0), 1)
        case .activity(let activity):
            if activity != state.activity { state.level = 0 }
            state.activity = activity
            #if HYPER_SPIKE
            spike?.activity(activity)
            #endif
        }
        view.draw(state)
        updateLabel()
    }

    /// Shows the label beside the bubble while Rust wants it, the bubble shows, no drag runs, no
    /// dictation runs and the sheet is closed; hides it otherwise. Ordered in without being made
    /// key or activating the app (R-2).
    private func updateLabel() {
        guard let text = state.label, state.shown, !dragging, state.activity == .idle,
            !state.sheetOpen
        else {
            if labelPanel.isVisible { labelPanel.orderOut(nil) }
            return
        }
        let size = labelPanel.fit(text)
        let visible = (panel.screen ?? NSScreen.main)?.visibleFrame ?? panel.frame.insetBy(
            dx: -1000, dy: -1000)
        let bubble = NSRect(origin: state.origin, size: NSSize(width: cell, height: cell))
        labelPanel.setFrame(labelFrame(bubble: bubble, size: size, visible: visible), display: true)
        labelPanel.orderFrontRegardless()
    }

    /// A global monitor sees presses that go to other apps only: a click on the bubble reaches
    /// the bubble itself (a click event), and one on the sheet reaches the sheet. Watching does
    /// not need the Accessibility permission (mouse events only).
    private func watchOutside(_ open: Bool) {
        if open, outside == nil {
            outside = NSEvent.addGlobalMonitorForEvents(
                matching: [.leftMouseDown, .rightMouseDown, .otherMouseDown]
            ) { [weak self] _ in
                MainActor.assumeIsolated { self?.clickedOutside() }
            }
        } else if !open, let monitor = outside {
            NSEvent.removeMonitor(monitor)
            outside = nil
        }
    }

    func clickedOutside() {
        guard state.sheetOpen else { return }
        emit(BubbleEvent(kind: .clickedOutside))
    }

    private func move(to origin: NSPoint, glide: TimeInterval) {
        guard glide > 0, panel.isVisible else {
            panel.setFrameOrigin(origin)
            return
        }
        NSAnimationContext.runAnimationGroup { context in
            context.duration = glide
            context.timingFunction = CAMediaTimingFunction(name: .easeOut)
            panel.animator().setFrameOrigin(origin)
        }
    }

    // MARK: Pointer (screen points)

    func pointerEntered() {
        #if HYPER_SPIKE
        spike?.hovered()
        #endif
        emit(BubbleEvent(kind: .entered))
    }
    func pointerLeft() { emit(BubbleEvent(kind: .left)) }

    func rightPress(at point: NSPoint) {
        emit(BubbleEvent(kind: .rightClick, x: point.x, y: point.y))
    }

    func pressBegan(at point: NSPoint) {
        press = (point, panel.frame.origin)
        dragging = false
    }

    /// R-7: the bubble is never dragged while a dictation listens or works (the pill is beside
    /// it); done and error come after it, so it may be. Rust agrees: its busy flag clears with the
    /// engine's Idle, which comes straight after Done or Failed.
    var mayDrag: Bool { state.activity != .listening && state.activity != .working }

    /// Whether the press has moved past the click slop (R-8).
    func passesSlop(_ point: NSPoint) -> Bool {
        guard let press else { return false }
        return hypot(point.x - press.start.x, point.y - press.start.y) > clickSlop
    }

    /// The press becomes a drag: reported once.
    func beginDrag() {
        guard press != nil, !dragging else { return }
        dragging = true
        updateLabel()
        emit(BubbleEvent(kind: .dragStarted))
    }

    /// Moves the panel with the pointer itself: the tests' drag, and the fallback when the window
    /// server's drag is not available.
    func pressMoved(to point: NSPoint) {
        guard let press else { return }
        if !dragging {
            guard mayDrag, passesSlop(point) else { return }
            beginDrag()
        }
        let origin = NSPoint(
            x: press.origin.x + point.x - press.start.x, y: press.origin.y + point.y - press.start.y)
        panel.setFrameOrigin(origin)
        dragProbe?(point, origin, eventTime)
    }

    /// While the window server drags: samples the pointer and the panel for the gate's probe.
    func sampleDrag(at point: NSPoint) {
        dragProbe?(point, panel.frame.origin, eventTime)
    }

    func pressEnded(at point: NSPoint) {
        guard press != nil else { return }
        pressMoved(to: point)
        endPress()
    }

    /// The button is up after the window server's drag: the bubble stays where it put it.
    func windowServerDragEnded() {
        guard press != nil, dragging else { return }
        endPress()
    }

    private func endPress() {
        press = nil
        guard dragging else {
            emit(BubbleEvent(kind: .click))
            return
        }
        dragging = false
        let frame = panel.frame
        state.origin = frame.origin
        let screen = (panel.screen?.deviceDescription[NSDeviceDescriptionKey("NSScreenNumber")]
            as? NSNumber)?.uint32Value ?? 0
        emit(
            BubbleEvent(
                kind: .dragEnded, x: frame.origin.x, y: frame.origin.y,
                width: frame.size.width, height: frame.size.height, screen: screen))
        let queued = pending
        pending = []
        queued.forEach(apply)
        updateLabel()
    }

    /// The animations running on the bubble's layers (AC-20: none at rest).
    func runningAnimations() -> [String] {
        view.allLayers().flatMap { $0.animationKeys() ?? [] }
    }
}

/// The bubble's view: the placeholder's layers, the tracking area and the press loop.
final class BubbleView: NSView {
    weak var controller: BubbleController?
    private let dot = CALayer()

    override init(frame: NSRect) {
        super.init(frame: frame)
        wantsLayer = true
        let inset = (cell - dotSize) / 2
        dot.frame = NSRect(x: inset, y: inset, width: dotSize, height: dotSize)
        dot.cornerRadius = dotSize / 2
        layer?.addSublayer(dot)
        addTrackingArea(
            NSTrackingArea(
                rect: .zero,
                options: [.activeAlways, .mouseEnteredAndExited, .inVisibleRect],
                owner: self))
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("not used") }

    /// The placeholder: a dot filling the cell, its ring as a border, dimmed while the sheet is open, violet
    /// while listening and a paler violet while working, so the two never look alike (R-51; its
    /// slow breath while working comes with the states slice). Changes are never animated, so
    /// nothing moves at rest (R-46).
    func draw(_ state: DrawnState) {
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        dot.backgroundColor = Self.fill(state.activity)
        dot.borderColor = NSColor(srgbRed: 0.56, green: 0.45, blue: 1, alpha: 1).cgColor
        dot.borderWidth = state.ringOn ? 3 : 0
        dot.opacity = state.sheetOpen ? 0.6 : 1
        CATransaction.commit()
    }

    static func fill(_ activity: BubbleActivity) -> CGColor {
        switch activity {
        // Done and error draw nothing new on the placeholder; Hyper draws them.
        case .idle, .done, .error: NSColor(srgbRed: 0.15, green: 0.15, blue: 0.17, alpha: 1).cgColor
        case .listening: NSColor(srgbRed: 0.49, green: 0.36, blue: 1, alpha: 1).cgColor
        case .working: NSColor(srgbRed: 0.71, green: 0.64, blue: 1, alpha: 1).cgColor
        }
    }

    /// Every layer redrawn at the new scale when the bubble moves to a screen with another one.
    override func viewDidChangeBackingProperties() {
        super.viewDidChangeBackingProperties()
        let scale = window?.backingScaleFactor ?? 2
        allLayers().forEach { $0.contentsScale = scale }
    }

    func allLayers() -> [CALayer] {
        var out: [CALayer] = []
        func walk(_ layer: CALayer) {
            out.append(layer)
            layer.sublayers?.forEach(walk)
        }
        if let layer { walk(layer) }
        return out
    }

    // A click on the bubble while another app is in front reaches it at once (PR 405).
    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }

    override func mouseEntered(with event: NSEvent) { controller?.pointerEntered() }
    override func mouseExited(with event: NSEvent) { controller?.pointerLeft() }

    override func rightMouseDown(with event: NSEvent) {
        controller?.rightPress(at: NSEvent.mouseLocation)
    }

    /// The press: from the bubble's own mouse-down, a tracking loop until the pointer passes the
    /// click slop or the button comes up. Past the slop the window server drags the panel
    /// (`performDrag`), so it moves with the cursor in the same frame, without a round trip
    /// through this process for each step. Nothing goes to Rust during the drag but its start and
    /// end, and commands that arrive meanwhile wait for its end (R-47).
    override func mouseDown(with event: NSEvent) {
        guard let controller, let window else { return }
        if event.modifierFlags.contains(.control) {
            controller.rightPress(at: NSEvent.mouseLocation)
            return
        }
        controller.pressBegan(at: NSEvent.mouseLocation)
        let tick = 1.0 / Double(max(window.screen?.maximumFramesPerSecond ?? 60, 60))
        while true {
            let next = window.nextEvent(
                matching: [.leftMouseDragged, .leftMouseUp],
                until: Date(timeIntervalSinceNow: tick), inMode: .eventTracking, dequeue: true)
            controller.eventTime = next?.timestamp ?? ProcessInfo.processInfo.systemUptime
            // A release elsewhere ends the press too.
            if next?.type == .leftMouseUp || (next == nil && NSEvent.pressedMouseButtons & 1 == 0) {
                controller.pressEnded(at: NSEvent.mouseLocation)
                return
            }
            if controller.mayDrag, controller.passesSlop(NSEvent.mouseLocation) {
                windowServerDrag(from: event, controller: controller, window: window, tick: tick)
                return
            }
        }
    }

    private func windowServerDrag(
        from down: NSEvent, controller: BubbleController, window: NSWindow, tick: TimeInterval
    ) {
        controller.beginDrag()
        window.performDrag(with: down)
        // `performDrag` may return before the button is up: wait for it, sampling for the probe.
        while NSEvent.pressedMouseButtons & 1 != 0 {
            let next = window.nextEvent(
                matching: [.leftMouseDragged, .leftMouseUp],
                until: Date(timeIntervalSinceNow: tick), inMode: .eventTracking, dequeue: true)
            controller.eventTime = next?.timestamp ?? ProcessInfo.processInfo.systemUptime
            if next?.type == .leftMouseUp { break }
            controller.sampleDrag(at: NSEvent.mouseLocation)
        }
        controller.windowServerDragEnded()
    }
}
