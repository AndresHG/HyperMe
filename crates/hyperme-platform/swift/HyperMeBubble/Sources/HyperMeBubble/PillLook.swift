// The black dictation pill's look (spec 1364): the one place to change its size of bars, dot, buttons
// and digits, its fade, and whether it is used at all. Its width and place are Rust's
// (`hyperme_core::geometry::dictation_pill`); its colours are the web pill's, from tokens.css.
import AppKit
import QuartzCore

/// Who draws a dictation while Hyper shows (spec 1364, R-19): the black pill over him, or Hyper
/// himself, lying down as the white and violet glass pill.
enum DictationLook { case black, glass }

/// The one constant that chooses it. Tests pass their own.
let dictationLook = DictationLook.black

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
    /// How far a bar goes to a higher level at once, and to a lower one: it falls softly (#1435).
    static let barRise: CGFloat = 0.9
    static let barFall: CGFloat = 0.16
    /// How many levels, about 25 a second, the voice takes from a bar to the next one outwards: it was
    /// one, and too fast for the owner (31 December 2026).
    static let barLag = 2
    /// The change with Hyper with Reduce motion: opacity only (R-9). Otherwise it is the visor's.
    static let fade = Tokens.Motion.fast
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

/// The black pill's drawing. The layers hold the finished pill; the change with Hyper is animations
/// over them (PillVisor.swift).
final class PillLayer: CALayer {
    /// The capsule and the bars, placed from the pill's middle, so they travel and lean together.
    private let body = CALayer()
    let capsule = CALayer()
    /// Always eleven, the sixth in the middle: a narrow pill hides the outer ones.
    private(set) var bars: [CALayer] = []
    /// What a held pill has and a hands-free one has not, and the reverse.
    private let heldParts = CALayer()
    private let freeParts = CALayer()
    private let dot = CALayer()
    private let cancel = CALayer()
    private let finish = CALayer()
    private let digits = CAShapeLayer()
    private(set) var handsFree = false
    private(set) var countdown: UInt8 = 0
    private(set) var hovered: HyperButton?
    /// 1 once told to be the pill, 0 once told to go.
    private var open: CGFloat = 0
    /// Where the last change set out from.
    private var began: CGFloat = 0
    /// Going back to Hyper as the visor: his eyes show even from the digits.
    private var eyesBack = false
    /// The last levels, the newest first: each bar takes the level `barLag` after its neighbour
    /// nearer the middle, so the voice runs outwards with no timer.
    private var levels = [CGFloat](repeating: 0, count: PillLook.mostBars / 2 * PillLook.barLag + 1)
    /// The capsule as drawn now (a closure so tests can hold a change half way).
    lazy var capsuleShown: () -> CALayer? = { [unowned self] in capsule.presentation() }
    private static let visorKey = "visor"
    private static let freeKey = "visorFree"
    #if DEBUG
    /// How many levels were drawn (tests).
    private(set) var levelsDrawn = 0
    #endif

    override init() {
        super.init()
        isGeometryFlipped = true
        opacity = 0
        capsule.backgroundColor = Tokens.Color.pillBg.cgColor
        capsule.borderColor = Tokens.Color.pillBorder.cgColor
        capsule.borderWidth = 1
        body.addSublayer(capsule)
        for i in 0..<PillLook.mostBars {
            let bar = CALayer()
            bar.backgroundColor = Tokens.Color.pillLabel.cgColor
            bar.cornerRadius = PillLook.barWidth / 2
            bar.bounds = CGRect(x: 0, y: 0, width: PillLook.barWidth, height: PillLook.barHeights.lowerBound)
            bar.position = CGPoint(x: Self.out(i) * PillLook.barStep, y: 0)
            body.addSublayer(bar)
            bars.append(bar)
        }
        addSublayer(body)
        dot.backgroundColor = Tokens.Color.recording.cgColor
        dot.cornerRadius = PillLook.dot / 2
        heldParts.addSublayer(dot)
        addSublayer(heldParts)
        for (button, layer) in [(HyperButton.cancel, cancel), (.finish, finish)] {
            layer.bounds = CGRect(x: 0, y: 0, width: PillLook.button, height: PillLook.button)
            layer.cornerRadius = PillLook.button / 2
            layer.addSublayer(HyperLayer.glyph(button, radius: PillLook.button / 2))
            freeParts.addSublayer(layer)
        }
        addSublayer(freeParts)
        digits.fillColor = Tokens.Color.pillLabel.cgColor
        digits.bounds = CGRect(x: 0, y: 0, width: 40, height: PillLook.digits)
        addSublayer(digits)
        colourButtons()
    }

    /// A bar's place from the middle one, -5 to 5.
    private static func out(_ i: Int) -> CGFloat { CGFloat(i - PillLook.mostBars / 2) }

    override init(layer: Any) { super.init(layer: layer) }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("not used") }

    /// The pill at `size`, held or hands-free. With `slide`, how far its middle was from where it is
    /// now, a held one opens to hands-free from the size it had; without, it changes at once.
    func draw(size: CGSize, handsFree: Bool, slide: CGFloat? = nil) {
        guard size != bounds.size || handsFree != self.handsFree else { return }
        let before = bounds.width
        self.handsFree = handsFree
        if !handsFree { hovered = nil }
        atOnce {
            frame = CGRect(origin: .zero, size: size)
            let middle = CGPoint(x: size.width / 2, y: size.height / 2)
            body.position = middle
            capsule.bounds = CGRect(origin: .zero, size: size)
            capsule.cornerRadius = size.height / 2
            dot.frame = CGRect(
                x: PillLook.dotLeft, y: middle.y - PillLook.dot / 2, width: PillLook.dot, height: PillLook.dot)
            heldParts.opacity = handsFree ? 0 : 1
            freeParts.opacity = handsFree ? 1 : 0
            for (button, layer) in [(HyperButton.cancel, cancel), (.finish, finish)] { layer.frame = circle(button) }
            digits.position = middle
            colourButtons()
            showBars()
        }
        let moves = slide.map { freeMoves(before: before, slide: $0) } ?? []
        stop(Self.freeKey)
        play(moves, VisorChange(from: 0, to: 1), Self.freeKey)
    }

    // MARK: The change with Hyper

    /// How open the pill is on screen now: read from the capsule's height, which only this change
    /// moves.
    var openShown: CGFloat {
        guard capsule.animation(forKey: "\(Self.visorKey).bounds.size") != nil else { return open }
        // Not drawn even once yet: still where it set out from.
        guard let shown = capsuleShown() else { return began }
        return part(shown.bounds.height, VisorSpot.size.height, bounds.height)
    }

    /// Becomes the pill, or goes back, from what is on screen, in the time returned: to or from
    /// Hyper's visor at `spot`, in this layer's points; with none (Reduce motion) by the plain fade.
    @MainActor
    @discardableResult
    func change(open next: Bool, spot: VisorSpot?) -> TimeInterval {
        let change = VisorChange(from: openShown, to: next ? 1 : 0)
        // One commit, so no frame shows the end of the change before its start.
        CATransaction.begin()
        defer { CATransaction.commit() }
        (began, open) = (change.from, change.to)
        eyesBack = !next && spot != nil
        // The digits go before the eyes come back, so their two bars stand in for them.
        atOnce { showBars() }
        guard let spot else {
            stop(Self.visorKey)
            PillLook.fade(self, to: next ? 1 : 0)
            return PillLook.fade
        }
        atOnce { opacity = next ? 1 : 0 }
        stop(Self.visorKey)
        play(visorMoves(spot), change, Self.visorKey)
        add(change.animation(VisorMove(layer: self, keyPath: "opacity") { part($0, 0, 0.2) }), forKey: PillLook.fadeKey)
        return VisorChange.duration
    }

    /// Gone at once, with nothing left running.
    @MainActor
    func close() {
        open = 0
        eyesBack = false
        stop(Self.visorKey)
        stop(Self.freeKey)
        PillLook.set(self, to: 0)
        setCountdown(0)
    }

    /// Every part's way from Hyper's visor at `spot` to the pill.
    func visorMoves(_ spot: VisorSpot) -> [VisorMove] {
        let size = bounds.size
        let (visor, middle) = (VisorSpot.size, CGPoint(x: size.width / 2, y: size.height / 2))
        var moves = [
            VisorMove(layer: body, keyPath: "position", additive: true) { u in
                CGPoint(x: (spot.centre.x - middle.x) * (1 - u), y: (spot.centre.y - middle.y) * (1 - u))
            },
            VisorMove(layer: body, keyPath: "transform.rotation.z", additive: true) { spot.tilt * (1 - $0) },
            VisorMove(layer: capsule, keyPath: "bounds.size", additive: true) { u in
                CGSize(width: (visor.width - size.width) * (1 - u), height: (visor.height - size.height) * (1 - u))
            },
            VisorMove(layer: capsule, keyPath: "cornerRadius", additive: true) {
                (visor.height - size.height) / 2 * (1 - $0)
            },
        ]
        // The dot and the buttons show once the capsule's end has passed them.
        func inside(_ layer: CALayer, right: Bool) -> VisorMove {
            let seat = right ? size.width - layer.position.x : layer.position.x
            let start = (right ? size.width - spot.centre.x : spot.centre.x) - visor.width / 2
            return VisorMove(layer: layer, keyPath: "opacity") { part(seat - start * (1 - $0), 11, 17) }
        }
        moves += [inside(dot, right: false), inside(cancel, right: false), inside(finish, right: true)]
        if countdown > 0 { moves.append(VisorMove(layer: digits, keyPath: "opacity") { part($0, 0.6, 1) }) }
        for (i, bar) in bars.enumerated() where !bar.isHidden {
            let out = abs(Self.out(i))
            moves += out == 1 ? eyeMoves(bar, spot.eyes[Self.out(i) < 0 ? 0 : 1], height: spot.eyeHeight) : [
                VisorMove(layer: bar, keyPath: "opacity") { part($0, 0.3 + out * 0.08, 0.6 + out * 0.08) },
                VisorMove(layer: bar, keyPath: "transform.scale.y") { part($0, 0.3 + out * 0.08, 0.6 + out * 0.08) },
            ]
        }
        return moves
    }

    /// A bar beside the middle one, from the eye it is on Hyper.
    private func eyeMoves(_ bar: CALayer, _ eye: CGPoint, height: CGFloat) -> [VisorMove] {
        let (at, size) = (bar.position, bar.bounds.size)
        var moves = [
            VisorMove(layer: bar, keyPath: "position", additive: true) { u in
                CGPoint(x: (eye.x - at.x) * (1 - u), y: (eye.y - at.y) * (1 - u))
            },
            VisorMove(layer: bar, keyPath: "bounds.size", additive: true) { u in
                CGSize(width: (VisorSpot.eyeWidth - size.width) * (1 - u), height: (height - size.height) * (1 - u))
            },
            VisorMove(layer: bar, keyPath: "cornerRadius", additive: true) {
                (VisorSpot.eyeWidth - size.width) / 2 * (1 - $0)
            },
            VisorMove(layer: bar, keyPath: "backgroundColor") { eyeColour($0) },
        ]
        if countdown > 0 { moves.append(VisorMove(layer: bar, keyPath: "opacity") { 1 - part($0, 0.6, 1) }) }
        return moves
    }

    /// Held to hands-free: the ends open from where they were, the dot goes and ✕ and ✓ come up in
    /// place.
    func freeMoves(before width: CGFloat, slide: CGFloat) -> [VisorMove] {
        let more = width - bounds.width
        return [
            VisorMove(layer: body, keyPath: "position", additive: true) { CGPoint(x: slide * (1 - $0), y: 0) },
            VisorMove(layer: capsule, keyPath: "bounds.size", additive: true) { CGSize(width: more * (1 - $0), height: 0) },
            VisorMove(layer: heldParts, keyPath: "opacity") { 1 - part($0, 0, 0.5) },
            // The dot goes with the capsule's left end, and the digits with its middle.
            VisorMove(layer: heldParts, keyPath: "position", additive: true) {
                CGPoint(x: (slide - more / 2) * (1 - $0), y: 0)
            },
            VisorMove(layer: digits, keyPath: "position", additive: true) { CGPoint(x: slide * (1 - $0), y: 0) },
            VisorMove(layer: freeParts, keyPath: "opacity") { part($0, 0.4, 1) },
            VisorMove(layer: cancel, keyPath: "transform.scale") { 0.5 + 0.5 * $0 },
            VisorMove(layer: finish, keyPath: "transform.scale") { 0.5 + 0.5 * $0 },
        ]
    }

    private func play(_ moves: [VisorMove], _ change: VisorChange, _ key: String) {
        // One layer has several: each its own key, from its property.
        for move in moves { move.layer.add(change.animation(move), forKey: "\(key).\(move.keyPath)") }
    }

    private func stop(_ key: String) {
        for layer in layerTree(self) {
            for name in layer.animationKeys() ?? [] where name.hasPrefix("\(key).") { layer.removeAnimation(forKey: name) }
        }
    }

    // MARK: The voice and the seconds left

    /// A new recording starts from silence.
    func hush() {
        levels = levels.map { _ in 0 }
        atOnce { layoutBars() }
    }

    /// The next level: a bar rises to it at once and falls to it softly.
    func setLevel(_ level: CGFloat) {
        let (next, last) = (min(max(level, 0), 1), levels[0])
        let soft = last + (next - last) * (next > last ? PillLook.barRise : PillLook.barFall)
        levels = [soft] + levels.dropLast()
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
            showBars()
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

    /// Which bars show: as many as the width takes, none under the digits; while it goes back from
    /// the digits, the two of the eyes.
    private func showBars() {
        let shown = CGFloat(PillLook.bars(width: bounds.width, handsFree: handsFree) / 2)
        for (i, bar) in bars.enumerated() {
            let out = abs(Self.out(i))
            bar.isHidden = countdown > 0 ? !(eyesBack && out == 1) : out > shown
        }
        layoutBars()
    }

    /// The bars' heights, and nothing else: it runs 30 times a second (#1659).
    private func layoutBars() {
        let middle = CGFloat(PillLook.bars(width: bounds.width, handsFree: handsFree) / 2)
        let (low, high) = (PillLook.barHeights.lowerBound, PillLook.barHeights.upperBound)
        for (i, bar) in bars.enumerated() where !bar.isHidden {
            let out = Self.out(i)
            // The web pill's shape: the middle bars reach higher.
            let shape = 0.55 + 0.45 * cos(out / (middle + 1) * .pi / 2)
            let height = low + (high - low) * levels[Int(abs(out)) * PillLook.barLag] * shape
            // A tenth of a point is a tenth of a pixel at each end: nobody sees it.
            guard abs(height - bar.bounds.height) >= 0.1 else { continue }
            bar.bounds.size.height = height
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
