// Hyper, the HyperMe companion, as Core Animation layers (spec 391; the look agreed by the owner on
// 3 December 2026 in docs/ux/hyper.html, the route in docs/research/2026-12-03-companion-avatar.md).
// This is the spike: the body, face, dot, scarf, hands and voice bars, and three modes to measure:
// still (nothing attached, nothing drawn), alive (repeating animations that Core Animation runs on
// its own, so this process does no work per frame) and listening (the morph into the recording
// pill, with bars following a voice level set up to 30 times a second; the owner chose bars on
// 4 December 2026).
//
// Every part is laid out in the preview's 120-unit space, y down, and scaled to the layer's size.
import AppKit
import QuartzCore

enum HyperMode: Equatable, Sendable {
    case still
    case alive
    case listening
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

/// Standing up and lying down, as in the preview's `G` table.
private enum Pose {
    static let body = (stand: CGRect(x: 32, y: 28, width: 56, height: 74), lie: CGRect(x: 8, y: 40, width: 104, height: 40))
    static let dot = (stand: CGPoint(x: 60, y: 13), lie: CGPoint(x: 27, y: 60))
    static let dotScale = (stand: CGFloat(1), lie: CGFloat(1.25))
    static let gloss = (stand: CGRect(x: 38, y: 33, width: 22, height: 10), lie: CGRect(x: 26, y: 42.3, width: 52, height: 6.4))
    static let ground = (stand: CGRect(x: 30, y: 104.5, width: 60, height: 9), lie: CGRect(x: 10, y: 84, width: 100, height: 8))
    /// The bars' span inside the pill, right of the dot.
    static let barSpan: ClosedRange<CGFloat> = 45...99
    static let barCount = 11
    static let barWidth: CGFloat = 3.6
}

@MainActor
final class HyperLayer: CALayer {
    private(set) var mode = HyperMode.still
    // Lazy, so the copies Core Animation makes with `init(layer:)` build no parts of their own.
    private(set) lazy var pose = CALayer()
    private(set) lazy var ground = CAGradientLayer()
    private(set) lazy var trails = CALayer()
    private(set) lazy var hands = CALayer()
    private(set) lazy var body = CAGradientLayer()
    private(set) lazy var gloss = CAGradientLayer()
    private(set) lazy var face = CALayer()
    private(set) lazy var eyes = CALayer()
    private(set) lazy var dotGroup = CALayer()
    private(set) lazy var bars = CALayer()
    private(set) var barLayers: [CALayer] = []
    private var trailLayers: [CALayer] = []
    private var handLayers: [CALayer] = []
    private var levelTimer: Timer?
    /// Listens for the Reduce motion setting changing, only while alive (nil otherwise).
    private var motionListener: NSObjectProtocol?
    private var level: CGFloat = 0
    private var phase: CGFloat = 0
    private var fakeClock: Double = 0

    var levelTimerRunning: Bool { levelTimer != nil }

    init(size: CGFloat) {
        super.init()
        isGeometryFlipped = true
        sublayerTransform = CATransform3DMakeScale(size / 120, size / 120, 1)
        build()
        place(lie: false)
        setContentsScale(NSScreen.main?.backingScaleFactor ?? 2)
    }

    /// Every part drawn at the screen's scale; the bubble's view calls this again when the
    /// backing scale changes (a move to another screen).
    func setContentsScale(_ scale: CGFloat) {
        allSublayers().forEach { $0.contentsScale = scale }
    }

    override init(layer: Any) { super.init(layer: layer) }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("not used") }

    // MARK: Parts

    private func build() {
        // Anchored at the feet, so a lean or a shake pivots there.
        pose.anchorPoint = CGPoint(x: 0.5, y: 102.0 / 120)
        pose.frame = CGRect(x: 0, y: 0, width: 120, height: 120)
        addSublayer(pose)

        ground.type = .radial
        ground.colors = [rgb(0x000000, 0.38), rgb(0x000000, 0)]
        ground.startPoint = CGPoint(x: 0.5, y: 0.5)
        ground.endPoint = CGPoint(x: 1, y: 1)
        pose.addSublayer(ground)

        // The scarf: the logo's two trails.
        for (frame, alpha) in [
            (CGRect(x: 7, y: 52, width: 23, height: 9), 0.5), (CGRect(x: 15, y: 66, width: 16, height: 9), 0.3),
        ] {
            let trail = CALayer()
            trail.frame = frame
            trail.cornerRadius = 4.5
            trail.backgroundColor = rgb(0xffffff, alpha)
            trails.addSublayer(trail)
            trailLayers.append(trail)
        }
        trails.frame = pose.bounds
        pose.addSublayer(trails)

        for x in [CGFloat(19), 101] {
            let hand = glass()
            hand.frame = CGRect(x: x - 7, y: 73, width: 14, height: 14)
            hand.cornerRadius = 7
            hands.addSublayer(hand)
            handLayers.append(hand)
        }
        hands.frame = pose.bounds
        pose.addSublayer(hands)

        // The frosted-glass body: a gradient, a rim and a soft violet shadow.
        body.colors = [rgb(0xffffff), rgb(0xf1eeff), rgb(0xcfc4ff)]
        body.locations = [0, 0.5, 1]
        body.borderColor = rgb(0xffffff, 0.75)
        body.borderWidth = 1
        body.shadowColor = rgb(0x1a0f4d)
        body.shadowOpacity = 0.38
        body.shadowRadius = 3
        body.shadowOffset = CGSize(width: 0, height: 3)
        pose.addSublayer(body)

        gloss.type = .radial
        gloss.colors = [rgb(0xffffff, 0.9), rgb(0xffffff, 0)]
        gloss.startPoint = CGPoint(x: 0.5, y: 0.5)
        gloss.endPoint = CGPoint(x: 1, y: 1)
        pose.addSublayer(gloss)

        buildFace()
        pose.addSublayer(face)

        // The voice: rounded bars, violet and lilac in turn, centred on the pill's middle line.
        for i in 0..<Pose.barCount {
            let bar = CALayer()
            bar.backgroundColor = i % 2 == 0 ? rgb(0x8f74ff) : rgb(0xc9bbff)
            bar.cornerRadius = Pose.barWidth / 2
            bars.addSublayer(bar)
            barLayers.append(bar)
        }
        bars.frame = pose.bounds
        bars.opacity = 0
        pose.addSublayer(bars)

        // The violet dot and its glow, centred on the group's position.
        dotGroup.bounds = CGRect(x: -12, y: -12, width: 24, height: 24)
        let glow = CAGradientLayer()
        glow.type = .radial
        glow.colors = [rgb(0xa08cff, 0.75), rgb(0xa08cff, 0)]
        glow.startPoint = CGPoint(x: 0.5, y: 0.5)
        glow.endPoint = CGPoint(x: 1, y: 1)
        glow.frame = CGRect(x: -11, y: -11, width: 22, height: 22)
        dotGroup.addSublayer(glow)
        let dot = CAGradientLayer()
        dot.type = .radial
        dot.colors = [rgb(0xffffff), rgb(0xcdbfff), rgb(0x8f74ff), rgb(0x5b3fe0)]
        dot.locations = [0, 0.22, 0.68, 1]
        dot.startPoint = CGPoint(x: 0.35, y: 0.3)
        dot.endPoint = CGPoint(x: 1.1, y: 1.05)
        dot.frame = CGRect(x: -6, y: -6, width: 12, height: 12)
        dot.cornerRadius = 6
        dot.masksToBounds = true
        dotGroup.addSublayer(dot)
        pose.addSublayer(dotGroup)
    }

    private func glass() -> CAGradientLayer {
        let layer = CAGradientLayer()
        layer.colors = [rgb(0xffffff), rgb(0xf1eeff), rgb(0xcfc4ff)]
        layer.borderColor = rgb(0xffffff, 0.75)
        layer.borderWidth = 1
        layer.shadowColor = rgb(0x1a0f4d)
        layer.shadowOpacity = 0.3
        layer.shadowRadius = 2
        layer.shadowOffset = CGSize(width: 0, height: 2)
        return layer
    }

    /// The dark visor, two violet eyes with catchlights, cheeks and a smile.
    private func buildFace() {
        face.frame = CGRect(x: 0, y: 0, width: 120, height: 120)
        let visor = CAGradientLayer()
        visor.colors = [rgb(0x2c2c36), rgb(0x08080b)]
        visor.frame = CGRect(x: 38, y: 44, width: 44, height: 30)
        visor.cornerRadius = 15
        face.addSublayer(visor)
        let visorGloss = CAGradientLayer()
        visorGloss.colors = [rgb(0xffffff, 0.2), rgb(0xffffff, 0)]
        visorGloss.frame = CGRect(x: 38, y: 44, width: 44, height: 15)
        visorGloss.cornerRadius = 7.5
        visorGloss.maskedCorners = [.layerMinXMinYCorner, .layerMaxXMinYCorner]
        face.addSublayer(visorGloss)

        // The eyes share a layer centred on their middle line, so one scale blinks both.
        eyes.frame = CGRect(x: 44, y: 52.5, width: 32, height: 11)
        for x in [CGFloat(3.5), 21.5] {
            let eye = CAGradientLayer()
            eye.colors = [rgb(0xece6ff), rgb(0xad96ff), rgb(0x7c5cff)]
            eye.locations = [0, 0.5, 1]
            eye.frame = CGRect(x: x, y: 0, width: 7, height: 11)
            eye.cornerRadius = 3.5
            let catchlight = CALayer()
            catchlight.backgroundColor = rgb(0xffffff, 0.95)
            catchlight.frame = CGRect(x: 0.75, y: 1.65, width: 2.9, height: 2.9)
            catchlight.cornerRadius = 1.45
            eye.addSublayer(catchlight)
            eyes.addSublayer(eye)
        }
        face.addSublayer(eyes)

        for x in [CGFloat(39.5), 80.5] {
            let cheek = CALayer()
            cheek.backgroundColor = rgb(0xc9bbff, 0.5)
            cheek.frame = CGRect(x: x - 3.3, y: 77.7, width: 6.6, height: 6.6)
            cheek.cornerRadius = 3.3
            face.addSublayer(cheek)
        }

        let smile = CAShapeLayer()
        let path = CGMutablePath()
        path.move(to: CGPoint(x: 55, y: 66.5))
        path.addQuadCurve(to: CGPoint(x: 65, y: 66.5), control: CGPoint(x: 60, y: 71))
        smile.path = path
        smile.fillColor = nil
        smile.strokeColor = rgb(0xc9bbff)
        smile.lineWidth = 2.2
        smile.lineCap = .round
        face.addSublayer(smile)
    }

    // MARK: Modes

    /// Moves every part to standing or lying. Inside an animated transaction the change blends.
    private func place(lie: Bool) {
        let frame = lie ? Pose.body.lie : Pose.body.stand
        body.frame = frame
        body.cornerRadius = lie ? 20 : 28
        body.shadowPath = CGPath(
            roundedRect: CGRect(origin: .zero, size: frame.size), cornerWidth: body.cornerRadius,
            cornerHeight: body.cornerRadius, transform: nil)
        gloss.frame = lie ? Pose.gloss.lie : Pose.gloss.stand
        ground.frame = lie ? Pose.ground.lie : Pose.ground.stand
        dotGroup.position = lie ? Pose.dot.lie : Pose.dot.stand
        let scale = lie ? Pose.dotScale.lie : Pose.dotScale.stand
        dotGroup.transform = CATransform3DMakeScale(scale, scale, 1)
        face.opacity = lie ? 0 : 1
        trails.opacity = lie ? 0 : 1
        hands.opacity = lie ? 0 : 1
        bars.opacity = lie ? 1 : 0
    }

    /// Switches mode. Recording never waits on this: Rust tells the bubble after it has started.
    func setMode(_ next: HyperMode, animated: Bool = true) {
        let wasLying = mode == .listening
        mode = next
        // A new dictation starts from silence, never with the last one's tall bars.
        if wasLying, next != .listening { level = 0 }
        stopAlive()
        stopLevel()
        CATransaction.begin()
        if animated {
            CATransaction.setAnimationDuration(0.35)
            CATransaction.setAnimationTimingFunction(CAMediaTimingFunction(controlPoints: 0.3, 1.2, 0.5, 1))
        } else {
            CATransaction.setDisableActions(true)
        }
        place(lie: next == .listening)
        if animated, wasLying != (next == .listening) {
            // The shadow's path does not blend on its own.
            let shadow = CABasicAnimation(keyPath: "shadowPath")
            shadow.fromValue = body.presentation()?.shadowPath
            body.add(shadow, forKey: "shadowPath")
        }
        if next == .listening { setLevel(level) }
        CATransaction.commit()
        if next == .alive { listenForReduceMotion() }
        scheduleGesture()
    }

    private static let aliveKeys = ["breath", "blink", "float", "sway", "hands"]

    /// Alive follows the Reduce motion setting (spec 391, R-46): on, nothing is attached and Hyper
    /// looks as in still; off, the loops run. The system's notification says when the setting
    /// changes, so nothing polls; it is listened to only while alive, and the listener holds Hyper
    /// weakly, so a Hyper that is gone is not kept alive by it. The notification is delivered on the
    /// main queue whichever thread posts it (Apple does not say which does), so the handler never
    /// runs off the main actor.
    private func listenForReduceMotion() {
        let target = WeakHyperTarget(self)
        motionListener = NSWorkspace.shared.notificationCenter.addObserver(
            forName: NSWorkspace.accessibilityDisplayOptionsDidChangeNotification, object: nil, queue: .main
        ) { _ in
            MainActor.assumeIsolated { target.hyper?.applyReduceMotion() }
        }
        applyReduceMotion()
    }

    fileprivate func applyReduceMotion() {
        guard mode == .alive else { return }
        if reduceMotion() { stopAliveLoops() } else { startAlive() }
    }

    /// Alive when waiting: a breath, a blink, the dot floating a beat behind, the scarf swaying,
    /// the hands floating. All repeat forever inside Core Animation; nothing here runs per frame.
    /// Attaching again under the same keys replaces the loops, so a repeat adds no copy.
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

    private func stopAlive() {
        if let listener = motionListener {
            NSWorkspace.shared.notificationCenter.removeObserver(listener)
            motionListener = nil
        }
        [pose, eyes, dotGroup, trails, hands].forEach { $0.removeAllAnimations() }
    }

    /// Hover: the left hand waves twice (a one-shot animation; nothing stays attached).
    func wave() {
        guard mode != .listening, let hand = handLayers.first else { return }
        let lift = CAKeyframeAnimation(keyPath: "transform.translation.y")
        lift.values = [0, -12, -9, -12, -9, 0]
        lift.duration = 1.1
        lift.calculationMode = .cubic
        hand.add(lift, forKey: "wave")
    }

    // MARK: Small movements while waiting

    /// While waiting, now and then, Hyper does one small movement to show it is alive (owner,
    /// 4 December 2026). Between movements nothing is attached and nothing ticks: one timer that
    /// fires once, 20 to 60 s later, then schedules the next. Never while dictating, never with
    /// Reduce motion.
    var idleGestures = false {
        didSet { scheduleGesture() }
    }
    /// Reduce motion, read when a movement is due (a closure so tests can set it).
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
        guard idleGestures, mode != .listening else { return }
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
        guard mode != .listening else { return }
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
        pose.add(a, forKey: "gesture")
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
        let span = Pose.barSpan.upperBound - Pose.barSpan.lowerBound
        for (i, bar) in barLayers.enumerated() {
            let u = CGFloat(i) / CGFloat(Pose.barCount - 1)
            let envelope = 0.45 + 0.55 * sin(.pi * (0.08 + u * 0.84))
            let jig = 0.35 + 0.65 * abs(sin(phase * (1.5 + CGFloat(i) * 0.17) + CGFloat(i) * 1.9))
            let height = 5 + level * 22 * envelope * jig
            bar.frame = CGRect(
                x: Pose.barSpan.lowerBound + span * u - Pose.barWidth / 2, y: 60 - height / 2,
                width: Pose.barWidth, height: height)
        }
        let pulse = Pose.dotScale.lie * (1 + level * 0.12)
        dotGroup.transform = CATransform3DMakeScale(pulse, pulse, 1)
        CATransaction.commit()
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
        let t = fakeClock
        let phrase: Double = (sin(t * 0.9) + 1) / 2 > 0.18 ? 1 : 0.15
        let syllable = pow(abs(sin(t * 5.3) * sin(t * 2.1 + 1.3)), 0.7)
        setLevel(CGFloat((0.2 + 0.8 * syllable) * phrase))
    }

    private func stopLevel() {
        levelTimer?.invalidate()
        levelTimer = nil
    }

    func allSublayers() -> [CALayer] {
        var out: [CALayer] = []
        func walk(_ layer: CALayer) {
            out.append(layer)
            layer.sublayers?.forEach(walk)
        }
        walk(self)
        return out
    }
}

/// What the small movements' timer and the Reduce motion observer's block hold: Hyper only weakly,
/// so neither keeps a Hyper that is gone alive (review of PR 440).
@MainActor
private final class WeakHyperTarget: NSObject {
    weak var hyper: HyperLayer?
    init(_ hyper: HyperLayer) { self.hyper = hyper }
    @objc func fire() { hyper?.gestureDue() }
}

/// Which mode Hyper shows: the waiting mode it was given (`base`), or listening while a dictation
/// records. Pure, so its transitions are tested on their own (review of PR 429). Each call returns
/// the mode to switch to, or nil when nothing changes.
struct HyperActivity: Equatable, Sendable {
    private(set) var base = HyperMode.still
    private(set) var dictating = false

    var shown: HyperMode { dictating ? .listening : base }

    /// A dictation's activity from Rust. Listening enters once (Recording, then Locked); working
    /// or idle returns to the base, and changes nothing if no dictation was listening.
    mutating func activity(_ activity: BubbleActivity) -> HyperMode? {
        switch activity {
        case .listening:
            guard !dictating else { return nil }
            dictating = true
            return .listening
        case .idle, .working, .done, .error:
            guard dictating else { return nil }
            dictating = false
            return base
        }
    }

    /// A new waiting mode. Mid-dictation it is kept for later and nothing changes now.
    mutating func wait(_ mode: HyperMode) -> HyperMode? {
        base = mode
        return dictating ? nil : mode
    }
}

#if HYPER_SPIKE
/// The panel's side: the 60 pt cell, or Hyper's 120 pt during the spike.
let panelSide: CGFloat = HyperSpike.logPath == nil ? cell : 120

/// The spike's timeline (developer use, only in a gate391 build, switched on at run time by
/// `HYPERME_HYPER_SPIKE=<log file>`). Each phase's start goes to the log as "<phase> <seconds
/// since boot>"; an existing log is appended to, never truncated.
///
/// - Default plan: from the bubble's creation, 90 s each of today's placeholder, Hyper still,
///   Hyper alive and Hyper listening with a level 30 times a second (`scripts/hyper-spike.sh`).
/// - `HYPERME_HYPER_SPIKE_PLAN=gate`, the owner's gate (`scripts/gate-391.sh --hyper`): Hyper
///   from the start, still until 160 s (the hotkey taps run in the first minute), alive until
///   260 s, listening with the made-up level until 360 s, then alive for the owner's gestures.
///
/// In both, the dictation's activity from Rust wins over the phase (`HyperActivity`): listening
/// shows Hyper's pill, and the time of its first committed frame goes to `HYPERME_PERF_LOG` as
/// "hyper listening", on the clock of `perf_marks.rs`; idle or working returns to the phase.
@MainActor
final class HyperSpike {
    nonisolated static var logPath: String? {
        ProcessInfo.processInfo.environment["HYPERME_HYPER_SPIKE"].flatMap { $0.isEmpty ? nil : $0 }
    }
    nonisolated static var gatePlan: Bool {
        ProcessInfo.processInfo.environment["HYPERME_HYPER_SPIKE_PLAN"] == "gate"
    }

    private let host: NSView
    private let hyper = HyperLayer(size: 120)
    private let log: FileHandle?
    private let perfLog = ProcessInfo.processInfo.environment["HYPERME_PERF_LOG"]
    private var modes = HyperActivity()
    /// The phase plays a made-up voice level while listening.
    private var fakeLevel = false
    /// Keeps App Nap from deferring the phase timers (in the first run the "still" phase started
    /// 70 s late, 3 December 2026). Ended when the plan's last phase starts, since it also keeps
    /// the Mac from sleeping when idle.
    private var activityToken: NSObjectProtocol?

    init(host: NSView, log path: String) {
        self.host = host
        if !FileManager.default.fileExists(atPath: path) {
            FileManager.default.createFile(atPath: path, contents: nil)
        }
        log = FileHandle(forWritingAtPath: path)
        log?.seekToEndOfFile()
        activityToken = ProcessInfo.processInfo.beginActivity(
            options: [.userInitiated, .idleSystemSleepDisabled], reason: "Hyper spike phases")
        hyper.frame = CGRect(x: 0, y: 0, width: 120, height: 120)
        host.layer?.addSublayer(hyper)
        // The small movements while waiting are on, so the gate measures them (still and alive).
        hyper.idleGestures = true
        hyper.onGesture = { [weak self] kind in self?.mark("gesture-\(kind)") }
        let plan: [(at: Double, name: String, mode: HyperMode?, fakeLevel: Bool)]
        if Self.gatePlan {
            plan = [(160, "alive", .alive, false), (260, "listening", .listening, true), (360, "gestures", .alive, false)]
            hideDot()
            mark("still")
        } else {
            hyper.isHidden = true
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

    private func enter(_ name: String, _ mode: HyperMode?, fakeLevel: Bool) {
        hideDot()
        let wasHidden = hyper.isHidden
        hyper.isHidden = false
        self.fakeLevel = fakeLevel
        let next = mode.flatMap { modes.wait($0) }
        if let next {
            show(next)
        } else if wasHidden {
            // Shown for the first time mid-dictation: it shows what the dictation is doing.
            hyper.setMode(modes.shown, animated: false)
        }
        mark(name)
    }

    func activity(_ activity: BubbleActivity) {
        // Followed even while Hyper is hidden, so it never shows the wrong thing when it appears.
        guard let next = modes.activity(activity), !hyper.isHidden else { return }
        show(next)
        if next == .listening {
            hyper.setLevel(0.5)
            // The frame is handed to the render server here.
            CATransaction.flush()
            perfMark("hyper listening")
        }
    }

    /// Shows a mode; a waiting mode that is the listening phase plays the made-up voice again.
    private func show(_ mode: HyperMode) {
        hyper.setMode(mode, animated: true)
        if mode == .listening, !modes.dictating, fakeLevel { hyper.startFakeLevel() }
    }

    func hovered() { hyper.wave() }

    private func hideDot() {
        host.layer?.sublayers?.first { $0 !== hyper }?.isHidden = true
    }

    private func mark(_ phase: String) {
        let line = "\(phase) \(ProcessInfo.processInfo.systemUptime)\n"
        log?.write(Data(line.utf8))
    }

    private func perfMark(_ name: String) {
        guard let perfLog, let file = FileHandle(forWritingAtPath: perfLog) else { return }
        file.seekToEndOfFile()
        file.write(Data("\(name)\t\(clock_gettime_nsec_np(CLOCK_UPTIME_RAW))\n".utf8))
        try? file.close()
    }
}
#else
/// The panel's side: the bubble's 60 pt cell.
let panelSide: CGFloat = cell
#endif
