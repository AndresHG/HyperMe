// Hyper's effects as Core Animation animations (spec 391, R-46 and R-51), sampled from the curves of
// the page the owner decided from (docs/ux/hyper-round-5.html, its `tick`). Every one is finite
// and removed when it ends, except the dot circling the head while working, which repeats inside
// Core Animation's render tree for as long as working lasts: nothing here runs per frame in
// HyperMe's process.
import QuartzCore

enum HyperEffect {
    // Keys under which HyperLayer attaches each effect.
    static let orbitKey = "orbit"
    static let hopKey = "hop"
    static let sparkKey = "spark"
    static let shakeKey = "shake"
    static let flourishKey = "flourish"
    static let fadeKey = "fade"
    /// The small movement while waiting (on the pose) and the hover wave (on the left hand).
    static let gestureKey = "gesture"
    static let waveKey = "wave"
    /// The dot easing back to its rest from wherever the orbit had it when working ends.
    static let settleKey = "settle"
    /// The mark's moment when something starts to wait (or its fade with Reduce motion).
    static let markKey = "mark"

    /// Where the dot rests over the head, and the ellipse it circles while working: 30 wide each
    /// way and 9 up and down, centred 6 below the rest (the page's `orbit`).
    static let orbitCentre = CGPoint(x: 60, y: 19)
    static let orbitRadius = CGSize(width: 30, height: 9)
    /// One turn: the page advances the angle 3.4 radians a second.
    static let orbitPeriod = 2 * Double.pi / 3.4

    /// Values of `f` at `count` evenly spaced moments from 0 to 1.
    private static func samples(_ count: Int, _ f: (CGFloat) -> CGFloat) -> [CGFloat] {
        (0...count).map { f(CGFloat($0) / CGFloat(count)) }
    }

    private static func keyframes(_ keyPath: String, _ duration: Double, additive: Bool = false, _ values: [CGFloat])
        -> CAKeyframeAnimation
    {
        let a = CAKeyframeAnimation(keyPath: keyPath)
        a.values = values
        a.duration = duration
        a.isAdditive = additive
        return a
    }

    /// Working: the dot circles the head, clockwise from the top, a little fainter while it passes
    /// behind (the top half of the ellipse). One group, repeated forever in the render tree.
    static func orbit() -> CAAnimationGroup {
        let steps = 48
        let angles = (0...steps).map { -CGFloat.pi / 2 + 2 * .pi * CGFloat($0) / CGFloat(steps) }
        let position = CAKeyframeAnimation(keyPath: "position")
        position.values = angles.map {
            NSValue(
                point: CGPoint(
                    x: orbitCentre.x + cos($0) * orbitRadius.width, y: orbitCentre.y + sin($0) * orbitRadius.height))
        }
        let opacity = CAKeyframeAnimation(keyPath: "opacity")
        opacity.values = angles.map { sin($0) < -0.2 ? 0.55 : 1 }
        let group = CAAnimationGroup()
        group.animations = [position, opacity]
        group.duration = orbitPeriod
        position.duration = orbitPeriod
        opacity.duration = orbitPeriod
        group.repeatCount = .infinity
        // Kept while it lasts: Core Animation would otherwise drop it from a layer on no screen.
        group.isRemovedOnCompletion = false
        return group
    }

    /// Done: one hop of 7 up and down, about half a second, added to the body's pose.
    static func hop() -> CAKeyframeAnimation {
        keyframes("transform.translation.y", 1 / 1.9, additive: true, samples(16) { -sin($0 * .pi) * 7 })
    }

    /// The contact shadow under a hop: narrower and fainter while Hyper is in the air.
    static func hopShadow() -> CAAnimationGroup {
        let air = samples(16) { 1 - sin($0 * .pi) * 7 / 14 }
        let group = CAAnimationGroup()
        group.animations = [
            keyframes("transform.scale.x", 1 / 1.9, air), keyframes("opacity", 1 / 1.9, air.map { $0 * $0 }),
        ]
        group.duration = 1 / 1.9
        return group
    }

    /// Done: a yellow spark by the head that turns, grows and fades, about a second and a half.
    static func spark() -> CAAnimationGroup {
        let duration = 1 / 0.7
        let group = CAAnimationGroup()
        group.animations = [
            keyframes("opacity", duration, samples(20) { sin((1 - $0) * .pi) }),
            keyframes("transform.rotation.z", duration, samples(20) { $0 * 50 * .pi / 180 }),
            keyframes("transform.scale", duration, samples(20) { 0.6 + $0 * 0.6 }),
        ]
        group.duration = duration
        return group
    }

    /// Error: a quick shake from side to side that dies away, under half a second.
    static func shake() -> CAKeyframeAnimation {
        let duration = 1 / 2.2
        return keyframes(
            "transform.translation.x", duration, additive: true,
            samples(28) { sin($0 * CGFloat(duration) * 40) * 2.2 * (1 - $0) })
    }

    /// The panel opening: the raised hand's one small flourish, about three quarters of a second.
    static func flourish() -> CAKeyframeAnimation {
        keyframes("transform.translation.y", 1 / 1.3, additive: true, samples(24) { sin((1 - $0) * .pi * 3) * 5 * (1 - $0) })
    }

    /// Leaving working: the dot eases from where the orbit had it (`from`, its position and
    /// opacity on screen) back to rest, instead of jumping there in one frame. Finite; it takes
    /// the pose's own easing time.
    static func settle(from position: CGPoint, opacity: Float) -> CAAnimationGroup {
        let move = CABasicAnimation(keyPath: "position")
        move.fromValue = NSValue(point: position)
        let fade = CABasicAnimation(keyPath: "opacity")
        fade.fromValue = opacity
        let group = CAAnimationGroup()
        group.animations = [move, fade]
        group.duration = 0.35
        move.duration = 0.35
        fade.duration = 0.35
        group.timingFunction = CAMediaTimingFunction(name: .easeOut)
        return group
    }

    /// The breath of the mark's moment: R-12's 3.2 s.
    static let markBreath: Double = 3.2

    /// The mark's moment, as the page draws it (docs/ux/hyper-round-6.html, section 1, its `tick`):
    /// it fades in as it pops (a quarter larger over the first 0.45 s), then pulses three times, a
    /// seventh larger at the top of each slow breath of 3.2 s, then holds. On Hyper it is the
    /// three breaths of R-12 and R-35 (it replaces the ring's breaths; it does not add to them).
    /// Finite and removed when it ends; nothing repeats.
    static func markMoment() -> CAAnimationGroup {
        let duration = 3 * markBreath
        let count = 192
        func at(_ u: CGFloat) -> (shown: CGFloat, scale: CGFloat) {
            let t = Double(u) * duration
            // The page's ease in, held at exactly 1 once it is all but there.
            let ease = 1 - exp(-8 * t)
            let shown = CGFloat(ease > 0.99 ? 1 : ease)
            let breath = CGFloat((1 - cos(2 * Double.pi * t / markBreath)) / 2)
            let pop: CGFloat = t < 0.45 ? CGFloat(sin(t / 0.45 * Double.pi)) * 0.25 : 0
            return (shown, shown * (1 + breath * 0.14 + pop))
        }
        let group = CAAnimationGroup()
        group.animations = [
            keyframes("transform.scale", duration, samples(count) { at($0).scale }),
            keyframes("opacity", duration, samples(count) { at($0).shown }),
        ]
        group.duration = duration
        return group
    }

    /// One opacity change over `duration`: the fades of a state, and of the mark.
    private static func opacity(from: Float, to: Float, _ duration: Double) -> CABasicAnimation {
        let a = CABasicAnimation(keyPath: "opacity")
        a.fromValue = from
        a.toValue = to
        a.duration = duration
        return a
    }

    /// The mark with Reduce motion: a fade in, at its full size.
    static func markFade() -> CABasicAnimation { opacity(from: 0, to: 1, 0.4) }

    /// The mark going away when nothing waits: a short fade out from what is on screen (opacity
    /// only, so the same with Reduce motion).
    static func markFadeOut(from start: Float = 1) -> CABasicAnimation { opacity(from: start, to: 0, 0.25) }

    /// Reduce motion: a change of state fades in instead of moving.
    static func fade() -> CABasicAnimation { opacity(from: 0.3, to: 1, 0.3) }
}
