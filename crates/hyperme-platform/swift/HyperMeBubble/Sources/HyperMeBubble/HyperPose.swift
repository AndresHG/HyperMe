// Hyper's poses (spec 391, R-46 and R-51): each state is a set of numbers, taken from the page the
// owner decided from on 4 December 2026 (docs/ux/hyper-round-5.html, its `BASE`, `POSE`, `WORK`
// and `PANEL` tables and its section "For the builder"). HyperLayer eases its layers from one set
// to the next; these are pure values, so they are tested on their own.
//
// Units are the page's: points of the 120-unit drawing for offsets, degrees for `tilt`, and -1 to
// 1 for `turn` (left to right) and `pitch` (1 is looking up).
import CoreGraphics

/// Where the quick-sheet panel lies from Hyper, in screen terms: x to the right, y up (AppKit's).
/// Only the direction counts. The panel opens diagonally towards the screen's middle, beside
/// Hyper's head (owner, 4 December 2026): up and left from the bottom right corner, up and right
/// from the bottom left, down and left from the top right, down and right from the top left, and
/// straight up or down (leaning to the roomier side) from the middle of an edge.
struct HyperPanel: Equatable, Sendable {
    var dx: CGFloat
    var dy: CGFloat

    static let above = HyperPanel(dx: 0, dy: 1)
    static let upLeft = HyperPanel(dx: -1, dy: 1)
    static let upRight = HyperPanel(dx: 1, dy: 1)
    static let left = HyperPanel(dx: -1, dy: 0)
    static let right = HyperPanel(dx: 1, dy: 0)
    static let below = HyperPanel(dx: 0, dy: -1)
    static let downLeft = HyperPanel(dx: -1, dy: -1)
    static let downRight = HyperPanel(dx: 1, dy: -1)
}

/// The hand Hyper presents the panel with.
enum HyperHand: Sendable {
    case left
    case right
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

    // Not on the page, which draws only above and up-left; mine, not yet seen by the owner. The
    // panel level with Hyper: the head turns fully and the hand reaches out sideways. Down and to
    // the left (Hyper near the top right corner): looks down towards it and presents it with the
    // left hand, lowered and held out towards it. Straight below: looks down, the right hand held
    // out below (as above uses the right hand).
    static let presentLeft = HyperPose(
        tilt: -2, lx: -3, ly: 0, turn: -0.95, pitch: 0, browUp: 0.3, hlx: -9, hly: -14)
    static let presentDownLeft = HyperPose(
        tilt: -2, lx: -2.4, ly: 2.2, turn: -0.75, pitch: -0.5, browUp: 0.2, hlx: -6, hly: 8)
    static let presentBelow = HyperPose(tilt: 2, ly: 2.6, pitch: -0.6, hrx: 3, hry: 9)

    // MARK: Composing

    /// The pose for a mode, with the panel open in a direction (presented with `hand`, or the hand
    /// on its side) or closed (nil). Dictating shows the recording pill and never reacts to the
    /// panel. Waiting presents the panel. While working, done or in error, Hyper keeps its head
    /// turned towards an open panel; done also keeps the hand held out to it.
    static func make(_ mode: HyperMode, panel: HyperPanel?, hand: HyperHand? = nil) -> HyperPose {
        switch mode {
        case .listening:
            return .listening
        case .still, .alive:
            return panel.map { present($0, hand: hand) } ?? .base
        case .working, .done, .error:
            var pose: HyperPose = mode == .working ? .working : mode == .done ? .done : .error
            guard let panel else { return pose }
            let toward = present(panel, hand: hand)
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

    /// A panel this close to straight up or down (|dx| at most this share of |dy|, about 11
    /// degrees) counts as straight up or down: Hyper keeps the hand it was presenting with,
    /// so a panel nudged across the middle does not swap hands back and forth.
    static let verticalBand: CGFloat = 0.2

    /// The hand to present a panel with: the one on its side, or within the vertical band the one
    /// already raised (`previous`), the right one if none.
    static func hand(for panel: HyperPanel, keeping previous: HyperHand?) -> HyperHand {
        if abs(panel.dx) <= verticalBand * abs(panel.dy) { return previous ?? .right }
        return panel.dx < 0 ? .left : .right
    }

    /// Presenting the panel in any direction: the page's poses for above and up-left, the level
    /// and downward ones above, the same mirrored for the other hand, blended by the angle from
    /// straight up. Within the vertical band the pose is straight up or down for the hand given.
    static func present(_ panel: HyperPanel, hand: HyperHand? = nil) -> HyperPose {
        let side = hand ?? Self.hand(for: panel, keeping: nil)
        if side == .left { return present(HyperPanel(dx: -panel.dx, dy: panel.dy), hand: .right).mirrored }
        guard panel.dx != 0 || panel.dy != 0 else { return .presentAbove }
        if abs(panel.dx) <= verticalBand * abs(panel.dy) { return panel.dy > 0 ? .presentAbove : .presentBelow }
        // 0 straight up, 45 up and to the side, 90 level, 135 down and to the side, 180 below; the
        // band's edges count as 0 and 180, so the pose is continuous across them.
        let band = atan(verticalBand) * 180 / .pi
        var angle = atan2(panel.dx, panel.dy) * 180 / .pi
        if angle < 45 { angle = (angle - band) / (45 - band) * 45 }
        if angle > 135 { angle = 135 + (angle - 135) / (45 - band) * 45 }
        let keys: [(CGFloat, HyperPose)] = [
            (0, .presentAbove), (45, presentUpLeft.mirrored), (90, presentLeft.mirrored),
            (135, presentDownLeft.mirrored), (180, .presentBelow),
        ]
        for (a, b) in zip(keys, keys.dropFirst()) where angle <= b.0 {
            return a.1.mix(b.1, (angle - a.0) / (b.0 - a.0))
        }
        return .presentBelow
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
