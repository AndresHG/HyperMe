// Spec 1049 slice 6 (5.2, 5.3): the grip that resizes the quick panel, and the hop's motion. Swift
// reports what the pointer asks for and draws where Rust puts the panel; the sizes, the sides and
// the frames stay Rust's (R-2, R-4).
import AppKit

/// A corner of the panel; top is AppKit's larger y.
enum QuickPanelCorner: Equatable {
    case topLeft, topRight, bottomLeft, bottomRight

    var top: Bool { self == .topLeft || self == .topRight }
    var left: Bool { self == .topLeft || self == .bottomLeft }
}

/// A side byte's direction from Hyper on x: −1 left, 1 right, 0 straight above or below.
private func xSign(_ side: UInt8) -> CGFloat {
    switch side {
    case 1, 4: -1
    case 3, 6: 1
    default: 0
    }
}

/// A side byte's direction from Hyper on y (AppKit's, up is larger): 1 above, −1 below.
private func ySign(_ side: UInt8) -> CGFloat { side <= 3 ? 1 : -1 }

/// The grip's corner (5.3, spec 391 R-38): the one farthest from Hyper. Above or below comes from
/// the side; left or right too beside Hyper. Straight above or below, the panel leans to one side
/// of Hyper's middle and the grip is on that side, top left when it is centred (as Rust's
/// `geometry::layout`). Swift places nothing: the side and both frames are Rust's.
func gripCorner(side: UInt8, panel: NSRect, hyper: NSRect?) -> QuickPanelCorner {
    let left: Bool
    switch xSign(side) {
    case ..<0: left = true
    case 0: left = hyper.map { panel.midX <= $0.midX + 1e-6 } ?? true
    default: left = false
    }
    switch (ySign(side) > 0, left) {
    case (true, true): return .topLeft
    case (true, false): return .topRight
    case (false, true): return .bottomLeft
    case (false, false): return .bottomRight
    }
}

/// Whether the panel is centred over Hyper, straight above or below (within half a point, as
/// Rust's `geometry::panel_resize`): there a resize keeps the middle and grows the panel evenly
/// both ways, so the grip's move across counts twice.
func gripCentred(side: UInt8, panel: NSRect, hyper: NSRect?) -> Bool {
    guard xSign(side) == 0, let hyper else { return false }
    return abs(panel.midX - hyper.midX) < 0.5
}

/// The hop's motion (5.2): 200 ms, the old panel sliding 16 pt away from Hyper and fading out over
/// the first 80 ms, the new one sliding in 16 pt and fading in over the last 120 ms; with Reduce
/// motion a 100 ms cross-fade (half out, half in) with nothing sliding. And the grip's reset: a
/// 180 ms spring, none with Reduce motion.
enum QuickPanelHop {
    /// No token for this one: spec 1049, 5.2.
    static let out: TimeInterval = 0.08
    static let into = Tokens.Motion.fast
    /// Each half of the cross-fade with Reduce motion; no token either.
    static let reduced: TimeInterval = 0.05
    static let distance = Tokens.Space.n4
    /// The place that answers the grip's reset springs this long; no other place does.
    static let spring = Tokens.Motion.base
    /// The key of the hop's animation on the panel's content.
    static let key = "quickPanel.hop"

    /// The hop at `t` seconds from its start, linear in each phase: the content's opacity, its
    /// distance from its place away from Hyper, and whether it shows on the new side yet. The
    /// animations run the same values, eased; the render test draws its frames from this.
    static func look(at t: TimeInterval, reduced: Bool = false) -> (opacity: CGFloat, distance: CGFloat, arrived: Bool) {
        let first = reduced ? Self.reduced : out
        let second = reduced ? Self.reduced : into
        let slide = reduced ? 0 : distance
        if t < first {
            let p = CGFloat(max(t, 0) / first)
            return (1 - p, slide * p, false)
        }
        let p = CGFloat(min((t - first) / second, 1))
        return (p, slide * (1 - p), true)
    }

    /// The unit direction away from Hyper on `side`, along the axes the hop from `from` to `to`
    /// crossed (both at once for a corner hop; for a hop that crossed none, as a place from Rust
    /// on the same side, the axis beside Hyper, else above or below).
    static func away(from: UInt8, to: UInt8, on side: UInt8) -> CGVector {
        var x = xSign(from) != xSign(to) ? xSign(side) : 0
        var y = ySign(from) != ySign(to) ? ySign(side) : 0
        if x == 0, y == 0 {
            if xSign(side) != 0 { x = xSign(side) } else { y = ySign(side) }
        }
        let length = (x * x + y * y).squareRoot()
        return CGVector(dx: x / length, dy: y / length)
    }

    /// The spring's progress at `u` (0 to 1 of its time): critically damped, so the panel never
    /// passes the size Rust gave, which Rust fitted inside the usable area.
    static func springProgress(_ u: Double) -> Double {
        guard u < 1 else { return 1 }
        let k = 7.0
        return 1 - exp(-k * u) * (1 + k * u)
    }

    /// `value` at each step of the 180 ms spring, for a keyframe animation on a layer (120 a second).
    static func springValues<T>(_ value: (CGFloat) -> T) -> [T] {
        let steps = Int((spring * 120).rounded(.up))
        return (0...steps).map { value(CGFloat(springProgress(Double($0) / Double(steps)))) }
    }
}

/// The grip (5.3, R-38): two short lines in the panel's corner farthest from Hyper. A drag reports
/// the size the pointer asks for, from the size at the press, on every move and once more at the
/// release (`done`); a double-click asks for the default size. It changes no frame itself: Rust
/// clamps the size and places the panel (R-39). Its window is never key, and nothing here takes
/// the keyboard or activates the app (R-42).
final class QuickPanelGrip: NSView {
    /// Its square, inside the panel's 12 pt content inset, so it covers nothing.
    static let size = Tokens.Space.n3

    var corner = QuickPanelCorner.topLeft {
        didSet {
            guard corner != oldValue else { return }
            place()
            drawLines()
            window?.invalidateCursorRects(for: self)
        }
    }
    /// The panel is centred over Hyper (`gripCentred`): the width changes by twice the move across.
    var centred = false
    /// The size asked for, and whether the button is up.
    var onResize: ((NSSize, Bool) -> Void)?
    var onReset: (() -> Void)?
    /// Where the pointer is, in screen points; tests replace it. Not the event's own place, which
    /// is inside a window that Rust moves between two events.
    var pointer: @MainActor (NSEvent) -> NSPoint = { _ in NSEvent.mouseLocation }
    /// The press: where it was, the panel's size then, the grip's corner and whether the panel was
    /// centred over Hyper. They hold until the release, wherever a slide takes the panel.
    private var press: (point: NSPoint, size: NSSize, corner: QuickPanelCorner, centred: Bool)?
    /// The size last reported during this drag.
    private var reported: NSSize?
    private let lines = CAShapeLayer()

    /// A drag of the grip runs: the grip keeps its corner (`placeGrip`).
    var dragging: Bool { press != nil }

    init() {
        super.init(frame: NSRect(x: 0, y: 0, width: Self.size, height: Self.size))
        wantsLayer = true
        // Not the tertiary label: that is a disabled control's (docs/DESIGN.md, "Behaviour").
        lines.strokeColor = Tokens.Color.pillLabelSecondary.cgColor
        lines.fillColor = nil
        lines.lineWidth = Tokens.Size.borderWidth
        lines.lineCap = .round
        lines.frame = bounds
        layer?.addSublayer(lines)
        setAccessibilityElement(true)
        setAccessibilityRole(.handle)
        setAccessibilityLabel("Resize")
        setAccessibilityIdentifier("grip")
        drawLines()
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("not used") }

    /// Into its corner of the panel's content, again on every resize of it (`QuickPanelView`).
    func place() {
        guard let superview else { return }
        let b = superview.bounds
        setFrameOrigin(NSPoint(
            x: corner.left ? b.minX : b.maxX - Self.size, y: corner.top ? b.maxY - Self.size : b.minY))
    }

    /// The lines, turned to face the corner. Nothing animates (5.8).
    private func drawLines() {
        // Two lines across the diagonal into the corner, inside the panel's 12 pt rounded corner:
        // the shorter nearer the corner, about a point clear of the panel's border.
        let c = NSPoint(x: corner.left ? 0 : Self.size, y: corner.top ? Self.size : 0)
        let u = CGVector(dx: (corner.left ? 1 : -1) / 2.0.squareRoot(), dy: (corner.top ? -1 : 1) / 2.0.squareRoot())
        let v = CGVector(dx: -u.dy, dy: u.dx)
        let path = CGMutablePath()
        for (t, h) in [(8.0, 2.5), (11.5, 5.0)] as [(CGFloat, CGFloat)] {
            let m = NSPoint(x: c.x + u.dx * t, y: c.y + u.dy * t)
            path.move(to: NSPoint(x: m.x - v.dx * h, y: m.y - v.dy * h))
            path.addLine(to: NSPoint(x: m.x + v.dx * h, y: m.y + v.dy * h))
        }
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        lines.path = path
        CATransaction.commit()
    }

    override func viewDidMoveToSuperview() {
        super.viewDidMoveToSuperview()
        place()
    }

    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }

    override func resetCursorRects() {
        if #available(macOS 15, *) {
            let position: NSCursor.FrameResizePosition = switch corner {
            case .topLeft: .topLeft
            case .topRight: .topRight
            case .bottomLeft: .bottomLeft
            case .bottomRight: .bottomRight
            }
            addCursorRect(bounds, cursor: .frameResize(position: position, directions: .all))
        }
    }

    override func mouseDown(with event: NSEvent) {
        reported = nil
        guard event.clickCount < 2 else {
            press = nil
            onReset?()
            return
        }
        press = (pointer(event), window?.frame.size ?? .zero, corner, centred)
    }

    /// The panel closed: a release that never comes ends nothing later.
    func letGo() {
        press = nil
        reported = nil
    }

    override func mouseDragged(with event: NSEvent) {
        guard let press else { return }
        let size = asked(press, pointer(event))
        guard size != (reported ?? asked(press, press.point)) else { return }
        reported = size
        onResize?(size, false)
    }

    override func mouseUp(with event: NSEvent) {
        guard let press else { return }
        self.press = nil
        let size = asked(press, pointer(event))
        // A click that never moved, by a whole point, asks for nothing.
        if reported != nil || size != asked(press, press.point) { onResize?(size, true) }
        reported = nil
    }

    /// The size the pointer asks for: the press's size grown by the pointer's move toward the
    /// grip's corner, so the grip stays under the pointer with the corner by Hyper fixed; on a
    /// panel centred over Hyper, which grows evenly both ways, twice the move across. Not
    /// clamped: Rust owns the limits (R-39). Whole points, as the remembered size is.
    private func asked(
        _ press: (point: NSPoint, size: NSSize, corner: QuickPanelCorner, centred: Bool), _ point: NSPoint
    ) -> NSSize {
        let across: CGFloat = (press.centred ? 2 : 1) * (press.corner.left ? -1 : 1)
        let up: CGFloat = press.corner.top ? 1 : -1
        return NSSize(
            width: (press.size.width + across * (point.x - press.point.x)).rounded(),
            height: (press.size.height + up * (point.y - press.point.y)).rounded())
    }
}
