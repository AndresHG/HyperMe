// The black dictation pill's look (spec 1364): the one place to change its size of bars, dot, buttons
// and digits, its fade, and whether it is used at all. Its width and place are Rust's
// (`hyperme_core::geometry::dictation_pill`); its colours are the web pill's, from tokens.css.
import AppKit
import QuartzCore

/// Who draws a dictation while Hyper shows (spec 1364, R-19): the black pill over him, or Hyper
/// himself, lying down as the white and violet glass pill.
enum DictationLook { case black, glass }

/// The one constant that chooses it. Tests pass their own.
let dictationLook = DictationLook.glass

/// The pill's measures, in points: the web pill's (app/web/src/pill/Pill.svelte, voice.ts).
enum PillLook {
    static let dot: CGFloat = 8
    static let dotLeft: CGFloat = 14
    static let button: CGFloat = 20
    static let buttonInset: CGFloat = 8
    /// A press this far outside a button still hits it.
    static let buttonSlop: CGFloat = 2
    static let barWidth: CGFloat = 3
    static let barStep: CGFloat = 6
    static let barHeights: ClosedRange<CGFloat> = 3...20
    static let mostBars = 11
    static let digits: CGFloat = 13
    /// The change with Hyper: opacity only, for everybody (R-9).
    static let fade: TimeInterval = 0.12
    static let fadeKey = "pillFade"

    /// As many bars as leave `barStep` clear of the dot or the buttons, the middle one in the
    /// middle: 11 at 120 and 140 pt; at 96 pt, 7 held and 5 hands-free (R-7).
    static func bars(width: CGFloat, handsFree: Bool) -> Int {
        let edge = handsFree ? buttonInset + button : dotLeft + dot
        let room = width - 2 * (edge + barStep)
        return min(mostBars, max(0, Int((room + barStep - barWidth) / barStep)))
    }

    /// `layer` to `opacity`, from the opacity on screen, so a change cut short goes on from there.
    @MainActor
    static func fade(_ layer: CALayer, to opacity: Float) {
        let from = layer.presentation()?.opacity ?? layer.opacity
        set(layer, to: opacity)
        let change = CABasicAnimation(keyPath: "opacity")
        change.fromValue = from
        change.toValue = opacity
        change.duration = fade
        change.timingFunction = CAMediaTimingFunction(name: .linear)
        layer.add(change, forKey: fadeKey)
    }

    /// `layer` at `opacity` at once.
    @MainActor
    static func set(_ layer: CALayer, to opacity: Float) {
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        layer.removeAnimation(forKey: fadeKey)
        layer.opacity = opacity
        CATransaction.commit()
    }
}

/// The black pill's drawing. Every change is at once: only the whole layer's opacity is animated.
final class PillLayer: CALayer {
    private let dot = CALayer()
    private(set) var bars: [CALayer] = []
    private let cancel = CALayer()
    private let finish = CALayer()
    private let digits = CAShapeLayer()
    private(set) var handsFree = false
    private(set) var countdown: UInt8 = 0
    private(set) var hovered: HyperButton?
    /// The last levels, the newest first: each bar takes the level one after its neighbour nearer
    /// the middle, so the voice runs outwards with no timer.
    private var levels = [CGFloat](repeating: 0, count: PillLook.mostBars / 2 + 1)
    #if DEBUG
    /// How many levels were drawn (tests).
    private(set) var levelsDrawn = 0
    #endif

    override init() {
        super.init()
        isGeometryFlipped = true
        backgroundColor = Tokens.Color.pillBg.cgColor
        borderColor = Tokens.Color.pillBorder.cgColor
        borderWidth = 1
        opacity = 0
        dot.backgroundColor = Tokens.Color.recording.cgColor
        dot.cornerRadius = PillLook.dot / 2
        addSublayer(dot)
        for _ in 0..<PillLook.mostBars {
            let bar = CALayer()
            bar.backgroundColor = Tokens.Color.pillLabel.cgColor
            bar.cornerRadius = PillLook.barWidth / 2
            addSublayer(bar)
            bars.append(bar)
        }
        for (button, layer) in [(HyperButton.cancel, cancel), (.finish, finish)] {
            layer.bounds = CGRect(x: 0, y: 0, width: PillLook.button, height: PillLook.button)
            layer.cornerRadius = PillLook.button / 2
            layer.addSublayer(HyperLayer.glyph(button, radius: PillLook.button / 2))
            addSublayer(layer)
        }
        digits.fillColor = Tokens.Color.pillLabel.cgColor
        digits.bounds = CGRect(x: 0, y: 0, width: 40, height: PillLook.digits)
        addSublayer(digits)
        colourButtons()
    }

    override init(layer: Any) { super.init(layer: layer) }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("not used") }

    /// The pill at `size`, held or hands-free.
    func draw(size: CGSize, handsFree: Bool) {
        guard size != bounds.size || handsFree != self.handsFree else { return }
        self.handsFree = handsFree
        if !handsFree { hovered = nil }
        atOnce {
            frame = CGRect(origin: .zero, size: size)
            cornerRadius = size.height / 2
            let middle = size.height / 2
            dot.frame = CGRect(
                x: PillLook.dotLeft, y: middle - PillLook.dot / 2, width: PillLook.dot, height: PillLook.dot)
            dot.isHidden = handsFree
            for (button, layer) in [(HyperButton.cancel, cancel), (.finish, finish)] {
                layer.frame = circle(button)
                layer.isHidden = !handsFree
            }
            digits.position = CGPoint(x: size.width / 2, y: middle)
            colourButtons()
            layoutBars()
        }
    }

    /// A new recording starts from silence.
    func hush() {
        levels = levels.map { _ in 0 }
        atOnce { layoutBars() }
    }

    func setLevel(_ level: CGFloat) {
        levels = [min(max(level, 0), 1)] + levels.dropLast()
        #if DEBUG
        levelsDrawn += 1
        #endif
        atOnce { layoutBars() }
    }

    /// The seconds left, "0:09", in place of the bars; 0 gives them back.
    func setCountdown(_ left: UInt8) {
        guard left != countdown else { return }
        countdown = left
        atOnce {
            digits.path = left == 0
                ? nil
                : HyperLayer.outline(String(format: "0:%02d", left), size: PillLook.digits, in: digits.bounds)
            layoutBars()
        }
    }

    func setHovered(_ button: HyperButton?) {
        let next = handsFree ? button : nil
        guard next != hovered else { return }
        hovered = next
        atOnce { colourButtons() }
    }

    /// A button's circle, the same from the top or the bottom: both stand in the middle.
    func circle(_ button: HyperButton) -> CGRect {
        let x = button == .cancel ? PillLook.buttonInset : bounds.width - PillLook.buttonInset - PillLook.button
        return CGRect(
            x: x, y: (bounds.height - PillLook.button) / 2, width: PillLook.button, height: PillLook.button)
    }

    /// The hands-free button at a point of the pill.
    func button(at point: CGPoint) -> HyperButton? {
        guard handsFree else { return nil }
        return [HyperButton.cancel, .finish].first {
            let circle = circle($0)
            return hypot(point.x - circle.midX, point.y - circle.midY) <= PillLook.button / 2 + PillLook.buttonSlop
        }
    }

    private func layoutBars() {
        let shown = PillLook.bars(width: bounds.width, handsFree: handsFree)
        let middle = CGFloat(shown - 1) / 2
        for (i, bar) in bars.enumerated() {
            bar.isHidden = countdown > 0 || i >= shown
            guard i < shown else { continue }
            let out = CGFloat(i) - middle
            // The web pill's shape: the middle bars reach higher.
            let shape = 0.55 + 0.45 * cos(out / (middle + 1) * .pi / 2)
            let (low, high) = (PillLook.barHeights.lowerBound, PillLook.barHeights.upperBound)
            let height = low + (high - low) * levels[Int(abs(out))] * shape
            bar.frame = CGRect(
                x: bounds.width / 2 + out * PillLook.barStep - PillLook.barWidth / 2,
                y: (bounds.height - height) / 2, width: PillLook.barWidth, height: height)
        }
    }

    private func colourButtons() {
        let (onCancel, onFinish) = (hovered == .cancel, hovered == .finish)
        cancel.backgroundColor = (onCancel ? Tokens.Color.pillPressed : Tokens.Color.pillHover).cgColor
        (cancel.sublayers?.first as? CAShapeLayer)?.strokeColor =
            (onCancel ? Tokens.Color.pillLabel : Tokens.Color.pillLabelSecondary).cgColor
        finish.backgroundColor = (onFinish ? Tokens.Color.doneSoftStrong : Tokens.Color.doneSoft).cgColor
        (finish.sublayers?.first as? CAShapeLayer)?.strokeColor = Tokens.Color.done.cgColor
    }

    private func atOnce(_ change: () -> Void) {
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        change()
        CATransaction.commit()
    }
}
