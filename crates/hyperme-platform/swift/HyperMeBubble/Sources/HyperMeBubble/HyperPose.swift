// Hyper's poses (spec 391, R-46 and R-51): each state is a set of numbers, taken from the page the
// owner decided from on 4 December 2026 (docs/ux/hyper-round-5.html, its `BASE`, `POSE`, `WORK`
// and `PANEL` tables and its section "For the builder"). HyperLayer eases its layers from one set
// to the next; these are pure values, so they are tested on their own.
//
// Units are the page's: points of the 120-unit drawing for offsets, degrees for `tilt`, and -1 to
// 1 for `turn` (left to right) and `pitch` (1 is looking up).
import CoreGraphics

/// Where the quick-sheet panel lies from Hyper, in screen terms: x to the right, y up (AppKit's).
/// Only the direction counts. The panel is usually up and to the left, but its place depends on
/// where Hyper is on the screen.
struct HyperPanel: Equatable, Sendable {
    var dx: CGFloat
    var dy: CGFloat

    static let above = HyperPanel(dx: 0, dy: 1)
    static let upLeft = HyperPanel(dx: -1, dy: 1)
    static let upRight = HyperPanel(dx: 1, dy: 1)
    static let left = HyperPanel(dx: -1, dy: 0)
    static let right = HyperPanel(dx: 1, dy: 0)
    static let below = HyperPanel(dx: 0, dy: -1)
}

struct HyperPose: Equatable, Sendable {
    /// The whole body's lean in degrees (positive clockwise), pivoting where it stands.
    var tilt: CGFloat = 0
    /// The body raised (negative) or sunk (positive).
    var dy: CGFloat = 0
    var stretch: CGFloat = 0
    /// The eyes' height, 1 open.
    var eyeS: CGFloat = 1
    /// Happy eyes (two arcs) instead of the open ones.
    var happy: CGFloat = 0
    /// Where the eyes look, inside the visor.
    var lx: CGFloat = 0
    var ly: CGFloat = 0
    /// The head turned left (-1) or right (1): the face, hands and scarf slide over each other.
    var turn: CGFloat = 0
    /// The head tipped up (1) or down (-1).
    var pitch: CGFloat = 0
    var worry: CGFloat = 0
    var browUp: CGFloat = 0
    var mSmile: CGFloat = 1
    var mFlat: CGFloat = 0
    /// The dot and its glow dimmed (error).
    var dim: CGFloat = 0
    /// The hands' offsets from where they rest (left, right).
    var hlx: CGFloat = 0
    var hly: CGFloat = 0
    var hrx: CGFloat = 0
    var hry: CGFloat = 0
    /// The dot circles the head (working).
    var orbit: CGFloat = 0

    // MARK: The page's tables

    static let base = HyperPose()
    static let listening = HyperPose(mSmile: 0)
    static let done = HyperPose(tilt: 4, dy: -1.5, happy: 1)
    static let error = HyperPose(dy: 3, eyeS: 0.62, ly: 2, worry: 1, mSmile: 0, mFlat: 1, dim: 1)
    /// Working, option A ("orbit"): looks up while the dot circles its head.
    static let working = HyperPose(
        tilt: -5, lx: 2.6, ly: -2.6, pitch: 0.35, browUp: 1, mSmile: 0, mFlat: 1, orbit: 1)
    /// The panel straight above, option B ("present"): looks up and lifts the right hand.
    static let presentAbove = HyperPose(tilt: -2, ly: -2.6, pitch: 0.9, browUp: 0.6, hrx: -4, hry: -40)
    /// The panel up and to the left: turns to it and lifts the left hand.
    static let presentUpLeft = HyperPose(
        tilt: -2, lx: -2.6, ly: -2, turn: -0.8, pitch: 0.55, browUp: 0.5, hlx: -5, hly: -37)

    // Not on the page, which shows only above and up-left: the panel level with Hyper, and below
    // it (Hyper at the top of a screen). Extrapolated from the two drawn poses: the head turns
    // fully and the hand lifts less as the panel goes down.
    static let presentLeft = HyperPose(
        tilt: -2, lx: -3, ly: 0, turn: -0.95, pitch: 0, browUp: 0.3, hlx: -7, hly: -28)
    static let presentBelow = HyperPose(ly: 2.4, pitch: -0.45, hlx: -2, hly: -12)

    // MARK: Composing

    /// The pose for a mode, with the panel open in a direction or closed (nil). Dictating shows
    /// the recording pill and never reacts to the panel. Waiting presents the panel. While
    /// working, done or in error, Hyper keeps its head turned towards an open panel; done also
    /// keeps the hand held up to it.
    static func make(_ mode: HyperMode, panel: HyperPanel?) -> HyperPose {
        switch mode {
        case .listening:
            return .listening
        case .still, .alive:
            return panel.map(present) ?? .base
        case .working, .done, .error:
            var pose: HyperPose = mode == .working ? .working : mode == .done ? .done : .error
            guard let panel else { return pose }
            let toward = present(panel)
            pose.turn = toward.turn
            pose.lx = toward.lx
            if mode == .done {
                pose.ly = toward.ly
                pose.pitch = toward.pitch
                (pose.hlx, pose.hly, pose.hrx, pose.hry) = (toward.hlx, toward.hly, toward.hrx, toward.hry)
            }
            return pose
        }
    }

    /// Presenting the panel in any direction: the page's poses for above and up-left, the same
    /// mirrored on the right, blended by the angle from straight up. Straight above (or no
    /// direction at all) is the page's above, with the right hand.
    static func present(_ panel: HyperPanel) -> HyperPose {
        if panel.dx < 0 { return present(HyperPanel(dx: -panel.dx, dy: panel.dy)).mirrored }
        guard panel.dx != 0 || panel.dy != 0 else { return .presentAbove }
        // 0 straight up, 45 up and to the side, 90 level, 180 straight below.
        let angle = atan2(panel.dx, panel.dy) * 180 / .pi
        let keys: [(CGFloat, HyperPose)] = [
            (0, .presentAbove), (45, presentUpLeft.mirrored), (90, presentLeft.mirrored),
            (180, presentBelow.mirrored),
        ]
        for (a, b) in zip(keys, keys.dropFirst()) where angle <= b.0 {
            return a.1.mix(b.1, (angle - a.0) / (b.0 - a.0))
        }
        return presentBelow.mirrored
    }

    /// Left and right swapped: the turn, the look, the lean and the hands.
    var mirrored: HyperPose {
        var m = self
        m.tilt = -tilt
        m.lx = -lx
        m.turn = -turn
        (m.hlx, m.hly, m.hrx, m.hry) = (-hrx, hry, -hlx, hly)
        return m
    }

    /// Each number eased from this pose towards another, `t` from 0 to 1.
    func mix(_ other: HyperPose, _ t: CGFloat) -> HyperPose {
        func l(_ k: KeyPath<HyperPose, CGFloat>) -> CGFloat { self[keyPath: k] + (other[keyPath: k] - self[keyPath: k]) * t }
        var m = HyperPose()
        for k in Self.fields { m[keyPath: k] = l(k) }
        return m
    }

    static var fields: [WritableKeyPath<HyperPose, CGFloat>] {
        [
            \.tilt, \.dy, \.stretch, \.eyeS, \.happy, \.lx, \.ly, \.turn, \.pitch, \.worry, \.browUp,
            \.mSmile, \.mFlat, \.dim, \.hlx, \.hly, \.hrx, \.hry, \.orbit,
        ]
    }
}
