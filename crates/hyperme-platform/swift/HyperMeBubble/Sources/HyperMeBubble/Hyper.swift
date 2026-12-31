// Hyper, the HyperMe companion, as Core Animation layers (spec 391; the look agreed by the owner on
// 3 December 2026 in docs/ux/hyper.html, the route in docs/research/2026-12-03-companion-avatar.md,
// and round five's answers of 4 December 2026 in docs/ux/hyper-round-5.html).
//
// The look is round five's "more volume" (depth B): the same character made to feel solid, with
// deeper shading and a rim of light, a highlight that slides when Hyper leans, a shadow where it
// floats above the ground, a violet glow from the dot on its head, the face, hands and scarf
// sliding over each other with a little perspective when the head turns, and a thin violet edge on
// the scarf. All of it is still layers: nothing runs at rest.
//
// Modes: still (nothing attached), alive (repeating animations that Core Animation runs on its
// own), listening (the morph into the recording pill, with bars following a voice level set up to
// 30 times a second; the owner chose bars on 4 December 2026), working (looks up while the dot
// circles its head), and done and error (finite effects that settle into a still pose). The panel
// reaction (`setPanel`) turns Hyper to the open quick sheet and lifts the hand on that side.
//
// Every part is laid out in the preview's 120-unit space, y down, and scaled to the layer's size.
// The pose numbers are in HyperPose.swift, the effects in HyperEffects.swift.
import AppKit
import QuartzCore

enum HyperMode: Equatable, Sendable {
    case still
    case alive
    case listening
    /// While HyperMe transcribes and cleans the words (round five, option A).
    case working
    /// A dictation pasted: happy eyes, a spark and a hop, then still. The caller switches back.
    case done
    /// A dictation failed: a worried face, a short shake, then still. The caller switches back.
    case error
}

/// The hands-free pill's two buttons (#167, spec 391): ✕ cancels, ✓ finishes and pastes.
enum HyperButton: Equatable, Sendable {
    case cancel
    case finish
}

/// What waits for the owner, as the mark by Hyper's head shows it (spec 391, D-16 and R-12): the
/// single most urgent kind, which Rust picks (connector, then meeting, then task, then other). The
/// raw values are those of `hm_bubble_set_waiting(kind)`, agreed with the behaviour side on
/// 5 December 2026 (PR 535), so the bubble can pass its byte straight through.
enum HyperWaiting: UInt8, CaseIterable, Sendable {
    case none = 0
    case task = 1
    case meeting = 2
    /// A connector needs a yes.
    case connector = 3
    /// Anything else: a dictionary suggestion now, mail drafts in 0.3.
    case other = 4
}

/// The small movements Hyper makes now and then while waiting.
enum HyperGesture: CaseIterable, Sendable {
    case shake
    case leanLeft
    case leanRight
    case hop
}

private func rgb(_ hex: UInt32, _ alpha: CGFloat = 1) -> CGColor {
    CGColor(
        srgbRed: CGFloat((hex >> 16) & 0xff) / 255, green: CGFloat((hex >> 8) & 0xff) / 255,
        blue: CGFloat(hex & 0xff) / 255, alpha: alpha)
}

/// Standing up and lying down, as in the preview's `G` table (round five's for the shadows and the
/// highlight).
private enum Layout {
    static let body = (stand: CGRect(x: 32, y: 28, width: 56, height: 74), lie: CGRect(x: 8, y: 40, width: 104, height: 40))
    static let dot = (stand: CGPoint(x: 60, y: 13), lie: CGPoint(x: 27, y: 60))
    static let dotScale = (stand: CGFloat(1), lie: CGFloat(1.25))
    static let gloss = (stand: CGRect(x: 38, y: 33, width: 22, height: 10), lie: CGRect(x: 26, y: 42.3, width: 52, height: 6.4))
    /// The bright highlight: centre and half sizes.
    static let spec = (stand: CGRect(x: 45.5, y: 36, width: 5.4, height: 2.3), lie: CGRect(x: 32, y: 45, width: 10, height: 1.5))
    /// The soft shadow on the ground (shifted 3 to the right and 4% wider with volume) and the
    /// darker contact shadow right under Hyper.
    static let ground = (stand: CGRect(x: 31.8, y: 104.5, width: 62.4, height: 9), lie: CGRect(x: 11, y: 84, width: 104, height: 8))
    static let contact = (stand: CGRect(x: 36, y: 103.5, width: 48, height: 6), lie: CGRect(x: 14, y: 81.4, width: 92, height: 5.2))
    static let dotLight = CGRect(x: 45, y: 28, width: 30, height: 10)
    static let trails = [CGRect(x: 7, y: 52, width: 23, height: 9), CGRect(x: 15, y: 66, width: 16, height: 9)]
    static let hands = [CGPoint(x: 19, y: 80), CGPoint(x: 101, y: 80)]
    static let handRadius: CGFloat = 7
    static let visor = CGRect(x: 38, y: 44, width: 44, height: 30)
    static let eyes = [CGFloat(51), 69]
    static let cheeks = [CGFloat(39.5), 80.5]
    /// The bars' span inside the pill, right of the dot.
    static let barSpan: ClosedRange<CGFloat> = 45...99
    static let barCount = 11
    static let barWidth: CGFloat = 3.6
    /// Hands-free (owner, 5 December 2026: "Just mimic, like just copying what we have"): the web
    /// pill's ✕ at the left and ✓ at the right (app/web/src/pill/Pill.svelte, `.hf`), each its
    /// 20 pt button: 24 units here (about 19 pt at 96 pt), with 7 units of glass around it. The web
    /// pill is 140 pt wide and this one about 83 pt, so the ✕ takes the dot's place (the web pill
    /// shows no dot while hands-free), the ✓ mirrors it, and the bars keep their middle seven
    /// between them, 3 units from each button.
    static let cancelCentre = CGPoint(x: 27, y: 60)
    static let finishCentre = CGPoint(x: 93, y: 60)
    static let buttonRadius: CGFloat = 12
    /// The symbols' stroke, as the smile's.
    static let glyphStroke: CGFloat = 2
    /// A press this far outside a button still hits it.
    static let buttonSlop: CGFloat = 2
    static let handsFreeBars = 2...8
    static let handsFreeBarSpan: ClosedRange<CGFloat> = 43.8...76.2
    /// The countdown's digits (#1233), in the bars' place: 13 pt at the bubble's 96, and they
    /// fit between the hands-free buttons.
    static let countdownFont: CGFloat = 16.25
    /// How far the face turns and tips in depth for a full turn or pitch, and the perspective.
    static let faceTurn: CGFloat = 16 * .pi / 180
    static let facePitch: CGFloat = 10 * .pi / 180
    static let perspective: CGFloat = -1 / 240
    static let eyeGlow = CGColor(srgbRed: 0x8f / 255.0, green: 0x74 / 255.0, blue: 1, alpha: 1)
    /// The mark when something waits (docs/ux/hyper-round-6.html, section 1, option B): by the
    /// head, up and to the right, about 13 pt across at 96 pt. The page drew it at (89, 25); it
    /// sits 3 higher so the right hand raised for a sheet straight above (97, 40) clears it by
    /// 4.5 (style coordinator, review of PR 534: at least 3), while staying inside the cell through
    /// a hop and clear of the dot at rest and the visor. The dot's orbit while working passes
    /// behind it.
    static let markCentre = CGPoint(x: 89, y: 22)
    static let markRadius: CGFloat = 8.2
}

@MainActor
final class HyperLayer: CALayer {
    private(set) var mode = HyperMode.still
    /// The open panel's direction, or nil when it is closed.
    private(set) var panel: HyperPanel?
    /// The hand presenting the open panel (kept while the panel stays near straight up or down).
    private(set) var panelHand: HyperHand?
    /// The numbers of the pose shown (read by tests).
    private(set) var shownPose = HyperPose.base
    // Lazy, so the copies Core Animation makes with `init(layer:)` build no parts of their own.
    private(set) lazy var pose = CALayer()
    private(set) lazy var ground = CAGradientLayer()
    private(set) lazy var contact = CAGradientLayer()
    private(set) lazy var trails = CALayer()
    private(set) lazy var hands = CALayer()
    private(set) lazy var body = CAGradientLayer()
    private(set) lazy var shade = CAGradientLayer()
    private(set) lazy var rim = CAGradientLayer()
    private lazy var rimMask = CALayer()
    private(set) lazy var gloss = CAGradientLayer()
    private(set) lazy var spec = CALayer()
    private(set) lazy var dotLight = CAGradientLayer()
    private(set) lazy var face = CALayer()
    private lazy var visor = CAGradientLayer()
    private lazy var visorGloss = CAGradientLayer()
    private lazy var visorRim = CAGradientLayer()
    private lazy var visorRimMask = CALayer()
    private(set) lazy var eyes = CALayer()
    private(set) lazy var happyEyes = CALayer()
    private(set) var brows: [CAShapeLayer] = []
    private lazy var mouth = CALayer()
    private(set) lazy var smile = CAShapeLayer()
    private(set) lazy var flatMouth = CAShapeLayer()
    private(set) lazy var dotGroup = CALayer()
    private(set) lazy var dotGlow = CAGradientLayer()
    private(set) lazy var dotCore = CAGradientLayer()
    private(set) lazy var spark = CALayer()
    /// The mark when something waits: an amber disc with a white edge and a white icon.
    private(set) lazy var mark = CALayer()
    private(set) lazy var markDisc = CAGradientLayer()
    private(set) lazy var markIcon = CAShapeLayer()
    /// What the mark shows (none: no mark).
    private(set) var waitingMark = HyperWaiting.none
    private(set) lazy var bars = CALayer()
    private(set) var barLayers: [CALayer] = []
    /// The seconds left before the dictation stops by itself, drawn instead of the bars: the
    /// digits' outlines, so they stay upright and sharp in this flipped, scaled drawing.
    private(set) lazy var countdownText = CAShapeLayer()
    private(set) var countdown: UInt8 = 0
    private(set) lazy var cancelButton = CALayer()
    private(set) lazy var finishButton = CALayer()
    /// Whether the pill is hands-free (the Locked status): its ✕ and ✓ show while it lies.
    private(set) var handsFree = false
    /// The button under the pointer, drawn in its hover colours.
    private(set) var hovered: HyperButton?
    private(set) var trailLayers: [CALayer] = []
    private(set) var handLayers: [CALayer] = []
    private var cheekLayers: [CALayer] = []
    private var levelTimer: Timer?
    /// Listens for the Reduce motion setting changing, only while something depends on it: alive's
    /// loops, working's orbit or the small movements' timer (nil otherwise).
    private var motionListener: NSObjectProtocol?
    private var level: CGFloat = 0
    /// Whether the dot shows the recording red (while Hyper is the recording pill).
    private var dotRed = false
    /// Set by `apply` when the dot's colour changed, for `setMode` to blend it.
    private var dotColourChanged = false
    private var phase: CGFloat = 0
    private var fakeClock: Double = 0

    var levelTimerRunning: Bool { levelTimer != nil }
    var listeningForReduceMotion: Bool { motionListener != nil }

    init(size: CGFloat) {
        super.init()
        isGeometryFlipped = true
        sublayerTransform = Self.drawingScale(size: size)
        build()
        apply(.base, lie: false)
        setContentsScale(NSScreen.main?.backingScaleFactor ?? 2)
    }

    /// The 120-unit drawing scaled to `size` points from the layer's corner. Core Animation applies
    /// a sublayer transform around the anchor point (the middle of a `size` square), so a plain
    /// scale would shift every size but 120 off centre; the translation puts it back.
    static func drawingScale(size: CGFloat) -> CATransform3D {
        let k = size / 120, middle = size / 2
        return CATransform3DConcat(
            CATransform3DMakeScale(k, k, 1), CATransform3DMakeTranslation(middle * (k - 1), middle * (k - 1), 0))
    }

    /// Every part drawn at the screen's scale; the bubble's view calls this again when the
    /// backing scale changes (a move to another screen).
    func setContentsScale(_ scale: CGFloat) {
        allSublayers().forEach {
            $0.contentsScale = scale
            $0.rasterizationScale = scale
        }
    }

    override init(layer: Any) { super.init(layer: layer) }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("not used") }

    // MARK: Parts

    /// The dot's core, highlight to edge, and its glow: violet, and the recording red while
    /// dictating (the pill's `--color-recording`, #ff4d4f in app/web/src/lib/ui/tokens.css), shaded
    /// the same way (white highlight, a light tint, the colour, a darker edge).
    static let violetDot = [rgb(0xffffff), rgb(0xcdbfff), rgb(0x8f74ff), rgb(0x5b3fe0)]
    static let violetGlow = [rgb(0xa08cff, 0.75), rgb(0xa08cff, 0)]
    static let redDot = [rgb(0xffffff), rgb(0xffc4c5), rgb(0xff4d4f), rgb(0xc8282b)]
    static let redGlow = [rgb(0xff6b6d, 0.75), rgb(0xff6b6d, 0)]
    /// The key of the dot's colour blend during the morph.
    static let dotColourKey = "dotColour"

    /// Makes a layer a radial gradient: `colors` from `centre` out to `radius` of its size each
    /// way (the SVG's objectBoundingBox `cx`, `cy` and `r`).
    private func radial(
        _ layer: CAGradientLayer, _ colors: [CGColor], _ locations: [NSNumber]? = nil,
        centre: CGPoint = CGPoint(x: 0.5, y: 0.5), radius: CGFloat = 0.5
    ) {
        layer.type = .radial
        layer.colors = colors
        layer.locations = locations
        layer.startPoint = centre
        layer.endPoint = CGPoint(x: centre.x + radius, y: centre.y + radius)
    }

    /// A gradient seen only along a rounded edge `width` thick: a rim of light. The border-only
    /// mask would make the render server draw it offscreen on every frame Hyper moves, so the rim
    /// is rasterized once (it has no animation of its own; a pose change redraws it).
    private func rimLight(
        _ layer: CAGradientLayer, mask: CALayer, _ colors: [CGColor], _ locations: [NSNumber], width: CGFloat
    ) {
        layer.colors = colors
        layer.locations = locations
        mask.borderColor = rgb(0x000000)
        mask.borderWidth = width
        layer.mask = mask
        layer.shouldRasterize = true
    }

    /// A soft coloured glow around a shape, as a shadow with no offset. The path keeps the render
    /// server from working the shape out from the layer's pixels on every frame.
    private func glow(_ layer: CALayer, _ color: CGColor, opacity: Float, radius: CGFloat, path: CGPath) {
        layer.shadowColor = color
        layer.shadowOpacity = opacity
        layer.shadowRadius = radius
        layer.shadowOffset = .zero
        layer.shadowPath = path
    }

    private func build() {
        // The shadows stay on the ground while the body leans.
        radial(ground, [rgb(0x000000, 0.38), rgb(0x000000, 0)])
        ground.opacity = 0.8
        addSublayer(ground)
        radial(contact, [rgb(0x05030f, 0.62), rgb(0x05030f, 0.28), rgb(0x05030f, 0)], [0, 0.6, 1])
        addSublayer(contact)

        // Anchored where Hyper stands, so a lean or a shake pivots there.
        pose.anchorPoint = CGPoint(x: 0.5, y: 102.0 / 120)
        pose.frame = CGRect(x: 0, y: 0, width: 120, height: 120)
        addSublayer(pose)

        // The scarf: the logo's two trails, with a thin violet edge so it shows on a light desktop.
        for (frame, alpha) in zip(Layout.trails, [CGFloat(0.5), 0.3]) {
            let trail = CALayer()
            trail.frame = frame
            trail.cornerRadius = 4.5
            trail.backgroundColor = rgb(0xffffff, alpha)
            trail.borderColor = rgb(0x8f74ff, 0.6)
            trail.borderWidth = 0.7
            trails.addSublayer(trail)
            trailLayers.append(trail)
        }
        trails.frame = pose.bounds
        pose.addSublayer(trails)

        // The hands' shadow path follows their size (set with it in `apply`).
        for _ in Layout.hands {
            let hand = CAGradientLayer()
            radial(
                hand, [rgb(0xffffff), rgb(0xece7ff), rgb(0xb9a8ff), rgb(0x8e78ee)], [0, 0.4, 0.8, 1],
                centre: CGPoint(x: 0.36, y: 0.3), radius: 0.8)
            hand.borderColor = rgb(0xffffff, 0.6)
            hand.borderWidth = 0.8
            hand.shadowColor = rgb(0x1a0f4d)
            hand.shadowOpacity = 0.3
            hand.shadowRadius = 2
            hand.shadowOffset = CGSize(width: 0, height: 2)
            hands.addSublayer(hand)
            handLayers.append(hand)
        }
        hands.frame = pose.bounds
        pose.addSublayer(hands)

        // The frosted-glass body: a deep radial gradient and a soft violet shadow, then the
        // shading towards its far edge, then a rim of light (bright at top left and bottom right).
        radial(
            body, [rgb(0xffffff), rgb(0xf5f2ff), rgb(0xd3c8ff), rgb(0xa391f5)], [0, 0.34, 0.7, 1],
            centre: CGPoint(x: 0.34, y: 0.2), radius: 0.98)
        body.shadowColor = rgb(0x1a0f4d)
        body.shadowOpacity = 0.38
        body.shadowRadius = 3
        body.shadowOffset = CGSize(width: 0, height: 3)
        pose.addSublayer(body)
        radial(
            shade, [rgb(0x4f33d6, 0), rgb(0x4f33d6, 0), rgb(0x4f33d6, 0.3), rgb(0x2c1a8f, 0.58)],
            [0, 0.42, 0.8, 1], centre: CGPoint(x: 0.3, y: 0.16), radius: 1.1)
        pose.addSublayer(shade)
        rimLight(
            rim, mask: rimMask, [rgb(0xffffff), rgb(0xffffff, 0.05), rgb(0xb8a6ff, 0.45), rgb(0xefeaff)],
            [0, 0.4, 0.78, 1], width: 1.6)
        rim.startPoint = CGPoint(x: 0, y: 0)
        rim.endPoint = CGPoint(x: 1, y: 1)
        pose.addSublayer(rim)

        radial(gloss, [rgb(0xffffff, 0.9), rgb(0xffffff, 0)])
        gloss.opacity = 0.7
        pose.addSublayer(gloss)
        spec.backgroundColor = rgb(0xffffff)
        spec.opacity = 0.95
        pose.addSublayer(spec)
        // The violet light the dot casts on the top of the head.
        radial(dotLight, [rgb(0xa08cff, 0.75), rgb(0xa08cff, 0)])
        dotLight.frame = Layout.dotLight
        pose.addSublayer(dotLight)

        buildFace()
        pose.addSublayer(face)

        // The voice: rounded bars, violet and lilac in turn, centred on the pill's middle line.
        for i in 0..<Layout.barCount {
            let bar = CALayer()
            bar.backgroundColor = i % 2 == 0 ? rgb(0x8f74ff) : rgb(0xc9bbff)
            bar.cornerRadius = Layout.barWidth / 2
            bars.addSublayer(bar)
            barLayers.append(bar)
        }
        bars.frame = pose.bounds
        bars.opacity = 0
        pose.addSublayer(bars)
        countdownText.fillColor = rgb(0x2c1a8f)
        countdownText.bounds = CGRect(x: 0, y: 0, width: 42, height: Layout.countdownFont)
        countdownText.opacity = 0
        pose.addSublayer(countdownText)

        // The violet dot and its glow, centred on the group's position.
        dotGroup.bounds = CGRect(x: -12, y: -12, width: 24, height: 24)
        radial(dotGlow, Self.violetGlow)
        dotGlow.frame = CGRect(x: -11, y: -11, width: 22, height: 22)
        dotGroup.addSublayer(dotGlow)
        radial(
            dotCore, Self.violetDot, [0, 0.22, 0.68, 1],
            centre: CGPoint(x: 0.35, y: 0.3), radius: 0.75)
        dotCore.frame = CGRect(x: -6, y: -6, width: 12, height: 12)
        dotCore.cornerRadius = 6
        dotCore.masksToBounds = true
        dotGroup.addSublayer(dotCore)
        pose.addSublayer(dotGroup)

        // Above the dot, so the orbit while working passes behind the mark (1b A, a default).
        buildMark()
        pose.addSublayer(mark)

        buildButtons()

        buildSpark()
        pose.addSublayer(spark)
    }

    /// The deep amber of D-16 (#d97706, a default the owner may change after daily use): one fixed
    /// colour in both appearances, shaded as the page draws it (lighter at the top left, darker at
    /// the edge). The white icon on #d97706 is 3.2:1.
    static let amberMark = [rgb(0xf0a040), rgb(0xd97706), rgb(0xb86204)]

    /// The mark: a disc centred on the mark's position, its icon drawn in the same frame. Hidden
    /// until something waits. The soft shadow holds the edge on a light desktop; its path keeps
    /// the render server from working the shape out from the pixels.
    private func buildMark() {
        let r = Layout.markRadius
        let square = CGRect(x: -r, y: -r, width: 2 * r, height: 2 * r)
        mark.bounds = square
        mark.position = Layout.markCentre
        mark.shadowColor = rgb(0x1a0f4d)
        mark.shadowOpacity = 0.35
        mark.shadowRadius = 1.5
        mark.shadowOffset = CGSize(width: 0, height: 1)
        mark.shadowPath = CGPath(ellipseIn: square, transform: nil)
        mark.opacity = 0
        radial(markDisc, Self.amberMark, [0, 0.6, 1], centre: CGPoint(x: 0.35, y: 0.3), radius: 0.8)
        markDisc.frame = square
        markDisc.cornerRadius = r
        markDisc.masksToBounds = true
        markDisc.borderColor = rgb(0xffffff)
        markDisc.borderWidth = 1.2
        mark.addSublayer(markDisc)
        markIcon.bounds = square
        markIcon.position = .zero
        markIcon.strokeColor = rgb(0xffffff)
        markIcon.lineCap = .round
        markIcon.lineJoin = .round
        mark.addSublayer(markIcon)
    }

    /// Each kind's icon in the mark, round its centre, as the page's (`ICON`): a tick for a task, a
    /// calendar for a meeting, a plug for a connector, a plain dot for anything else (only
    /// proposed). Strokes in white, except the dot, which is filled.
    static func markIcon(_ kind: HyperWaiting) -> (path: CGPath, lineWidth: CGFloat, filled: Bool) {
        let path = CGMutablePath()
        switch kind {
        case .none:
            return (path, 0, false)
        case .task:
            path.addLines(between: [CGPoint(x: -3, y: 0.2), CGPoint(x: -1, y: 2.4), CGPoint(x: 3.2, y: -2.3)])
            return (path, 1.7, false)
        case .meeting:
            path.addRoundedRect(
                in: CGRect(x: -3.4, y: -2.8, width: 6.8, height: 6.2), cornerWidth: 1.2, cornerHeight: 1.2)
            for (from, to) in [
                (CGPoint(x: -3.4, y: -0.6), CGPoint(x: 3.4, y: -0.6)),
                (CGPoint(x: -1.7, y: -4), CGPoint(x: -1.7, y: -1.9)), (CGPoint(x: 1.7, y: -4), CGPoint(x: 1.7, y: -1.9)),
            ] {
                path.move(to: from)
                path.addLine(to: to)
            }
            return (path, 1.3, false)
        case .connector:
            for x in [CGFloat(-1.6), 1.6] {
                path.move(to: CGPoint(x: x, y: -4))
                path.addLine(to: CGPoint(x: x, y: -1.6))
            }
            // The plug's body: a bar, then a half circle below it (y down).
            path.move(to: CGPoint(x: -3.1, y: -1.6))
            path.addLine(to: CGPoint(x: 3.1, y: -1.6))
            path.addLine(to: CGPoint(x: 3.1, y: 0.4))
            path.addArc(center: CGPoint(x: 0, y: 0.4), radius: 3.1, startAngle: 0, endAngle: .pi, clockwise: false)
            path.closeSubpath()
            path.move(to: CGPoint(x: 0, y: 3.4))
            path.addLine(to: CGPoint(x: 0, y: 4.6))
            return (path, 1.3, false)
        case .other:
            path.addEllipse(in: CGRect(x: -2.3, y: -2.3, width: 4.6, height: 4.6))
            return (path, 0, true)
        }
    }

    /// What waits, or nothing (spec 391, D-16, R-12). Cheap and safe on every draw, hidden or
    /// shown, inside a transaction with actions disabled: the same kind again does nothing. It
    /// never plays the moment: from nothing to a kind the mark shows at once and still (what
    /// already waits at start); from one kind to another the icon swaps; to nothing the mark fades
    /// out (an explicit animation, opacity only), at once while Hyper is hidden or the pill, or not
    /// `animated` (Hyper rests on screen, spec 1276 R-4). The moment is `playWaitingMoment`'s, when Rust says something arrived.
    func setWaitingMark(_ kind: HyperWaiting, animated: Bool = true) {
        guard kind != waitingMark else { return }
        let arriving = waitingMark == .none
        // Read before the change: the fade out starts from what is on screen (a moment or a
        // stand-up fade under way included), so nothing jumps.
        let onScreen = mark.opacity > 0 ? (mark.presentation()?.opacity ?? mark.opacity) : 0
        waitingMark = kind
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        if kind != .none {
            let icon = Self.markIcon(kind)
            markIcon.path = icon.path
            markIcon.lineWidth = icon.lineWidth
            markIcon.fillColor = icon.filled ? rgb(0xffffff) : nil
        }
        showMark(lie: mode == .listening)
        CATransaction.commit()
        if kind == .none {
            mark.removeAnimation(forKey: HyperEffect.markKey)
            if onScreen > 0, animated, !isHidden {
                mark.add(HyperEffect.markFadeOut(from: onScreen), forKey: HyperEffect.markKey)
            }
        } else if arriving {
            // Back from nothing: a fade out still under way would fade the new icon and snap back
            // (review of PR 534). From one kind to another a moment under way plays on.
            mark.removeAnimation(forKey: HyperEffect.markKey)
        }
    }

    /// Something arrived (Rust's ring with breathe): the mark's one moment, a pop and three slow
    /// pulses, finite and removed when it ends; with Reduce motion a fade in only. An explicit
    /// animation, so it plays inside a transaction with actions disabled. Nothing while Hyper is
    /// hidden or the dictating pill, or with no mark (call `setWaitingMark` first). Again while it
    /// plays, it starts over.
    func playWaitingMoment() {
        guard waitingMark != .none, !isHidden, mode != .listening else { return }
        mark.add(reduceMotion() ? HyperEffect.markFade() : HyperEffect.markMoment(), forKey: HyperEffect.markKey)
    }

    /// The mark shows while something waits, except while Hyper is the dictating pill.
    private func showMark(lie: Bool) {
        mark.opacity = waitingMark != .none && !lie ? 1 : 0
    }

    /// The web pill's colours (app/web/src/lib/ui/tokens.css). The web ✓'s 20% green wash turns
    /// pale mint on Hyper's light glass and reads weaker than the ✕, so the ✓ takes the ✕'s dark
    /// circle with the web ✓'s green symbol (style coordinator, 5 December 2026).
    static let buttonColours: [HyperButton: (back: CGColor, glyph: CGColor, hoverBack: CGColor, hoverGlyph: CGColor)] = [
        .cancel: (
            rgb(0x26262b),  // --color-pill-hover
            rgb(0xa1a1aa),  // --color-pill-label-secondary
            rgb(0x33333a),  // --color-pill-pressed (the web .hf:hover)
            rgb(0xffffff)  // --color-pill-label
        ),
        .finish: (
            rgb(0x26262b),  // --color-pill-hover
            rgb(0x22c55e),  // --color-done
            rgb(0x33333a),  // --color-pill-pressed
            rgb(0x22c55e)  // --color-done
        ),
    ]

    /// The hands-free buttons: a circle each with its symbol drawn as strokes, as the web pill's
    /// semibold ✕ (11 pt) and ✓ (12 pt) in its 20 pt circles, round caps. Hidden until the pill is
    /// hands-free.
    private func buildButtons() {
        let r = Layout.buttonRadius
        for (button, layer, centre) in [
            (HyperButton.cancel, cancelButton, Layout.cancelCentre), (.finish, finishButton, Layout.finishCentre),
        ] {
            layer.bounds = CGRect(x: 0, y: 0, width: 2 * r, height: 2 * r)
            layer.position = centre
            layer.cornerRadius = r
            layer.addSublayer(Self.glyph(button, radius: r))
            layer.opacity = 0
            pose.addSublayer(layer)
        }
        colourButtons()
    }

    /// A button's ✕ or ✓ in a circle of `radius`, y growing downwards; the black pill draws its own
    /// with it too (spec 1364).
    nonisolated static func glyph(_ button: HyperButton, radius r: CGFloat) -> CAShapeLayer {
        let k = r / Layout.buttonRadius
        let glyph = CAShapeLayer()
        glyph.frame = CGRect(x: 0, y: 0, width: 2 * r, height: 2 * r)
        let path = CGMutablePath()
        if button == .cancel {
            let a = 3.9 * k
            path.move(to: CGPoint(x: r - a, y: r - a))
            path.addLine(to: CGPoint(x: r + a, y: r + a))
            path.move(to: CGPoint(x: r + a, y: r - a))
            path.addLine(to: CGPoint(x: r - a, y: r + a))
        } else {
            path.move(to: CGPoint(x: r - 4.8 * k, y: r + 0.2 * k))
            path.addLine(to: CGPoint(x: r - 1.5 * k, y: r + 3.7 * k))
            path.addLine(to: CGPoint(x: r + 4.8 * k, y: r - 3.9 * k))
        }
        glyph.path = path
        glyph.fillColor = nil
        glyph.lineWidth = Layout.glyphStroke * k
        glyph.lineCap = .round
        glyph.lineJoin = .round
        return glyph
    }

    private func buttonLayer(_ button: HyperButton) -> CALayer {
        button == .cancel ? cancelButton : finishButton
    }

    /// Each button in its colours, or its hover colours under the pointer.
    private func colourButtons() {
        for button in [HyperButton.cancel, .finish] {
            guard let c = Self.buttonColours[button] else { continue }
            let layer = buttonLayer(button)
            let hover = hovered == button
            layer.backgroundColor = hover ? c.hoverBack : c.back
            (layer.sublayers?.first as? CAShapeLayer)?.strokeColor = hover ? c.hoverGlyph : c.glyph
        }
    }

    /// The colour a button's symbol is drawn in now (tests).
    func glyphColour(_ button: HyperButton) -> CGColor? {
        (buttonLayer(button).sublayers?.first as? CAShapeLayer)?.strokeColor
    }

    /// The dark visor with a rim, two violet eyes with catchlights and a glow, happy eyes, brows,
    /// cheeks, and a smile or a flat mouth.
    private func buildFace() {
        face.frame = CGRect(x: 0, y: 0, width: 120, height: 120)
        // In front of the body in depth, so the body's plane never cuts the face when it turns
        // (Core Animation sorts and splits sibling layers by depth).
        face.zPosition = 40
        visor.colors = [rgb(0x2c2c36), rgb(0x08080b)]
        visor.cornerRadius = 15
        face.addSublayer(visor)
        visorGloss.colors = [rgb(0xffffff, 0.2), rgb(0xffffff, 0)]
        visorGloss.locations = [0, 0.55]
        visorGloss.cornerRadius = 7.5
        visorGloss.maskedCorners = [.layerMinXMinYCorner, .layerMaxXMinYCorner]
        face.addSublayer(visorGloss)
        rimLight(
            visorRim, mask: visorRimMask, [rgb(0x000000, 0.7), rgb(0x000000, 0), rgb(0xffffff, 0.45)],
            [0, 0.6, 1], width: 1)
        face.addSublayer(visorRim)

        for _ in Layout.cheeks {
            let cheek = CALayer()
            cheek.backgroundColor = rgb(0xc9bbff, 0.5)
            cheek.bounds = CGRect(x: 0, y: 0, width: 6.6, height: 6.6)
            cheek.cornerRadius = 3.3
            face.addSublayer(cheek)
            cheekLayers.append(cheek)
        }

        // The eyes share a layer centred on their middle line, so one scale blinks both; a violet
        // glow around them.
        eyes.bounds = CGRect(x: 0, y: 0, width: 32, height: 11)
        let eyeShapes = CGMutablePath()
        for x in [CGFloat(3.5), 21.5] {
            let frame = CGRect(x: x, y: 0, width: 7, height: 11)
            eyeShapes.addRoundedRect(in: frame, cornerWidth: 3.5, cornerHeight: 3.5)
            let eye = CAGradientLayer()
            eye.colors = [rgb(0xece6ff), rgb(0xad96ff), rgb(0x7c5cff)]
            eye.locations = [0, 0.5, 1]
            eye.frame = frame
            eye.cornerRadius = 3.5
            let catchlight = CALayer()
            catchlight.backgroundColor = rgb(0xffffff, 0.95)
            catchlight.frame = CGRect(x: 0.75, y: 1.65, width: 2.9, height: 2.9)
            catchlight.cornerRadius = 1.45
            eye.addSublayer(catchlight)
            let small = CALayer()
            small.backgroundColor = rgb(0xffffff, 0.6)
            small.frame = CGRect(x: 3.95, y: 6.85, width: 1.3, height: 1.3)
            small.cornerRadius = 0.65
            eye.addSublayer(small)
            eyes.addSublayer(eye)
        }
        glow(eyes, Layout.eyeGlow, opacity: 0.8, radius: 2, path: eyeShapes)
        face.addSublayer(eyes)

        // Happy eyes: two arcs in the eyes' place (done), with the same glow.
        happyEyes.bounds = eyes.bounds
        let arcs = CAShapeLayer()
        let arcPath = CGMutablePath()
        for x in [CGFloat(7), 25] {
            arcPath.move(to: CGPoint(x: x - 5, y: 7))
            arcPath.addQuadCurve(to: CGPoint(x: x + 5, y: 7), control: CGPoint(x: x, y: 0))
        }
        arcs.path = arcPath
        arcs.fillColor = nil
        arcs.strokeColor = rgb(0xb9a5ff)
        arcs.lineWidth = 3
        arcs.lineCap = .round
        happyEyes.addSublayer(arcs)
        glow(
            happyEyes, Layout.eyeGlow, opacity: 0.8, radius: 2,
            path: arcPath.copy(strokingWithWidth: 3, lineCap: .round, lineJoin: .round, miterLimit: 1))
        face.addSublayer(happyEyes)

        // Brows, each turning on its own point (looking up, working, error).
        for x in Layout.eyes {
            let brow = CAShapeLayer()
            brow.bounds = CGRect(x: 0, y: 0, width: 120, height: 120)
            brow.anchorPoint = CGPoint(x: x / 120, y: 49.0 / 120)
            let path = CGMutablePath()
            path.move(to: CGPoint(x: x - 5, y: 49.5))
            path.addQuadCurve(to: CGPoint(x: x + 5, y: 49.5), control: CGPoint(x: x, y: 47))
            brow.path = path
            brow.fillColor = nil
            brow.strokeColor = rgb(0xc9bbff)
            brow.lineWidth = 1.8
            brow.lineCap = .round
            face.addSublayer(brow)
            brows.append(brow)
        }

        mouth.bounds = CGRect(x: 0, y: 0, width: 120, height: 120)
        mouth.anchorPoint = CGPoint(x: 0.5, y: 67.0 / 120)
        for (shape, from, control, to) in [
            (smile, CGPoint(x: 55, y: 66.5), CGPoint(x: 60, y: 71), CGPoint(x: 65, y: 66.5)),
            (flatMouth, CGPoint(x: 56, y: 68), CGPoint(x: 60, y: 67), CGPoint(x: 64, y: 68)),
        ] {
            let path = CGMutablePath()
            path.move(to: from)
            path.addQuadCurve(to: to, control: control)
            shape.frame = mouth.bounds
            shape.path = path
            shape.fillColor = nil
            shape.strokeColor = rgb(0xc9bbff)
            shape.lineWidth = 2.2
            shape.lineCap = .round
            mouth.addSublayer(shape)
        }
        face.addSublayer(mouth)
    }

    /// Where done's spark plays: by the head on the right, or, while the waiting mark shows there,
    /// mirrored on the left (style coordinator, review of PR 534), so it never lands on the mark.
    static let sparkCentre = CGPoint(x: 97, y: 30)
    static let sparkCentreMirrored = CGPoint(x: 120 - 97, y: 30)

    /// Puts the spark on the side free of the mark, mirrored there, at once.
    private func placeSpark() {
        let mirrored = waitingMark != .none
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        spark.position = mirrored ? Self.sparkCentreMirrored : Self.sparkCentre
        spark.sublayerTransform = mirrored ? CATransform3DMakeScale(-1, 1, 1) : CATransform3DIdentity
        CATransaction.commit()
    }

    /// Done's spark: a yellow four-pointed star and two white specks by the head, turning on the
    /// star's centre. Hidden until done.
    private func buildSpark() {
        spark.bounds = CGRect(x: -20, y: -20, width: 40, height: 40)
        spark.position = Self.sparkCentre
        spark.opacity = 0
        let star = CAShapeLayer()
        let path = CGMutablePath()
        let points: [(CGFloat, CGFloat)] = [
            (0, -7), (1.8, -1.8), (7, 0), (1.8, 1.8), (0, 7), (-1.8, 1.8), (-7, 0), (-1.8, -1.8),
        ]
        path.addLines(between: points.map { CGPoint(x: $0.0, y: $0.1) })
        path.closeSubpath()
        star.path = path
        star.fillColor = rgb(0xffe27a)
        glow(star, rgb(0xffe27a), opacity: 0.9, radius: 2, path: path)
        spark.addSublayer(star)
        for (x, y, r) in [(CGFloat(9), CGFloat(9), CGFloat(1.6)), (-9, -10, 1.1)] {
            let speck = CALayer()
            speck.backgroundColor = rgb(0xffffff)
            speck.frame = CGRect(x: x - r, y: y - r, width: 2 * r, height: 2 * r)
            speck.cornerRadius = r
            spark.addSublayer(speck)
        }
    }

    // MARK: Drawing a pose

    /// Moves every part to a pose, standing or lying. Inside an animated transaction the change
    /// blends. Follows the page's `tick` for depth B: the face slides more than the visor, the
    /// hands and the scarf less, and the face turns a little in depth.
    private func apply(_ p: HyperPose, lie: Bool) {
        shownPose = p
        let up: CGFloat = lie ? 0 : 1
        let turn = p.turn * up, pitch = p.pitch * up, tilt = p.tilt * up

        // The body and its shading.
        let frame = lie ? Layout.body.lie : Layout.body.stand
        let radius: CGFloat = lie ? 20 : 28
        body.frame = frame
        body.cornerRadius = radius
        body.shadowPath = CGPath(
            roundedRect: CGRect(origin: .zero, size: frame.size), cornerWidth: radius, cornerHeight: radius,
            transform: nil)
        shade.frame = frame
        shade.cornerRadius = radius
        rim.frame = frame.insetBy(dx: -0.2, dy: -0.2)
        rim.cornerRadius = radius + 0.2
        rimMask.frame = rim.bounds
        rimMask.cornerRadius = radius + 0.2

        // The whole pose: raised or sunk, leaning on its feet, a slight skew and narrowing as the
        // head turns, as in the page's transform.
        var t = CATransform3DMakeScale(1 - abs(turn) * 0.035, 1 + p.stretch * up, 1)
        var skew = CATransform3DIdentity
        skew.m12 = tan(turn * 1.6 * .pi / 180)
        t = CATransform3DConcat(t, skew)
        t = CATransform3DConcat(t, CATransform3DMakeRotation(tilt * .pi / 180, 0, 0, 1))
        pose.transform = CATransform3DConcat(t, CATransform3DMakeTranslation(0, p.dy * up, 0))

        // The highlight slides against the lean; the bright one also with the head's pitch.
        let slide = -tilt * 0.45
        let glossFrame = lie ? Layout.gloss.lie : Layout.gloss.stand
        gloss.frame = glossFrame.offsetBy(dx: slide * 0.5, dy: 0)
        let s = lie ? Layout.spec.lie : Layout.spec.stand
        spec.bounds = CGRect(x: 0, y: 0, width: s.width * 2, height: s.height * 2)
        spec.cornerRadius = s.height
        spec.position = CGPoint(x: s.minX + slide, y: s.minY + abs(tilt) * 0.1 - pitch * 1.2)
        spec.transform = CATransform3DMakeRotation(-28 * up * .pi / 180, 0, 0, 1)
        dotLight.opacity = Float(0.75 * (1 - p.dim) * up * (p.orbit > 0.5 ? 0.6 : 1))
        ground.frame = lie ? Layout.ground.lie : Layout.ground.stand
        contact.frame = lie ? Layout.contact.lie : Layout.contact.stand

        // The dot over the head, or the pill's eye.
        dotGroup.position = lie ? Layout.dot.lie : Layout.dot.stand
        let scale = lie ? Layout.dotScale.lie : Layout.dotScale.stand
        dotGroup.transform = CATransform3DMakeScale(scale, scale, 1)
        dotCore.opacity = Float(1 - p.dim * 0.55)
        dotGlow.opacity = Float(1 - p.dim)
        // Red while dictating, violet otherwise (the owner, 4 December 2026). Set only when it
        // changes; `setMode` blends it during the morph (gradient colours have no implicit
        // animation), so no other pose change attaches a blend.
        if dotRed != lie {
            dotRed = lie
            dotCore.colors = lie ? Self.redDot : Self.violetDot
            dotGlow.colors = lie ? Self.redGlow : Self.violetGlow
            dotColourChanged = true
        }

        // Scarf and hands slide with the turn; the nearer hand grows, the farther shrinks.
        trails.position = CGPoint(x: 60 - turn * 4, y: 60)
        let offsets = [(p.hlx, p.hly), (p.hrx, p.hry)]
        for (i, hand) in handLayers.enumerated() {
            let r = Layout.handRadius * (1 + (i == 0 ? 1 : -1) * turn * 0.12)
            hand.bounds = CGRect(x: 0, y: 0, width: 2 * r, height: 2 * r)
            hand.cornerRadius = r
            hand.shadowPath = CGPath(ellipseIn: hand.bounds, transform: nil)
            hand.position = CGPoint(
                x: Layout.hands[i].x + offsets[i].0 * up + turn * 4, y: Layout.hands[i].y + offsets[i].1 * up)
        }

        // The face: the visor slides 5 for a full turn, the eyes 7.5, the mouth 7, the cheeks 5;
        // looking up raises them; and the whole face turns a little in depth.
        let fy = -pitch * 4.2
        let visorFrame = Layout.visor.offsetBy(dx: turn * 5, dy: -pitch * 3)
        visor.frame = visorFrame
        visorGloss.frame = CGRect(x: visorFrame.minX, y: visorFrame.minY, width: visorFrame.width, height: 15)
        visorRim.frame = visorFrame.insetBy(dx: 0.5, dy: 0.5)
        visorRim.cornerRadius = 14.5
        visorRimMask.frame = visorRim.bounds
        visorRimMask.cornerRadius = 14.5
        for (i, cheek) in cheekLayers.enumerated() {
            cheek.position = CGPoint(x: Layout.cheeks[i] + turn * 5, y: 81 - pitch * 2.4)
        }
        let eyeCentre = CGPoint(x: 60 + turn * 7.5 + p.lx, y: 58 + fy + p.ly)
        eyes.position = eyeCentre
        eyes.transform = CATransform3DMakeScale(1, p.eyeS, 1)
        eyes.opacity = Float(1 - p.happy)
        happyEyes.position = eyeCentre
        happyEyes.opacity = Float(p.happy)
        for (i, brow) in brows.enumerated() {
            let right = i == 1
            brow.opacity = Float(min(max(p.browUp + p.worry, 0), 1))
            brow.position = CGPoint(
                x: Layout.eyes[i] + turn * 7.5 + p.lx * 0.5,
                y: 49 + fy + p.ly * 0.4 - p.browUp * (right ? 2.2 : 1.5))
            let degrees = (right ? 1 : -1) * p.worry * 14 - (right ? p.browUp * 8 : 0)
            brow.transform = CATransform3DMakeRotation(degrees * .pi / 180, 0, 0, 1)
        }
        mouth.position = CGPoint(x: 60 + turn * 7 + p.lx * 0.4, y: 67 + fy + p.ly * 0.5)
        smile.opacity = Float(p.mSmile)
        flatMouth.opacity = Float(p.mFlat)
        var depth = CATransform3DIdentity
        depth.m34 = Layout.perspective
        depth = CATransform3DRotate(depth, turn * Layout.faceTurn, 0, 1, 0)
        face.transform = CATransform3DRotate(depth, pitch * Layout.facePitch, 1, 0, 0)

        face.opacity = lie ? 0 : 1
        trails.opacity = lie ? 0 : 1
        hands.opacity = lie ? 0 : 1
        bars.opacity = lie ? 1 : 0
        countdownText.opacity = lie && countdown > 0 ? 1 : 0
        showMark(lie: lie)
        showButtons(lie: lie)
    }

    /// The ✕ and ✓ while the pill is hands-free, and the dot in the ✕'s place otherwise.
    private func showButtons(lie: Bool) {
        let on = lie && handsFree
        cancelButton.opacity = on ? 1 : 0
        finishButton.opacity = on ? 1 : 0
        dotGroup.opacity = on ? 0 : 1
    }

    /// Hands-free on or off (the Locked status, #167): while dictating, the ✕ and ✓ fade in at
    /// the pill's ends and the bars draw in from them, as the web pill (short, 0.18 s); with
    /// Reduce motion, or not animated, at once. Not dictating, it is kept for the next pill.
    func setHandsFree(_ on: Bool, animated: Bool = true) {
        guard on != handsFree else { return }
        handsFree = on
        if !on { hovered = nil }
        let lie = mode == .listening
        CATransaction.begin()
        if animated, lie, !reduceMotion() {
            CATransaction.setAnimationDuration(0.18)
        } else {
            CATransaction.setDisableActions(true)
        }
        colourButtons()
        showButtons(lie: lie)
        CATransaction.commit()
        // Out of it the digits fade where they are, as the bars do.
        if on { placeCountdown() }
        // Into hands-free the bars move at once: the next level, 1/30 s later, would cut a slide
        // short. Out of it they stay as they are while the pill morphs away (review of PR 515:
        // no jump from seven to eleven); the next pill lays out all eleven with its first level.
        if lie, on {
            CATransaction.begin()
            CATransaction.setDisableActions(true)
            layoutBars()
            CATransaction.commit()
        }
    }

    /// The seconds left, "0:09", in place of the bars; 0 gives the bars back. A plain change of
    /// text once a second: no fade, no movement and nothing about the window (#1233 AC-3).
    func setCountdown(_ left: UInt8) {
        // The same second too: hidden, Hyper may have changed between hands-free and held.
        placeCountdown()
        guard left != countdown else { return }
        countdown = left
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        defer { CATransaction.commit() }
        if left > 0 {
            countdownText.path = Self.outline(
                String(format: "0:%02d", left), size: Layout.countdownFont, in: countdownText.bounds)
        }
        countdownText.opacity = mode == .listening && left > 0 ? 1 : 0
        layoutBars()
    }

    /// `text` of `size` as outlines, in the middle of `box`, for a layer whose y grows downwards.
    nonisolated static func outline(_ text: String, size: CGFloat, in box: CGRect) -> CGPath {
        let font = NSFont.monospacedDigitSystemFont(ofSize: size, weight: .semibold)
        let line = CTLineCreateWithAttributedString(NSAttributedString(string: text, attributes: [.font: font]))
        let path = CGMutablePath()
        let baseline = box.midY + font.capHeight / 2
        let left = box.midX - CTLineGetTypographicBounds(line, nil, nil, nil) / 2
        for run in CTLineGetGlyphRuns(line) as! [CTRun] {
            let count = CTRunGetGlyphCount(run)
            var glyphs = [CGGlyph](repeating: 0, count: count)
            var points = [CGPoint](repeating: .zero, count: count)
            CTRunGetGlyphs(run, CFRange(), &glyphs)
            CTRunGetPositions(run, CFRange(), &points)
            for (glyph, at) in zip(glyphs, points) {
                guard let shape = CTFontCreatePathForGlyph(font, glyph, nil) else { continue }
                let place = CGAffineTransform(a: 1, b: 0, c: 0, d: -1, tx: left + at.x, ty: baseline - at.y)
                path.addPath(shape, transform: place)
            }
        }
        return path
    }

    /// The digits in the middle of the bars they stand for: right of the dot, or between the
    /// hands-free buttons.
    private func placeCountdown() {
        let span = handsFree ? Layout.handsFreeBarSpan : Layout.barSpan
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        countdownText.position = CGPoint(x: (span.lowerBound + span.upperBound) / 2, y: 60)
        CATransaction.commit()
    }

    /// The pointer over a button, or nil: its hover colours at once, as the web pill's `:hover`.
    /// Only while the hands-free pill shows.
    func setHovered(_ button: HyperButton?) {
        let next = handsFree && mode == .listening ? button : nil
        guard next != hovered else { return }
        hovered = next
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        colourButtons()
        CATransaction.commit()
    }

    /// Whether the hands-free pill shows its ✕ and ✓.
    var buttonsShown: Bool { handsFree && mode == .listening }

    /// A button's circle in this layer's bounds (y up, as the bubble's view), or nil when the
    /// buttons do not show: for VoiceOver and the tooltips.
    func buttonFrame(_ button: HyperButton) -> CGRect? {
        guard buttonsShown, bounds.width > 0 else { return nil }
        let k = bounds.width / 120
        let centre = button == .cancel ? Layout.cancelCentre : Layout.finishCentre
        let r = Layout.buttonRadius * k
        return CGRect(x: centre.x * k - r, y: bounds.height - centre.y * k - r, width: 2 * r, height: 2 * r)
    }

    /// The hands-free button at a point of this layer's bounds (y up, as the bubble's view),
    /// or nil: none unless the hands-free pill shows.
    func button(at point: CGPoint) -> HyperButton? {
        guard buttonsShown, bounds.width > 0, bounds.height > 0 else { return nil }
        let k = 120 / bounds.width
        let unit = CGPoint(x: point.x * k, y: (bounds.height - point.y) * 120 / bounds.height)
        let reach = Layout.buttonRadius + Layout.buttonSlop
        for (button, centre) in [(HyperButton.cancel, Layout.cancelCentre), (.finish, Layout.finishCentre)]
        where hypot(unit.x - centre.x, unit.y - centre.y) <= reach {
            return button
        }
        return nil
    }

    // MARK: Modes

    /// Switches mode. Recording never waits on this: Rust tells the bubble after it has started.
    /// Animated, the pose eases to the new one and done and error play their effect; with Reduce
    /// motion the new pose fades in instead, with no effect.
    func setMode(_ next: HyperMode, animated: Bool = true) {
        let previous = mode
        let wasLying = previous == .listening
        let lying = next == .listening
        mode = next
        // A new dictation starts from silence, never with the last one's tall bars.
        if wasLying, !lying { level = 0 }
        // Where the orbit has the dot on screen, to ease it back from there.
        let orbiting = dotGroup.animation(forKey: HyperEffect.orbitKey) != nil
        let dotOnScreen = dotGroup.presentation() ?? dotGroup
        let (dotFrom, dotOpacity) = (dotOnScreen.position, dotOnScreen.opacity)
        stopLoops()
        stopLevel()
        // The pill shows no spark, flourish, small movement or wave left over from before.
        if lying { removeEffects() }
        let moving = animated && previous != next && !reduceMotion()
        CATransaction.begin()
        if moving {
            CATransaction.setAnimationDuration(0.35)
            CATransaction.setAnimationTimingFunction(CAMediaTimingFunction(controlPoints: 0.3, 1.2, 0.5, 1))
        } else {
            CATransaction.setDisableActions(true)
        }
        apply(HyperPose.make(next, panel: panel, hand: panelHand), lie: lying)
        if moving, wasLying != lying {
            // The shadow's path does not blend on its own.
            let shadow = CABasicAnimation(keyPath: "shadowPath")
            shadow.fromValue = body.presentation()?.shadowPath
            body.add(shadow, forKey: "shadowPath")
        }
        if dotColourChanged {
            dotColourChanged = false
            if moving {
                blendDotColour(toRed: lying)
            } else {
                // A change without the morph (Reduce motion, or not animated) ends any blend still
                // under way, so the old colour cannot show for the rest of it.
                dotCore.removeAnimation(forKey: Self.dotColourKey)
                dotGlow.removeAnimation(forKey: Self.dotColourKey)
            }
        }
        // No settle into the hands-free pill: the dot is hidden behind the ✕ there.
        if moving, orbiting, !(lying && handsFree) {
            dotGroup.add(HyperEffect.settle(from: dotFrom, opacity: dotOpacity), forKey: HyperEffect.settleKey)
        }
        if lying { setLevel(level) }
        CATransaction.commit()
        if moving {
            switch next {
            case .done:
                pose.add(HyperEffect.hop(), forKey: HyperEffect.hopKey)
                contact.add(HyperEffect.hopShadow(), forKey: HyperEffect.hopKey)
                placeSpark()
                spark.add(HyperEffect.spark(), forKey: HyperEffect.sparkKey)
            case .error:
                pose.add(HyperEffect.shake(), forKey: HyperEffect.shakeKey)
            default:
                break
            }
        } else if animated, previous != next {
            add(HyperEffect.fade(), forKey: HyperEffect.fadeKey)
        }
        syncMotionListener()
        startLoops()
        scheduleGesture()
    }

    /// The dot's colour eases from violet to red, or back, over the morph: a finite blend on the
    /// core and the glow, removed when it ends (R-51). It starts from the colours on screen (the
    /// presentation layer's, read before the commit), so a second change within 0.35 s, as a
    /// dictation cancelled and started again at once, eases on from where the dot is instead of
    /// jumping; with no presentation (a layer on no screen) it starts from the other palette.
    private func blendDotColour(toRed red: Bool) {
        for (layer, fallback) in [
            (dotCore as CAGradientLayer, red ? Self.violetDot : Self.redDot),
            (dotGlow, red ? Self.violetGlow : Self.redGlow),
        ] {
            let from = (layer.presentation() as? CAGradientLayer)?.colors ?? fallback
            layer.add(Self.dotColourBlend(from: from, to: layer.colors ?? []), forKey: Self.dotColourKey)
        }
    }

    /// One blend of the dot's colours from `from` (what is on screen) to `to`, over the morph.
    static func dotColourBlend(from: [Any], to: [Any]) -> CABasicAnimation {
        let blend = CABasicAnimation(keyPath: "colors")
        blend.fromValue = from
        blend.toValue = to
        blend.duration = 0.35
        blend.timingFunction = CAMediaTimingFunction(name: .easeInEaseOut)
        return blend
    }

    /// The quick-sheet panel opened in a direction from Hyper, moved, or closed (nil). Hyper turns
    /// to it and lifts the hand on that side with one small flourish when it opens, holds the pose
    /// while it stays open, and eases back when it closes (round five, option B "present"). While
    /// dictating nothing changes; the panel is remembered for when the dictation ends. With Reduce
    /// motion the held pose comes without the flourish or the movement.
    func setPanel(_ next: HyperPanel?, animated: Bool = true) {
        guard next != panel else { return }
        let opened = panel == nil
        panel = next
        panelHand = next.map { HyperPose.hand(for: $0, keeping: panelHand) }
        handLayers.forEach { $0.removeAnimation(forKey: HyperEffect.flourishKey) }
        defer { scheduleGesture() }
        guard mode != .listening else { return }
        let moving = animated && !reduceMotion()
        CATransaction.begin()
        if moving {
            CATransaction.setAnimationDuration(0.35)
            CATransaction.setAnimationTimingFunction(CAMediaTimingFunction(name: .easeOut))
        } else {
            CATransaction.setDisableActions(true)
        }
        let target = HyperPose.make(mode, panel: next, hand: panelHand)
        apply(target, lie: false)
        CATransaction.commit()
        if moving, opened, next != nil, let hand = presentingHand(target) {
            hand.add(HyperEffect.flourish(), forKey: HyperEffect.flourishKey)
        }
    }

    /// The hand a pose holds out towards the panel (raised, or lowered for a panel below), if it
    /// holds one out: not while working or in error, which keep the hands down.
    private func presentingHand(_ p: HyperPose) -> CALayer? {
        guard let side = panelHand else { return nil }
        let (i, offset) = side == .left ? (0, hypot(p.hlx, p.hly)) : (1, hypot(p.hrx, p.hry))
        return offset > 5 ? handLayers[i] : nil
    }

    private func removeEffects() {
        pose.removeAnimation(forKey: HyperEffect.hopKey)
        pose.removeAnimation(forKey: HyperEffect.shakeKey)
        contact.removeAnimation(forKey: HyperEffect.hopKey)
        spark.removeAnimation(forKey: HyperEffect.sparkKey)
        handLayers.forEach {
            $0.removeAnimation(forKey: HyperEffect.flourishKey)
            $0.removeAnimation(forKey: HyperEffect.waveKey)
        }
        pose.removeAnimation(forKey: HyperEffect.gestureKey)
        // The pill hides the mark: a moment under way would hold it on screen.
        mark.removeAnimation(forKey: HyperEffect.markKey)
    }

    private static let aliveKeys = ["breath", "blink", "float", "sway", "hands"]

    /// What depends on the Reduce motion setting follows it (spec 391, R-46): alive's loops,
    /// working's orbit and the small movements' timer. The system's notification says when the
    /// setting changes, so nothing polls; it is listened to only while one of those is in play,
    /// and the listener holds Hyper weakly, so a Hyper that is gone is not kept alive by it. The
    /// notification is delivered on the main queue whichever thread posts it (Apple does not say
    /// which does), so the handler never runs off the main actor.
    private func syncMotionListener() {
        let needed = mode == .alive || mode == .working || idleGestures
        if needed, motionListener == nil {
            let target = WeakHyperTarget(self)
            let center = NSWorkspace.shared.notificationCenter
            let listener = center.addObserver(
                forName: NSWorkspace.accessibilityDisplayOptionsDidChangeNotification, object: nil, queue: .main
            ) { _ in
                MainActor.assumeIsolated {
                    if let hyper = target.hyper {
                        hyper.reduceMotionChanged()
                    } else if let token = target.listener {
                        // Hyper is gone without leaving its mode: stop listening for it.
                        center.removeObserver(token)
                        target.listener = nil
                    }
                }
            }
            target.listener = listener
            motionListener = listener
        } else if !needed, let listener = motionListener {
            NSWorkspace.shared.notificationCenter.removeObserver(listener)
            motionListener = nil
        }
    }

    fileprivate func reduceMotionChanged() {
        // R-46: Reduce motion turned on mid-moment ends the moment (the mark stays, still).
        if reduceMotion(), mark.animation(forKey: HyperEffect.markKey) is CAAnimationGroup {
            mark.removeAnimation(forKey: HyperEffect.markKey)
        }
        startLoops()
        scheduleGesture()
    }

    /// The repeating animations of the mode, when Reduce motion is off; with it on, the mode looks
    /// still (alive as still; working looking up with the dot at rest). Attaching again under the
    /// same keys replaces the loops, so a repeat adds no copy.
    private func startLoops() {
        let reduce = (mode == .alive || mode == .working) && reduceMotion()
        switch mode {
        case .alive:
            if reduce { stopAliveLoops() } else { startAlive() }
        case .working:
            if reduce {
                dotGroup.removeAnimation(forKey: HyperEffect.orbitKey)
            } else {
                dotGroup.add(HyperEffect.orbit(), forKey: HyperEffect.orbitKey)
            }
        default:
            break
        }
    }

    /// Alive when waiting: a breath, a blink, the dot floating a beat behind, the scarf swaying,
    /// the hands floating. All repeat forever inside Core Animation; nothing here runs per frame.
    /// Additive, so they float the pose Hyper holds (a lean towards the panel, for one).
    private func startAlive() {
        func loop(_ keyPath: String, _ values: [CGFloat], _ duration: Double, offset: Double = 0)
            -> CAKeyframeAnimation
        {
            let a = CAKeyframeAnimation(keyPath: keyPath)
            a.values = values
            a.duration = duration
            a.repeatCount = .infinity
            a.calculationMode = .cubic
            a.timeOffset = offset
            a.isAdditive = true
            a.isRemovedOnCompletion = false
            return a
        }
        pose.add(loop("transform.translation.y", [0, -1.1, 0], 3.6), forKey: "breath")
        let blink = CAKeyframeAnimation(keyPath: "transform.scale.y")
        blink.values = [1, 1, 0.08, 1]
        blink.keyTimes = [0, 0.93, 0.96, 1]
        blink.duration = 5.2
        blink.repeatCount = .infinity
        blink.isRemovedOnCompletion = false
        eyes.add(blink, forKey: "blink")
        dotGroup.add(loop("transform.translation.y", [0, -2.4, 0], 3.6, offset: 0.5), forKey: "float")
        trails.add(loop("transform.translation.x", [0, -1.5, 0], 3.6, offset: 0.9), forKey: "sway")
        hands.add(loop("transform.translation.y", [0, 1.6, 0], 3.6, offset: 0.7), forKey: "hands")
    }

    /// Only the loops: a movement or a wave under way finishes. A loop that stops mid-cycle snaps
    /// back to rest in one frame; that is intended (no extra animation under Reduce motion).
    private func stopAliveLoops() {
        for (layer, key) in zip([pose, eyes, dotGroup, trails, hands], Self.aliveKeys) {
            layer.removeAnimation(forKey: key)
        }
    }

    /// Leaving a mode stops its loops. A finite effect or a movement under way finishes, except
    /// on entering dictation, which clears them (`removeEffects`).
    private func stopLoops() {
        stopAliveLoops()
        dotGroup.removeAnimation(forKey: HyperEffect.orbitKey)
    }

    /// Waiting with nothing else going on: the small movements and the hover wave play only then.
    private var waiting: Bool { (mode == .still || mode == .alive) && panel == nil }

    /// Hover: the left hand waves twice (a one-shot animation; nothing stays attached). With
    /// Reduce motion nothing plays: Hyper stays still (issue 464).
    func wave() {
        guard waiting, !reduceMotion(), let hand = handLayers.first else { return }
        let lift = CAKeyframeAnimation(keyPath: "transform.translation.y")
        lift.values = [0, -12, -9, -12, -9, 0]
        lift.duration = 1.1
        lift.calculationMode = .cubic
        lift.isAdditive = true
        hand.add(lift, forKey: HyperEffect.waveKey)
    }

    // MARK: Small movements while waiting

    /// While waiting, now and then, Hyper does one small movement to show it is alive (owner,
    /// 4 December 2026). Between movements nothing is attached and nothing ticks: one timer that
    /// fires once, 20 to 60 s later, then schedules the next. Never while dictating, working, done,
    /// in error or presenting the panel; and with Reduce motion no timer is armed at all (issue
    /// 464) until the setting is turned off.
    var idleGestures = false {
        didSet {
            syncMotionListener()
            scheduleGesture()
        }
    }
    /// Reduce motion, read when a mode, the panel or a movement needs it (a closure so tests can
    /// set it).
    var reduceMotion: () -> Bool = { NSWorkspace.shared.accessibilityDisplayShouldReduceMotion }
    var gestureInterval: ClosedRange<Double> = 20...60
    /// The one pending movement's timer (read by tests, which fire it themselves).
    private(set) var gestureTimer: Timer?
    var gestureScheduled: Bool { gestureTimer != nil }
    /// How many movements have played (tests).
    private(set) var gesturesPlayed = 0
    /// Told of each movement that falls due and plays (the gate logs them).
    var onGesture: (@MainActor (HyperGesture) -> Void)?

    private func scheduleGesture() {
        gestureTimer?.invalidate()
        gestureTimer = nil
        guard idleGestures, waiting, !reduceMotion() else { return }
        // The timer holds a target that holds Hyper weakly, so a Hyper that is gone stops
        // rescheduling.
        let timer = Timer(
            timeInterval: Double.random(in: gestureInterval), target: WeakHyperTarget(self),
            selector: #selector(WeakHyperTarget.fire), userInfo: nil, repeats: false)
        RunLoop.main.add(timer, forMode: .common)
        gestureTimer = timer
    }

    fileprivate func gestureDue() {
        gestureTimer = nil
        // Not while hidden (the spike shows Hyper only after its first phase), nor with Reduce motion.
        if !isHidden, !reduceMotion(), let kind = HyperGesture.allCases.randomElement() {
            gesture(kind)
            onGesture?(kind)
        }
        scheduleGesture()
    }

    /// One short movement, about a second, removed when it ends. Additive, so the breath of alive
    /// carries on under it. The body pivots on its feet (the pose's anchor, set in `build`).
    func gesture(_ kind: HyperGesture) {
        guard waiting else { return }
        let a = CAKeyframeAnimation()
        switch kind {
        case .shake:
            a.keyPath = "transform.rotation.z"
            a.values = [0, 0.07, -0.07, 0.045, -0.045, 0]
            a.duration = 0.7
        case .leanLeft, .leanRight:
            let side: CGFloat = kind == .leanLeft ? -1 : 1
            a.keyPath = "transform.rotation.z"
            a.values = [0, 0.13 * side, 0.13 * side, 0]
            a.keyTimes = [0, 0.3, 0.7, 1]
            a.duration = 1.4
        case .hop:
            a.keyPath = "transform.translation.y"
            a.values = [0, -6, 0, -2.5, 0]
            a.duration = 0.65
        }
        a.calculationMode = .cubic
        a.isAdditive = true
        pose.add(a, forKey: HyperEffect.gestureKey)
        gesturesPlayed += 1
    }

    // MARK: Voice level

    /// The voice level, 0 to 1 (Rust sends it at most 30 times a second while recording). Each call
    /// sets the bars' heights and the dot's pulse once, without implicit animation; nothing runs
    /// between calls. Bars near the middle reach higher, and each jumps on its own beat.
    func setLevel(_ value: CGFloat) {
        level = min(max(value, 0), 1)
        guard mode == .listening else { return }
        phase += 0.42
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        layoutBars()
        let pulse = Layout.dotScale.lie * (1 + level * 0.12)
        dotGroup.transform = CATransform3DMakeScale(pulse, pulse, 1)
        CATransaction.commit()
    }

    /// The bars at the level and phase: all eleven across the pill, or the middle seven between
    /// the hands-free buttons (the others hidden).
    private func layoutBars() {
        let shown = handsFree ? Layout.handsFreeBars : 0...(Layout.barCount - 1)
        let from = handsFree ? Layout.handsFreeBarSpan : Layout.barSpan
        let span = from.upperBound - from.lowerBound
        for (i, bar) in barLayers.enumerated() {
            bar.opacity = countdown == 0 && shown.contains(i) ? 1 : 0
            let u = CGFloat(min(max(i, shown.lowerBound), shown.upperBound) - shown.lowerBound)
                / CGFloat(shown.count - 1)
            let envelope = 0.45 + 0.55 * sin(.pi * (0.08 + u * 0.84))
            let jig = 0.35 + 0.65 * abs(sin(phase * (1.5 + CGFloat(i) * 0.17) + CGFloat(i) * 1.9))
            let height = 5 + level * 22 * envelope * jig
            bar.frame = CGRect(
                x: from.lowerBound + span * u - Layout.barWidth / 2, y: 60 - height / 2,
                width: Layout.barWidth, height: height)
        }
    }

    /// Spike only: stands in for Rust's level calls at 30 a second with a made-up voice.
    func startFakeLevel() {
        stopLevel()
        let timer = Timer(
            timeInterval: 1.0 / 30, target: self, selector: #selector(fakeLevelTick), userInfo: nil,
            repeats: true)
        RunLoop.main.add(timer, forMode: .common)
        levelTimer = timer
    }

    @objc private func fakeLevelTick() {
        fakeClock += 1.0 / 30
        setLevel(CGFloat(Self.madeUpLevel(at: fakeClock)))
    }

    /// The made-up voice's level, `t` seconds in.
    static func madeUpLevel(at t: Double) -> Double {
        let phrase: Double = (sin(t * 0.9) + 1) / 2 > 0.18 ? 1 : 0.15
        let syllable = pow(abs(sin(t * 5.3) * sin(t * 2.1 + 1.3)), 0.7)
        return (0.2 + 0.8 * syllable) * phrase
    }

    private func stopLevel() {
        levelTimer?.invalidate()
        levelTimer = nil
    }

    /// Every layer of Hyper, masks included.
    func allSublayers() -> [CALayer] { layerTree(self) }
}

/// A layer and every layer under it, masks included: the one walk of a layer tree, for Hyper, the
/// bubble's view and the tests.
func layerTree(_ root: CALayer) -> [CALayer] {
    var out: [CALayer] = []
    func walk(_ layer: CALayer) {
        out.append(layer)
        if let mask = layer.mask { walk(mask) }
        layer.sublayers?.forEach(walk)
    }
    walk(root)
    return out
}

/// What the small movements' timer and the Reduce motion observer's block hold: Hyper only weakly,
/// so neither keeps a Hyper that is gone alive (review of PR 440).
@MainActor
private final class WeakHyperTarget: NSObject {
    weak var hyper: HyperLayer?
    /// The Reduce motion listener this target serves, so it can remove itself once Hyper is gone.
    var listener: NSObjectProtocol?
    init(_ hyper: HyperLayer) { self.hyper = hyper }
    @objc func fire() { hyper?.gestureDue() }
}

/// Which mode Hyper shows for the bubble's activity from Rust (spec 391, R-46, R-51, AC-22): the
/// waiting mode while idle (alive in the bubble; a spike phase may set another), listening while a
/// dictation records (Recording, then Locked), and working, done and error as drawn. Pure, so its
/// transitions are tested on their own (review of PR 429). Each call returns the mode to switch
/// to, or nil when nothing changes.
struct HyperActivity: Equatable, Sendable {
    private(set) var base: HyperMode
    private(set) var current = BubbleActivity.idle

    init(base: HyperMode = bubbleWaitingMode) { self.base = base }

    var shown: HyperMode {
        switch current {
        case .idle: base
        case .listening, .handsFree: .listening
        case .working: .working
        case .done: .done
        case .error: .error
        }
    }

    /// The activity Rust sent. The same one again changes nothing, and so does a change between
    /// held and hands-free (Locked after Recording): both are the pill, whose buttons
    /// `setHandsFree` shows. Any other change returns its mode, even the waiting one (a measuring
    /// build may wait in listening, and a real dictation must still stop its made-up voice).
    mutating func activity(_ next: BubbleActivity) -> HyperMode? {
        guard next != current else { return nil }
        let samePill = next.listens && current.listens
        current = next
        return samePill ? nil : shown
    }

    /// A new waiting mode. During a dictation it is kept for the next idle and nothing changes now.
    mutating func wait(_ mode: HyperMode) -> HyperMode? {
        base = mode
        return current == .idle ? mode : nil
    }
}

/// Appends `name` with the time to the file `HYPERME_PERF_LOG` names, once Rust has begun it, on the
/// clock of `perf_marks.rs`; otherwise nothing. Appended as Rust does, so neither overwrites the other.
func perfMark(_ name: String) {
    guard let path = ProcessInfo.processInfo.environment["HYPERME_PERF_LOG"] else { return }
    let file = Darwin.open(path, O_WRONLY | O_APPEND)
    guard file >= 0 else { return }
    let line = Array("\(name)\t\(clock_gettime_nsec_np(CLOCK_UPTIME_RAW))\n".utf8)
    _ = Darwin.write(file, line, line.count)
    Darwin.close(file)
}

/// `perfMark(name)` two refreshes of `view`'s display after what was just drawn is handed to the
/// render server: where the web pages take theirs (two `requestAnimationFrame`s after the content),
/// so a native panel's time compares with a page's (spec 1049 AC-13). Nothing without
/// `HYPERME_PERF_LOG`, or before macOS 14, which has no such link.
@MainActor
final class DrawnMark: NSObject {
    private let name: String
    private var ticks = 0

    private init(_ name: String) { self.name = name }

    static func write(_ name: String, in view: NSView) {
        guard ProcessInfo.processInfo.environment["HYPERME_PERF_LOG"] != nil, #available(macOS 14.0, *) else { return }
        CATransaction.flush()
        view.displayLink(target: DrawnMark(name), selector: #selector(tick(_:))).add(to: .main, forMode: .common)
    }

    @available(macOS 14.0, *)
    @objc private func tick(_ link: CADisplayLink) {
        ticks += 1
        guard ticks == 2 else { return }
        link.invalidate()
        perfMark(name)
    }
}

#if HYPER_SPIKE
/// The panel's and Hyper's side in a measuring build (`HyperSpike.size`). A value of
/// `HYPERME_HYPER_SIZE` that is not used is said on stderr at start-up (and in the spike's log).
let panelSide: CGFloat = {
    let choice = HyperSpike.size(environment: ProcessInfo.processInfo.environment)
    if let problem = choice.problem { FileHandle.standardError.write(Data("HyperMe: \(problem)\n".utf8)) }
    return choice.side
}()

/// The spike's timeline (developer use, only in a gate391 build, switched on at run time by
/// `HYPERME_HYPER_SPIKE=<log file>`). It drives the Hyper the bubble owns (`BubbleView.hyper`) by
/// setting the bubble's waiting mode. Each line of the log is "<name> <seconds since boot>"; an
/// existing log is appended to, never truncated. The first line is the side in use, as
/// "size-<points>" (the gate takes its second field as the start time, so it stays a time), then
/// "size-ignored-..." if `HYPERME_HYPER_SIZE` held a value that was not used, then the phases.
///
/// - Default plan: from the bubble's creation, 90 s each of the bubble with Hyper hidden ("dot":
///   the placeholder dot is gone, so this is the empty bubble), Hyper still, Hyper alive and Hyper
///   listening with a level 30 times a second (`scripts/hyper-spike.sh`).
/// - `HYPERME_HYPER_SPIKE_PLAN=gate`, the owner's gate (`scripts/gate-391.sh --hyper`): Hyper
///   from the start, still until 160 s (the hotkey taps run in the first minute), alive until
///   260 s, listening with the made-up level until 360 s, then alive for the owner's gestures.
///
/// In both, the dictation's activity from Rust wins over the phase (`HyperActivity`), as in a
/// normal build; idle returns to the phase. The black pill's first frame goes to `HYPERME_PERF_LOG`
/// as "drawn pill", on the clock of `perf_marks.rs`; with the glass look (`dictationLook`) it is
/// Hyper's, as "hyper listening", which the gate no longer reads. The small movements while waiting are on, as in a normal build, so the gate measures
/// them; each one is logged as "gesture-<kind>".
@MainActor
final class HyperSpike {
    nonisolated static var logPath: String? {
        ProcessInfo.processInfo.environment["HYPERME_HYPER_SPIKE"].flatMap { $0.isEmpty ? nil : $0 }
    }
    nonisolated static var gatePlan: Bool {
        ProcessInfo.processInfo.environment["HYPERME_HYPER_SPIKE_PLAN"] == "gate"
    }

    /// The side in use, and what was wrong with `HYPERME_HYPER_SIZE` if it was set and not used.
    struct SizeChoice: Equatable, Sendable {
        var side: CGFloat
        var problem: String?
    }

    /// The side of the panel and of Hyper, read once at start-up. `HYPERME_HYPER_SIZE` set to a
    /// whole number of points from 40 to 240 is used (the owner's size test: 72, then 96);
    /// anything else it holds ("72pt", "nan", empty, out of range) is not used and is reported.
    /// Unset or not used, the side is the cell (96 pt since D-15), in a spike run too.
    ///
    /// What a run at another side looks like: Rust's geometry (`hyperme_core::geometry::CELL`)
    /// still assumes the 96 pt cell and places that cell's bottom-left corner, and the panel grows
    /// up and to the right from it, so the pill, a card, the sheet and the hover label, placed for
    /// the cell, can overlap a larger Hyper. So another size is judged only in the centred run,
    /// `scripts/gate-391.sh --only hyper --watch`.
    nonisolated static func size(environment: [String: String]) -> SizeChoice {
        let fallback = cell
        guard let text = environment["HYPERME_HYPER_SIZE"] else { return SizeChoice(side: fallback) }
        // Plain digits only: `Int` would also take a sign ("+72"), which the gate script's own
        // reading of the variable does not.
        if !text.isEmpty, text.allSatisfy({ ("0"..."9").contains($0) }), let points = Int(text),
            (40...240).contains(points)
        {
            return SizeChoice(side: CGFloat(points))
        }
        return SizeChoice(
            side: fallback,
            problem: "HYPERME_HYPER_SIZE=\"\(text)\" is not a whole number of points from 40 to 240; "
                + "using \(Int(fallback)) pt")
    }

    nonisolated static func side(environment: [String: String]) -> CGFloat { size(environment: environment).side }

    private let view: BubbleView
    private let log: FileHandle?
    /// Keeps App Nap from deferring the phase timers (in the first run the "still" phase started
    /// 70 s late, 3 December 2026). Ended when the plan's last phase starts, since it also keeps
    /// the Mac from sleeping when idle.
    private var activityToken: NSObjectProtocol?
    /// The made-up voice of the black pill's listening phase, and how far into it we are.
    private var voice: Timer?
    private var voiceClock = 0.0

    init(
        view: BubbleView, log path: String,
        environment: [String: String] = ProcessInfo.processInfo.environment
    ) {
        self.view = view
        if !FileManager.default.fileExists(atPath: path) {
            FileManager.default.createFile(atPath: path, contents: nil)
        }
        log = FileHandle(forWritingAtPath: path)
        log?.seekToEndOfFile()
        mark("size-\(Int(panelSide))")
        if let problem = Self.size(environment: environment).problem {
            mark("size-ignored-HYPERME_HYPER_SIZE: \(problem)")
        }
        activityToken = ProcessInfo.processInfo.beginActivity(
            options: [.userInitiated, .idleSystemSleepDisabled], reason: "Hyper spike phases")
        view.hyper.onGesture = { [weak self] kind in self?.mark("gesture-\(kind)") }
        // The listening frame is handed to the render server here.
        view.onListening = {
            CATransaction.flush()
            perfMark("hyper listening")
        }
        let plan: [(at: Double, name: String, mode: HyperMode, fakeLevel: Bool)]
        if Self.gatePlan {
            plan = [(160, "alive", .alive, false), (260, "listening", .listening, true), (360, "gestures", .alive, false)]
            view.setWaiting(.still)
            mark("still")
        } else {
            view.blank = true
            plan = [
                (90, "still", .still, false), (180, "alive", .alive, false),
                (270, "listening", .listening, true), (360, "end", .still, false),
            ]
            mark("dot")
        }
        for (index, step) in plan.enumerated() {
            let last = index == plan.count - 1
            DispatchQueue.main.asyncAfter(deadline: .now() + step.at) { [weak self] in
                MainActor.assumeIsolated {
                    self?.enter(step.name, step.mode, fakeLevel: step.fakeLevel)
                    if last { self?.endActivity() }
                }
            }
        }
    }

    private func endActivity() {
        if let token = activityToken { ProcessInfo.processInfo.endActivity(token) }
        activityToken = nil
    }

    private func enter(_ name: String, _ mode: HyperMode, fakeLevel: Bool) {
        view.blank = false
        if voice != nil {
            voice?.invalidate()
            voice = nil
            view.controller?.apply(.activity(.idle))
        }
        if mode == .listening, dictationLook == .black {
            dictate()
        } else {
            view.fakeLevel = fakeLevel
            view.setWaiting(mode)
        }
        mark(name)
    }

    /// The listening phase with the black pill (spec 1364, AC-13): a held dictation with the made-up
    /// voice, 30 levels a second, through the commands Rust sends, since Hyper is covered then.
    private func dictate() {
        view.controller?.apply(.activity(.listening, pill: NSRect(x: -12, y: 32, width: 120, height: 32)))
        let timer = Timer(timeInterval: 1.0 / 30, repeats: true) { [weak self] _ in
            MainActor.assumeIsolated {
                guard let self else { return }
                self.voiceClock += 1.0 / 30
                self.view.controller?.apply(.level(Float(HyperLayer.madeUpLevel(at: self.voiceClock))))
            }
        }
        RunLoop.main.add(timer, forMode: .common)
        voice = timer
    }

    private func mark(_ phase: String) {
        let line = "\(phase) \(ProcessInfo.processInfo.systemUptime)\n"
        log?.write(Data(line.utf8))
    }
}
#else
/// The panel's side: the bubble's 96 pt cell.
let panelSide: CGFloat = cell
#endif
