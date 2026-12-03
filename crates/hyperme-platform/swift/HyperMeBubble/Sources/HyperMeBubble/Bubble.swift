// The native bubble (spec 391, D-8, R-45 to R-47): a non-activating panel, its layers, its drag,
// and the events it reports. It decides nothing about what HyperMe does: Rust says what a click
// means, where the bubble goes and what it shows. Slice 1 draws a plain placeholder in the 22 pt
// cell; look B is slice 9.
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
}

/// What Rust asks of the bubble (R-47).
public enum BubbleCommand: Equatable, Sendable {
    case show(Bool)
    case place(x: Double, y: Double, glideMs: UInt32)
    case label(String?)
    case ring(on: Bool, breathe: Bool)
    case sheetOpen(Bool)
    case activity(BubbleActivity)
}

/// What the bubble shows: each command changes its own field and nothing else (AC-20).
public struct DrawnState: Equatable, Sendable {
    public var shown = false
    public var origin = NSPoint.zero
    public var label: String?
    public var ringOn = false
    public var breathe = false
    public var sheetOpen = false
    public var activity = BubbleActivity.idle
}

/// The bubble's cell, as `hyperme_core::geometry::CELL`.
let cell: CGFloat = 22
/// A press that moves no more than this is a click (R-8, `geometry::CLICK_SLOP`).
let clickSlop: CGFloat = 4

/// The bubble's window: never key or main, so a click on it never takes the keyboard from the app
/// the user is typing in (R-2, R-45).
final class BubblePanel: NSPanel {
    override var canBecomeKey: Bool { false }
    override var canBecomeMain: Bool { false }
}

@MainActor
public final class BubbleController {
    let panel: BubblePanel
    let view: BubbleView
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

    public init(emit: @escaping (BubbleEvent) -> Void) {
        self.emit = emit
        panel = BubblePanel(
            contentRect: NSRect(x: 0, y: 0, width: cell, height: cell),
            styleMask: [.borderless, .nonactivatingPanel],
            backing: .buffered,
            defer: true)
        panel.isFloatingPanel = true
        panel.becomesKeyOnlyIfNeeded = true
        panel.hidesOnDeactivate = false
        panel.level = .statusBar
        panel.collectionBehavior = [
            .canJoinAllSpaces, .fullScreenAuxiliary, .stationary, .ignoresCycle,
        ]
        panel.isOpaque = false
        panel.backgroundColor = .clear
        panel.hasShadow = false
        // The bubble moves itself (the drag below); the window server never drags it.
        panel.isMovable = false
        panel.isMovableByWindowBackground = false
        panel.animationBehavior = .none
        view = BubbleView(frame: NSRect(x: 0, y: 0, width: cell, height: cell))
        panel.contentView = view
        view.controller = self
        view.draw(state)
        screens = NotificationCenter.default.addObserver(
            forName: NSApplication.didChangeScreenParametersNotification, object: nil,
            queue: nil
        ) { [weak self] _ in
            MainActor.assumeIsolated { self?.emit(BubbleEvent(kind: .screensChanged)) }
        }
    }

    // MARK: Commands

    public func apply(_ command: BubbleCommand) {
        if dragging {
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
        case .sheetOpen(let open):
            state.sheetOpen = open
        case .activity(let activity):
            state.activity = activity
        }
        view.draw(state)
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

    func pointerEntered() { emit(BubbleEvent(kind: .entered)) }
    func pointerLeft() { emit(BubbleEvent(kind: .left)) }

    func rightPress(at point: NSPoint) {
        emit(BubbleEvent(kind: .rightClick, x: point.x, y: point.y))
    }

    func pressBegan(at point: NSPoint) {
        press = (point, panel.frame.origin)
        dragging = false
    }

    func pressMoved(to point: NSPoint) {
        guard let press else { return }
        let dx = point.x - press.start.x
        let dy = point.y - press.start.y
        if !dragging {
            guard hypot(dx, dy) > clickSlop else { return }
            dragging = true
            emit(BubbleEvent(kind: .dragStarted))
        }
        let origin = NSPoint(x: press.origin.x + dx, y: press.origin.y + dy)
        panel.setFrameOrigin(origin)
        dragProbe?(point, origin, eventTime)
    }

    func pressEnded(at point: NSPoint) {
        guard press != nil else { return }
        pressMoved(to: point)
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
        let inset = (cell - 14) / 2
        dot.frame = NSRect(x: inset, y: inset, width: 14, height: 14)
        dot.cornerRadius = 7
        layer?.addSublayer(dot)
        addTrackingArea(
            NSTrackingArea(
                rect: .zero,
                options: [.activeAlways, .mouseEnteredAndExited, .inVisibleRect],
                owner: self))
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("not used") }

    /// The placeholder: a 14 pt dot, its ring as a border, dimmed while the sheet is open, violet
    /// while listening or working. Changes are never animated, so nothing moves at rest (R-46).
    func draw(_ state: DrawnState) {
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        dot.backgroundColor =
            state.activity == .idle
            ? NSColor(srgbRed: 0.15, green: 0.15, blue: 0.17, alpha: 1).cgColor
            : NSColor(srgbRed: 0.49, green: 0.36, blue: 1, alpha: 1).cgColor
        dot.borderColor = NSColor(srgbRed: 0.56, green: 0.45, blue: 1, alpha: 1).cgColor
        dot.borderWidth = state.ringOn ? 2 : 0
        dot.opacity = state.sheetOpen ? 0.6 : 1
        CATransaction.commit()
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

    /// The drag: from the bubble's own mouse-down, a tracking loop until mouse-up, moving the panel
    /// on each event (design.md). It wakes at the display's rate while held so the probe can
    /// sample, and costs nothing once the button is up.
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
            guard let next else {
                // No event this frame: the button may have been released elsewhere.
                if NSEvent.pressedMouseButtons & 1 == 0 {
                    controller.pressEnded(at: NSEvent.mouseLocation)
                    return
                }
                controller.pressMoved(to: NSEvent.mouseLocation)
                continue
            }
            if next.type == .leftMouseUp {
                controller.pressEnded(at: NSEvent.mouseLocation)
                return
            }
            controller.pressMoved(to: NSEvent.mouseLocation)
        }
    }
}
