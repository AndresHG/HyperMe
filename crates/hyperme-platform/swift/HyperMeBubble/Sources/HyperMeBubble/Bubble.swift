// The native bubble (spec 391, D-8, R-45 to R-47): a non-activating panel, its layers, its drag,
// and the events it reports. It decides nothing about what HyperMe does: Rust says what a click
// means, where the bubble goes and what it shows. It draws Hyper (Hyper.swift) in the 96 pt cell,
// following the drawn state, the mark for what waits included (D-16).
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
    /// A click on the hands-free pill's ✕ (#167): Rust cancels the dictation, as the web pill's ✕.
    case cancel = 9
    /// A click on the hands-free pill's ✓: Rust finishes and pastes, as the web pill's ✓.
    case finish = 10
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
    /// Listening hands-free (the Locked status, a double press of Fn): the pill with ✕ and ✓.
    case handsFree = 5

    /// Whether a dictation records: held, or hands-free.
    var listens: Bool { self == .listening || self == .handsFree }
}

/// What waits and the owner has not seen (spec 391, R-12, D-16): Rust sends the single most
/// urgent one, and the bubble draws its amber mark with that kind's icon. The numbers are the C
/// interface's (`hm_bubble_set_waiting`).
public enum BubbleWaitingKind: UInt8, Sendable {
    case none = 0
    /// A rolled-over task asking keep, pick a day or drop; a new item in Today; a missed card.
    case task = 1
    /// A meeting nudge left unanswered.
    case meeting = 2
    /// A connector needs the owner's OK (spec 166).
    case connector = 3
    /// Anything else: dictionary suggestions; mail drafts in 0.3.
    case other = 4
}

/// What Rust asks of the bubble (R-47).
public enum BubbleCommand: Equatable, Sendable {
    case show(Bool)
    case place(x: Double, y: Double, glideMs: UInt32)
    case label(String?)
    case ring(on: Bool, breathe: Bool)
    case waitingKind(BubbleWaitingKind)
    /// The sheet open or closed and, while open, where it lies from the bubble (R-10), so Hyper
    /// can look at it: the C interface's byte, read with `HyperPanel(raw:)` (0 is none).
    case sheetOpen(Bool, side: UInt8 = 0)
    /// The dictation's activity and, while it records, the black pill's rectangle from the cell's
    /// bottom-left corner (spec 1364): in the same command, so one that starts during a drag has it.
    case activity(BubbleActivity, pill: NSRect? = nil)
    /// The voice level while listening, 0 to 1, at most 30 times a second.
    case level(Float)
    /// The seconds left before the dictation stops by itself (#1233); 0 is none.
    case countdown(UInt8)
    /// Whether anybody can see Hyper (spec 1276, R-4).
    case awake(Bool)

    /// The activity, the level, the countdown and awake only recolour or animate the bubble, so they
    /// are shown at once, even mid-drag.
    var isActivity: Bool {
        switch self {
        case .activity, .level, .countdown, .awake: true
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
    public var waitingKind = BubbleWaitingKind.none
    public var sheetOpen = false
    /// Where the open sheet lies from the bubble; nil while it is closed.
    var sheetSide: HyperPanel?
    public var activity = BubbleActivity.idle
    public var level: Float = 0
    public var countdown: UInt8 = 0
    public var awake = true
    /// Where the black pill goes from the cell's corner, while a dictation records (spec 1364).
    public var pill: NSRect?
    /// The black pill draws the dictation, over Hyper: he stands still under it and is not seen.
    var covered = false

    /// Whether Hyper moves: on screen with somebody there to see it (spec 1276, R-4), or drawing a
    /// dictation, which a late signal must never keep away (R-1).
    /// Never under the black pill (spec 1364).
    var moves: Bool { shown && !covered && (awake || activity != .idle) }
}

/// The bubble's cell, as `hyperme_core::geometry::CELL`.
let cell: CGFloat = 96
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
    /// The black pill (spec 1364), made with the bubble; none with the glass look.
    private(set) var pill: DictationPill?
    /// The press in progress: where it began and where the panel was then.
    private var press: (start: NSPoint, origin: NSPoint)?
    /// Read by the quick panel (spec 1049, AC-6a): its commands wait for the drop too.
    private(set) var dragging = false
    /// Called once at each drop, after the bubble's own queued commands: the quick panel runs
    /// the commands it held during the drag (spec 1049, 5.2).
    var onDrop: (() -> Void)?
    /// Each sample of the window server's drag, with Hyper's frame from the press plus the
    /// pointer's move since (spec 1049, 5.2): the quick panel's geometry call, while it shows.
    var onDragSample: ((NSRect) -> Void)?
    /// Hyper was let go at this frame, before Rust hears of it: the quick panel's last sample, and
    /// its report of where it is (spec 1049, 5.2 "Drop").
    var onDragDropped: ((NSRect) -> Void)?
    /// Commands that came during a drag, applied when it ends (R-47).
    private var pending: [BubbleCommand] = []
    /// Developer probe for the gate (AC-23): each step of a drag with the pointer, the cell and
    /// the time of the event it answers.
    var dragProbe: ((NSPoint, NSPoint, TimeInterval) -> Void)?
    /// The timestamp of the event the drag loop is handling (seconds since boot).
    var eventTime: TimeInterval = 0
    private var screens: NSObjectProtocol?
    /// Where the window server has the panel, in AppKit screen points; `nil` when it cannot say.
    /// Read at the end of its drag (`windowServerFrame`); tests put their own here.
    var serverFrame: @MainActor (NSWindow) -> NSRect? = windowServerFrame
    /// The count of glides started; a glide's end acts only while it is the latest.
    private(set) var glides = 0
    /// A glide into a place runs: the panel is between places and left alone.
    private(set) var gliding = false
    /// The global mouse-down monitor, only while the sheet is open (design.md, "Idle cost").
    private var outside: Any?
    var watchingOutside: Bool { outside != nil }
    /// When ✕ or ✓ was last reported (seconds since boot).
    var lastButtonPress: TimeInterval?
    /// The time now, seconds since boot (a closure so tests can move it).
    var clock: () -> TimeInterval = { ProcessInfo.processInfo.systemUptime }
    #if HYPER_SPIKE
    /// The Hyper spike's driver: only in a gate391 build, with `HYPERME_HYPER_SPIKE`.
    private var spike: HyperSpike?
    /// Spec 1364's timing run: only with `HYPERME_PILL_WAY`.
    private(set) var pillSpike: PillSpike?
    #endif

    public convenience init(emit: @escaping (BubbleEvent) -> Void) {
        #if HYPER_SPIKE
        self.init(look: PillSpike.look, emit: emit)
        #else
        self.init(look: dictationLook, emit: emit)
        #endif
    }

    init(look: DictationLook, emit: @escaping (BubbleEvent) -> Void) {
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
        if look == .black { pill = DictationPill(self) }
        #if HYPER_SPIKE
        pillSpike = PillSpike(self)
        if let log = HyperSpike.logPath { spike = HyperSpike(view: view, log: log) }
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
        #if HYPER_SPIKE
        if let pillSpike {
            return pillSpike.around(command, was: state.activity) { follow(command) }
        }
        #endif
        follow(command)
    }

    private func follow(_ command: BubbleCommand) {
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
        case .waitingKind(let kind):
            state.waitingKind = kind
        case .sheetOpen(let open, let side):
            state.sheetOpen = open
            state.sheetSide = open ? HyperPanel(raw: side) : nil
            watchOutside(open)
        case .level(let level):
            // Only while listening: a level queued before Listening or after it is dropped, and
            // one that is not a number (NaN passes min and max) is never drawn.
            guard state.activity.listens, level.isFinite else { return }
            state.level = min(max(level, 0), 1)
        case .countdown(let left):
            // As the level: one queued before Listening or after it is dropped.
            guard state.activity.listens else { return }
            state.countdown = left
        case .awake(let on):
            state.awake = on
        case .activity(let activity, let offset):
            if activity != state.activity { state.level = 0 }
            // A held dictation that becomes hands-free goes on, and so does its countdown; so does
            // one sent again with another place for its pill (spec 1364).
            if activity != .handsFree, activity != state.activity { state.countdown = 0 }
            state.activity = activity
            state.pill = activity.listens ? offset : nil
        }
        let covered = state.covered
        var black = pill != nil
        #if HYPER_SPIKE
        black = black || PillSpike.way == .wide
        #endif
        state.covered = black && state.shown && state.pill != nil
        view.draw(state)
        updateLabel()
        followPill(command, was: covered)
        #if HYPER_SPIKE
        pillSpike?.follow(command, was: covered)
        #endif
    }

    /// The black pill after `command` (spec 1364): the same transaction as Hyper's own change, so
    /// one goes as the other comes.
    private func followPill(_ command: BubbleCommand, was: Bool) {
        guard let pill else { return }
        guard state.covered, let offset = state.pill else {
            if !state.shown { pill.go() } else if was { pill.end() }
            return
        }
        switch command {
        case .level: pill.view.look.setLevel(CGFloat(state.level))
        case .countdown: pill.view.look.setCountdown(state.countdown)
        case .activity, .show:
            pill.show(at: offset, handsFree: state.activity == .handsFree)
            pill.view.look.setCountdown(state.countdown)
        case .place: pill.place(at: offset)
        default: break
        }
    }

    /// The pill at its offset again once something else moved Hyper: a drop, or a glide's end. The
    /// window server holds it there meanwhile, as a child.
    private func placePill() {
        if state.covered, let offset = state.pill { pill?.place(at: offset) }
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

    private func move(to cellOrigin: NSPoint, glide: TimeInterval) {
        #if HYPER_SPIKE
        let origin = NSPoint(x: cellOrigin.x - PillSpike.side, y: cellOrigin.y)
        #else
        let origin = cellOrigin
        #endif
        guard glide > 0, panel.isVisible else {
            panel.setFrameOrigin(origin)
            return
        }
        let token = startGlide()
        NSAnimationContext.runAnimationGroup { context in
            context.duration = glide
            context.timingFunction = CAMediaTimingFunction(name: .easeOut)
            // A window's animatable property is its frame through `setFrame(_:display:)`; the
            // animator's `setFrameOrigin` ran its completion but left the window where it was
            // (found by testARealGlideEndsThroughItsCompletion, 5 December 2026).
            panel.animator().setFrame(
                NSRect(origin: origin, size: panel.frame.size), display: false)
        } completionHandler: { [weak self] in
            MainActor.assumeIsolated { self?.glideEnded(token) }
        }
    }

    /// A press during a glide stops it where the panel is, so the drag starts from what is on
    /// screen and the glide's end never pulls it away (review of PR 513).
    func stopGlide() {
        guard gliding else { return }
        glides += 1
        gliding = false
        NSAnimationContext.runAnimationGroup { context in
            context.duration = 0
            panel.animator().setFrame(panel.frame, display: false)
        }
    }

    /// A glide starts; returns its token for `glideEnded`.
    func startGlide() -> Int {
        glides += 1
        gliding = true
        return glides
    }

    /// The glide `token` ended: if it is the latest and no press or drag runs, the panel is put
    /// exactly at its place, so nothing that moved it during the glide leaves the bubble beside
    /// Rust's place (bug of 5 December 2026). Only onto a screen that is there: a place on a
    /// screen that went while it glided is left to the screen change Rust handles, never hidden.
    func glideEnded(_ token: Int, screens: [NSRect] = NSScreen.screens.map(\.frame)) {
        guard token == glides else { return }
        gliding = false
        defer { placePill() }
        #if HYPER_SPIKE
        // The wide window's corner is not the cell's.
        if PillSpike.side > 0 { return }
        #endif
        let cell = NSRect(origin: state.origin, size: panel.frame.size)
        let off = hypot(
            panel.frame.origin.x - state.origin.x, panel.frame.origin.y - state.origin.y)
        guard press == nil, !dragging, off >= 0.5,
            screens.contains(where: { $0.intersects(cell) })
        else { return }
        panel.setFrameOrigin(state.origin)
    }

    // MARK: Pointer (screen points)

    /// A click on the black pill away from its buttons: as one on Hyper, which Rust decides (spec
    /// 1364, R-12).
    func pillClicked() { emit(BubbleEvent(kind: .click)) }

    func pointerEntered() {
        emit(BubbleEvent(kind: .entered))
    }
    func pointerLeft() { emit(BubbleEvent(kind: .left)) }

    func rightPress(at point: NSPoint) {
        emit(BubbleEvent(kind: .rightClick, x: point.x, y: point.y))
    }

    func pressBegan(at point: NSPoint) {
        stopGlide()
        press = (point, panel.frame.origin)
        dragging = false
    }

    /// R-7: the bubble is never dragged while a dictation listens or works (the pill is beside
    /// it); done and error come after it, so it may be. Rust agrees: its busy flag clears with the
    /// engine's Idle, which comes straight after Done or Failed.
    var mayDrag: Bool { !state.activity.listens && state.activity != .working }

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
        // Spec 1049, 5.2: AppKit's frame lags the window server's during the drag, so where Hyper
        // is comes from the press and the pointer, as `windowServerDragEnded`'s fallback.
        guard let press, let onDragSample else { return }
        let size = panel.frame.size
        onDragSample(NSRect(
            x: press.origin.x + point.x - press.start.x, y: press.origin.y + point.y - press.start.y,
            width: size.width, height: size.height))
    }

    /// The quick panel hopped mid-drag (spec 1049, 5.2): Hyper turns to its new side at once
    /// (R-54), as Rust's sheet-open command for that side would after the drop.
    func turnToPanel(_ side: UInt8) {
        guard state.sheetOpen, let turned = HyperPanel(raw: side), state.sheetSide != turned else { return }
        state.sheetSide = turned
        view.draw(state)
    }

    func pressEnded(at point: NSPoint) {
        guard press != nil else { return }
        pressMoved(to: point)
        endPress(at: point)
    }

    /// The button is up after the window server's drag, the pointer last at `point`: the bubble
    /// stays where the window server put it. AppKit's `frame` can still hold an earlier step of
    /// the drag, even the frame from before it (bug of 5 December 2026: Rust snapped back to the
    /// old place and the sheet opened beside it while Hyper sat where it was dropped), so the
    /// window server's own bounds are read and AppKit is set to them before the drop is reported.
    /// If it cannot say, the drop is the press's origin moved as far as the pointer, which held
    /// the bubble at a fixed offset.
    func windowServerDragEnded(at point: NSPoint) {
        guard let press, dragging else { return }
        let dropped =
            serverFrame(panel)?.origin
            ?? NSPoint(
                x: press.origin.x + point.x - press.start.x,
                y: press.origin.y + point.y - press.start.y)
        panel.setFrameOrigin(dropped)
        endPress()
    }

    private func endPress(at point: NSPoint? = nil) {
        let start = press?.start
        press = nil
        guard dragging else {
            if let kind = buttonPressed(from: start, to: point) {
                emitButton(kind)
            } else if !justPressedButton {
                emit(BubbleEvent(kind: .click))
            }
            return
        }
        let frame = panel.frame
        onDragDropped?(frame)
        dragging = false
        state.origin = frame.origin
        let screen = (panel.screen?.deviceDescription[NSDeviceDescriptionKey("NSScreenNumber")]
            as? NSNumber)?.uint32Value ?? 0
        // A place that came during the drag (a screen change's, say) is dropped: Rust answers
        // the drag end with the bubble's place, decided after every command it sent before, and
        // a queued one applied after that answer would pull the bubble back (#518). The rest
        // waits until after the event, in order.
        let queued = pending.filter {
            if case .place = $0 { return false }
            return true
        }
        pending = []
        emit(
            BubbleEvent(
                kind: .dragEnded, x: frame.origin.x, y: frame.origin.y,
                width: frame.size.width, height: frame.size.height, screen: screen))
        queued.forEach(apply)
        placePill()
        updateLabel()
        onDrop?()
    }
}

/// The window server's bounds for `window`, in AppKit screen points (bottom-left origin), or
/// `nil` when it does not list the window. The bounds of the app's own windows need no permission.
/// AppKit's `frame` lags the window server at the end of its drag (bug of 5 December 2026).
@MainActor
func windowServerFrame(_ window: NSWindow) -> NSRect? {
    guard window.windowNumber > 0,
        let list = CGWindowListCopyWindowInfo(
            .optionIncludingWindow, CGWindowID(window.windowNumber)) as? [[String: Any]],
        let dict = list.first?[kCGWindowBounds as String] as? NSDictionary,
        let bounds = CGRect(dictionaryRepresentation: dict as CFDictionary),
        // The window server's top-left points flip on the main screen, the one at (0, 0).
        let main = NSScreen.screens.first
    else { return nil }
    return NSRect(
        x: bounds.minX, y: main.frame.maxY - bounds.maxY, width: bounds.width,
        height: bounds.height)
}

/// A click this soon after ✕ or ✓ is the rest of a double-click, dropped: the dictation is over by
/// then, and a click on the idle bubble would open the sheet (review of PR 515).
let afterButtonQuiet: TimeInterval = 0.4

extension BubbleController {
    /// Whether ✕ or ✓ was pressed within `afterButtonQuiet`.
    var justPressedButton: Bool {
        guard let last = lastButtonPress else { return false }
        return clock() - last < afterButtonQuiet
    }

    /// Reports ✕ (`.cancel`) or ✓ (`.finish`) and starts the quiet after it.
    func emitButton(_ kind: BubbleEventKind) {
        lastButtonPress = clock()
        emit(BubbleEvent(kind: kind))
    }

    /// VoiceOver pressed a button: as a click on it, while the buttons show.
    @discardableResult
    func pressButton(_ button: HyperButton) -> Bool {
        guard state.activity == .handsFree, view.hyper.buttonsShown else { return false }
        emitButton(button == .cancel ? .cancel : .finish)
        return true
    }

    /// The hands-free button pressed and let go on (#167): ✕ is cancel, ✓ is finish; nil for a
    /// press anywhere else, or one that slid off the button it began on, which stays a click
    /// (Rust ignores clicks while hands-free).
    func buttonPressed(from start: NSPoint?, to end: NSPoint?) -> BubbleEventKind? {
        guard state.activity == .handsFree, let start, let end,
            let button = view.handsFreeButton(at: start, origin: panel.frame.origin),
            view.handsFreeButton(at: end, origin: panel.frame.origin) == button
        else { return nil }
        return button == .cancel ? .cancel : .finish
    }
}

/// Where Hyper looks: the open sheet's side as Rust sent it (R-10, the owner's rule of
/// 4 December 2026), straight above when an open sheet came without one, nowhere when closed.
/// Swift computes no edges or screen geometry: where the sheet is stays Rust's to say.
func sheetPanel(_ state: DrawnState) -> HyperPanel? {
    state.sheetOpen ? (state.sheetSide ?? .above) : nil
}

/// How Hyper waits in the bubble when nothing happens: one constant, so the owner's choice is a
/// one-line change. `.alive` breathes and blinks all day (repeating animations in Core Animation's
/// render tree); `.still` holds a still pose. Either way the small movement comes every 20 to 60 s.
/// The owner is choosing between the two (spec 391, R-35 and R-46 read "still at rest" today).
let bubbleWaitingMode = HyperMode.alive

/// The bubble's view: Hyper (with its mark for what waits), the tracking area and the press loop.
final class BubbleView: NSView, HandsFreeButtons {
    weak var controller: BubbleController?
    /// Hyper, sized to the panel: the 96 pt cell (a measuring build may set another side). Built
    /// on first use, which is the bubble's first show, so a bubble that is never shown (Show while
    /// idle off) never builds Hyper's layers and start-up does not pay for them.
    var hyper: HyperLayer {
        if let built { return built }
        // Built without implicit animations: adding the layer and setting its scales attach
        // nothing, so the first show attaches only what the state allows.
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        let hyper = HyperLayer(size: panelSide)
        hyper.frame = bounds
        hyper.reduceMotion = reduceMotion
        hyper.isHidden = concealed
        drawing.addSublayer(hyper)
        built = hyper
        layerTree(hyper).forEach {
            $0.contentsScale = scale
            $0.rasterizationScale = scale
        }
        CATransaction.commit()
        return hyper
    }
    private var built: HyperLayer?
    /// VoiceOver's ✕ and ✓ while they show.
    private(set) var handsFreeElements: [HandsFreeElement] = []
    /// Whether Hyper's layers exist yet (tests).
    var hyperBuilt: Bool { built != nil }
    /// Hyper, in one layer so a test can render the bubble's drawing on its own. The old ring
    /// placeholder is gone: on Hyper the mark replaces it (D-16).
    let drawing = CALayer()
    /// What Hyper shows for the activity, and the waiting mode.
    private var modes = HyperActivity(base: bubbleWaitingMode)
    /// The state drawn last, nil before the first draw.
    private var drawn: DrawnState?
    /// Whether Hyper is following the state (`DrawnState.moves`).
    private var live = false
    /// Whether Hyper is off screen: at rest with nobody there, it is neither live nor concealed.
    private var concealed = true
    /// Whether the black pill is over Hyper (spec 1364).
    private var covered = false
    /// Where the pointer was when the pill went away: Hyper came back under it, which is no entry
    /// until it moves (spec 1364, R-16).
    private var uncoveredAt: NSPoint?
    /// The pointer is over Hyper and its entry was not reported, for the pill's sake.
    private var entryOwed = false
    /// Where the pointer is (a closure so tests can move it).
    var pointer: () -> NSPoint = { NSEvent.mouseLocation }
    /// The backing scale every layer is drawn at.
    private var scale: CGFloat = 2
    #if DEBUG
    /// How many level commands drew the bars (tests: once each, only while listening).
    private(set) var levelsDrawn = 0
    #endif
    /// Reduce motion, for Hyper and its mark (a closure so tests can pin it).
    var reduceMotion: () -> Bool = { NSWorkspace.shared.accessibilityDisplayShouldReduceMotion } {
        didSet { built?.reduceMotion = reduceMotion }
    }
    #if HYPER_SPIKE
    /// Spike: told when a dictation's listening is shown, to mark its first frame.
    var onListening: (() -> Void)?
    /// Spike: the waiting listening phase plays a made-up voice.
    var fakeLevel = false
    /// Spike: the default plan's first phase shows the bubble without Hyper.
    var blank = false {
        didSet {
            guard blank != oldValue, let drawn else { return }
            draw(drawn)
        }
    }
    #endif

    override init(frame: NSRect) {
        super.init(frame: frame)
        wantsLayer = true
        drawing.frame = bounds
        layer?.addSublayer(drawing)
        // Moves too, for the hands-free buttons' hover colours: only acted on while they show.
        addTrackingArea(
            NSTrackingArea(
                rect: .zero,
                options: [.activeAlways, .mouseEnteredAndExited, .mouseMoved, .inVisibleRect],
                owner: self))
        // The panel is deferred, so AppKit's first backing-properties call may come late or not
        // at all: start at the main screen's scale.
        applyBackingScale(NSScreen.main?.backingScaleFactor ?? 2)
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("not used") }

    /// Draws the state through Hyper (R-46, R-47, R-51). Swift only follows the commands, and
    /// recording never waits on this (AC-22): each command changes what it names and nothing else.
    /// While the bubble is hidden, or nobody can see it (spec 1276, R-4), Hyper rests: no animation attached, no timer armed; shown again,
    /// it shows what the state says, without replaying effects.
    ///
    /// The controller calls this after every command, `.place` and the commands replayed after a
    /// drag included, so it must stay idempotent: drawing a state that has not changed (or that
    /// changed only in fields Hyper does not show, as the origin) attaches nothing and restarts
    /// nothing. The one exception is the level while listening, drawn once more (see below).
    func draw(_ state: DrawnState) {
        defer { refreshHandsFreeAids() }
        let before = drawn
        drawn = state
        let next = modes.activity(state.activity)
        let wasLive = live
        live = state.moves
        concealed = !state.shown
        #if HYPER_SPIKE
        live = live && !blank
        concealed = concealed || blank
        #endif
        // Built by the first show, also with nobody there to see it: it is on screen, at rest.
        if !concealed { _ = hyper }
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        built?.isHidden = concealed
        // D-16: the mark for what waits, on every draw (a kind already drawn changes nothing;
        // hidden or dictating, Hyper only records it). Never the moment: that is below.
        built?.setWaitingMark(Self.hyperWaiting(state.waitingKind), animated: live)
        CATransaction.commit()
        if state.covered != covered { cover(state) }
        let panel = sheetPanel(state)
        guard live else {
            if let built {
                if wasLive || before == nil { rest(built) }
                built.setPanel(panel, animated: false)
            }
            return
        }
        guard wasLive, let before else {
            resume(state, panel: panel)
            return
        }
        // Hands-free before the mode, so a pill that morphs in already has its ✕ and ✓.
        hyper.setHandsFree(state.activity == .handsFree)
        // Once the dictation has ended the digits go with the pill: taking them away first would
        // flash the bars.
        if state.activity.listens { hyper.setCountdown(state.countdown) }
        if let next { show(next, animated: true) }
        // Opened, closed, or moved to another side while open (a drag re-places the sheet).
        if panel != sheetPanel(before) { hyper.setPanel(panel) }
        // Each level command draws once (R-51), the same value again included: a level held at
        // 1 still moves the bars. A level command changes the level or nothing at all, and every
        // other command that changes something changes another field, so the bars are drawn when
        // only the level changed or nothing did. The draw does not see the command itself (the
        // controller passes only the state), so a repeated identical command while listening, as
        // Locked after Recording, also draws the bars once, which is harmless.
        if state.activity.listens, onlyLevelChanged(state, before) { drawLevel(state.level) }
        // Hover: Rust sent a label (R-47), not the pointer's entry.
        if before.label == nil, state.label != nil { hyper.wave() }
        // R-12, D-16: the mark's moment plays when the ring turns to on with breathe while the
        // bubble shows (Rust: something arrived during the run). A second ring(true, true) while
        // it already breathes plays nothing, and one asked for while hidden is dropped (shown
        // again, the mark is still). Called here and not inside a helper that returns early with
        // Reduce motion: Hyper plays its opacity-only fade then. `setWaitingMark` ran above, so
        // the mark is there for the moment.
        if state.ringOn, state.breathe, !(before.ringOn && before.breathe) {
            hyper.playWaitingMoment()
        }
    }

    /// Hyper goes under the black pill or comes back: his drawing fades, he never moves.
    private func cover(_ state: DrawnState) {
        covered = state.covered
        if !covered { uncoveredAt = pointer() }
        if state.shown {
            PillLook.fade(drawing, to: covered ? 0 : 1)
        } else {
            PillLook.set(drawing, to: 1)
        }
    }

    /// The pill's window has gone: what is under the pointer may be Hyper again.
    func pillGone() { uncoveredAt = pointer() }

    /// The C interface's kind as Hyper's: the same numbers (agreed with the style side).
    static func hyperWaiting(_ kind: BubbleWaitingKind) -> HyperWaiting {
        HyperWaiting(rawValue: kind.rawValue) ?? .none
    }

    private func onlyLevelChanged(_ state: DrawnState, _ before: DrawnState) -> Bool {
        var same = before
        same.level = state.level
        return same == state
    }

    /// Hidden: nothing attached, nothing armed (R-46).
    private func rest(_ hyper: HyperLayer) {
        hyper.idleGestures = false
        hyper.setMode(.still, animated: false)
        hyper.allSublayers().forEach { $0.removeAllAnimations() }
    }

    /// Shown again (or for the first time, which builds Hyper): the state's mode and the sheet, at
    /// once.
    private func resume(_ state: DrawnState, panel: HyperPanel?) {
        hyper.setPanel(panel, animated: false)
        // What already waits shows still (Hyper may have been built just now, lazily).
        hyper.setWaitingMark(Self.hyperWaiting(state.waitingKind))
        hyper.setHandsFree(state.activity == .handsFree, animated: false)
        hyper.setCountdown(state.countdown)
        show(modes.shown, animated: false)
        if state.activity.listens, state.level != 0 { drawLevel(state.level) }
        hyper.idleGestures = true
        #if HYPER_SPIKE
        // Shown already listening: its first frame is marked here.
        if modes.current == .listening { onListening?() }
        #endif
    }

    private func show(_ mode: HyperMode, animated: Bool) {
        hyper.setMode(mode, animated: animated)
        #if HYPER_SPIKE
        if mode == .listening, modes.current == .listening, animated { onListening?() }
        if mode == .listening, modes.current == .idle, fakeLevel { hyper.startFakeLevel() }
        #endif
    }

    private func drawLevel(_ level: Float) {
        hyper.setLevel(CGFloat(level))
        #if DEBUG
        levelsDrawn += 1
        #endif
    }

    /// A new waiting mode: `bubbleWaitingMode` from the start, a spike phase's mode in a measuring
    /// build (still, alive, or listening with the made-up voice), or another value in tests.
    /// During a dictation it is kept for the next idle.
    func setWaiting(_ mode: HyperMode) {
        guard let next = modes.wait(mode), live else { return }
        show(next, animated: true)
    }

    /// Every part redrawn at the new scale when the bubble moves to a screen with another one.
    override func viewDidChangeBackingProperties() {
        super.viewDidChangeBackingProperties()
        applyBackingScale(window?.backingScaleFactor ?? 2)
    }

    /// Every layer of the view, Hyper's masks included, drawn at `scale` (and Hyper at it when it
    /// is built later).
    func applyBackingScale(_ scale: CGFloat) {
        self.scale = scale
        layer.map(layerTree)?.forEach {
            $0.contentsScale = scale
            $0.rasterizationScale = scale
        }
    }

    // A click on the bubble while another app is in front reaches it at once (PR 405).
    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }

    override func mouseEntered(with event: NSEvent) { pointerIn() }
    override func mouseExited(with event: NSEvent) {
        built?.setHovered(nil)
        // An entry nobody was told of has no exit.
        guard !entryOwed else { return entryOwed = false }
        controller?.pointerLeft()
    }

    private func pointerIn() {
        entryOwed = covered || uncoveredAt == pointer()
        guard !entryOwed else { return }
        uncoveredAt = nil
        controller?.pointerEntered()
    }

    /// The hands-free button under the pointer takes its hover colours; nothing otherwise.
    override func mouseMoved(with event: NSEvent) {
        if entryOwed { pointerIn() }
        guard let built, built.handsFree else { return }
        built.setHovered(built.button(at: convert(event.locationInWindow, from: nil)))
    }

    /// VoiceOver's ✕ and ✓ while they show (the web pill's labels), after the view's own children.
    override func accessibilityChildren() -> [Any]? {
        (super.accessibilityChildren() ?? []) + handsFreeElements
    }

    /// The buttons' VoiceOver elements and tooltips follow whether they show: added when the
    /// hands-free pill shows, removed when it goes or the bubble hides.
    func refreshHandsFreeAids() {
        let shows = live && built?.buttonsShown == true
        guard shows == handsFreeElements.isEmpty else { return }
        handsFreeElements = handsFreeAids(shows)
        NSAccessibility.post(element: self, notification: .layoutChanged)
    }

    func buttonFrame(_ button: HyperButton) -> CGRect? { built?.buttonFrame(button) }

    func press(_ button: HyperButton) -> Bool { controller?.pressButton(button) ?? false }

    /// The hands-free button at a screen point, with the panel at `origin`; nil when none shows.
    func handsFreeButton(at point: NSPoint, origin: NSPoint) -> HyperButton? {
        guard let built else { return nil }
        return built.button(at: CGPoint(x: point.x - origin.x, y: point.y - origin.y))
    }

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
        controller.pressBegan(at: window.convertPoint(toScreen: event.locationInWindow))
        if let built, built.handsFree {
            built.setHovered(built.button(at: convert(event.locationInWindow, from: nil)))
        }
        let tick = 1.0 / Double(max(window.screen?.maximumFramesPerSecond ?? 60, 60))
        while true {
            let next = window.nextEvent(
                matching: [.leftMouseDragged, .leftMouseUp],
                until: Date(timeIntervalSinceNow: tick), inMode: .eventTracking, dequeue: true)
            controller.eventTime = next?.timestamp ?? ProcessInfo.processInfo.systemUptime
            // A release elsewhere ends the press too.
            if next?.type == .leftMouseUp || (next == nil && NSEvent.pressedMouseButtons & 1 == 0) {
                controller.pressEnded(at: NSEvent.mouseLocation)
                // No mouse moves come during the press: the hover follows where it let go.
                if let built, built.handsFree {
                    built.setHovered(built.button(at: convert(window.mouseLocationOutsideOfEventStream, from: nil)))
                }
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
        // The pointer where the button came up: the mouse-up's own location when this loop sees
        // it, else (`performDrag` took it) where the pointer is now.
        var released = NSEvent.mouseLocation
        while NSEvent.pressedMouseButtons & 1 != 0 {
            let next = window.nextEvent(
                matching: [.leftMouseDragged, .leftMouseUp],
                until: Date(timeIntervalSinceNow: tick), inMode: .eventTracking, dequeue: true)
            controller.eventTime = next?.timestamp ?? ProcessInfo.processInfo.systemUptime
            if let up = next, up.type == .leftMouseUp {
                released = window.convertPoint(toScreen: up.locationInWindow)
                break
            }
            released = NSEvent.mouseLocation
            controller.sampleDrag(at: released)
        }
        controller.windowServerDragEnded(at: released)
    }
}

/// A view that draws the hands-free ✕ and ✓: Hyper's, and the black pill's (spec 1364).
@MainActor
protocol HandsFreeButtons: NSView {
    /// A button's circle in the view, or nil when it does not show.
    func buttonFrame(_ button: HyperButton) -> CGRect?
    /// VoiceOver pressed it; whether it did anything.
    func press(_ button: HyperButton) -> Bool
}

extension HandsFreeButtons {
    /// The buttons' VoiceOver elements, with their tooltips set, while they show; none after. The
    /// view keeps them, then says its layout changed.
    func handsFreeAids(_ shows: Bool) -> [HandsFreeElement] {
        removeAllToolTips()
        let elements = shows ? [HyperButton.cancel, .finish].map { HandsFreeElement($0, in: self) } : []
        for element in elements {
            if let frame = buttonFrame(element.button) {
                addToolTip(frame, owner: element.toolTip as NSString, userData: nil)
            }
        }
        return elements
    }

    /// A button's circle in screen points, or nil when it does not show.
    func screenFrame(of button: HyperButton) -> NSRect? {
        guard let frame = buttonFrame(button) else { return nil }
        let inWindow = convert(frame, to: nil)
        return window?.convertToScreen(inWindow) ?? inWindow
    }
}

/// One hands-free button for VoiceOver (review of PR 515): the web pill's `aria-label` and
/// tooltip, its circle on screen, and a press that acts as a click on it.
final class HandsFreeElement: NSAccessibilityElement {
    let button: HyperButton
    /// Read only on the main thread, where AppKit asks (the view is main-actor bound).
    nonisolated(unsafe) private weak var view: (any HandsFreeButtons)?

    /// The web pill's tooltips (`title` in app/web/src/pill/Pill.svelte).
    var toolTip: String { button == .cancel ? "Cancel (Esc)" : "Done, paste" }

    @MainActor
    init(_ button: HyperButton, in view: any HandsFreeButtons) {
        self.button = button
        self.view = view
        super.init()
        setAccessibilityRole(.button)
        // The web pill's `aria-label`s.
        setAccessibilityLabel(button == .cancel ? "Cancel dictation" : "Done, paste")
        setAccessibilityHelp(toolTip)
        setAccessibilityParent(view)
    }

    // AppKit asks on the main thread; the overrides are nonisolated in its declaration.
    override func accessibilityFrame() -> NSRect {
        let (view, button) = (self.view, self.button)
        return MainActor.assumeIsolated { view?.screenFrame(of: button) ?? .zero }
    }

    override func accessibilityPerformPress() -> Bool {
        let (view, button) = (self.view, self.button)
        return MainActor.assumeIsolated { view?.press(button) ?? false }
    }
}
