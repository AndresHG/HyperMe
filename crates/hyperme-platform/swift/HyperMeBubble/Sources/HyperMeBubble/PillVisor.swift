// «El visor» (#1435): how Hyper becomes the black pill and comes back. His visor grows into the
// capsule and his eyes become the bars beside the middle one. One number says how open the pill is,
// from 0 (Hyper) to 1 (the pill), and every part is drawn from it, so a change cut short goes on from
// that number. The times and sizes come from the motion drawn and agreed first in issue 1435.
import AppKit
import QuartzCore

/// Where Hyper's visor and eyes are for his pose, in points of his cell from its top-left corner, y
/// downwards. The slight skew and depth of a turned head are left out: under half a point.
struct VisorSpot: Equatable {
    static let size = CGSize(width: 35.2, height: 24)
    static let eyeWidth: CGFloat = 5.6
    /// The middle of the eyes' violet.
    static let iris: [CGFloat] = [0xad / 255.0, 0x96 / 255.0, 1]
    /// The visor's middle, and its lean in radians.
    var centre: CGPoint
    var tilt: CGFloat
    /// The left and right eyes from the visor's middle, before the lean, and their height.
    var eyes: [CGPoint]
    var eyeHeight: CGFloat

    /// From the pose's numbers, as `HyperLayer.apply` places them, 0.8 pt to a unit.
    init(_ p: HyperPose) {
        let k = cell / 120
        // Hyper leans on his feet, at (60, 102).
        let (x, up) = (p.turn * 5, 59 - p.pitch * 3 - 102)
        tilt = p.tilt * .pi / 180
        let (s, c) = (sin(tilt), cos(tilt))
        let (across, down) = (60 + x * c - up * s, 102 + x * s + up * c + p.dy)
        centre = CGPoint(x: across * k, y: down * k)
        eyes = [CGFloat(-9), 9].map { side in
            CGPoint(x: (side + p.turn * 2.5 + p.lx) * k, y: (p.ly - 1 - p.pitch * 1.2) * k)
        }
        eyeHeight = 11 * p.eyeS * k
    }
}

/// One change between two numbers from 0 to 1, on the design's duration and curve.
struct VisorChange {
    static let duration = Tokens.Motion.base
    var from: CGFloat
    var to: CGFloat

    /// The curve as points, by its own parameter: exact without solving it, and closest together
    /// where it moves fastest.
    private static let curve: [(time: CGFloat, done: CGFloat)] = (0...16).map { step in
        let e = Tokens.Motion.easing.map { CGFloat($0) }
        let t = CGFloat(step) / 16
        func at(_ a: CGFloat, _ b: CGFloat) -> CGFloat {
            let left = 1 - t
            let (first, second) = (3 * a * t * left * left, 3 * b * t * t * left)
            return first + second + t * t * t
        }
        return (at(e[0], e[2]), at(e[1], e[3]))
    }

    /// `move` over the change: its value at each number on the way.
    func animation(_ move: VisorMove) -> CAKeyframeAnimation {
        let animation = CAKeyframeAnimation(keyPath: move.keyPath)
        animation.values = Self.curve.map { move.value(from + (to - from) * $0.done) }
        animation.keyTimes = Self.curve.map { $0.time as NSNumber }
        animation.duration = Self.duration
        animation.isAdditive = move.additive
        // Between its end and its removal it still shows where it ended, for a change that starts then.
        animation.fillMode = .forwards
        return animation
    }
}

/// How one property of a layer follows the number. An additive one is what is added to the layer's
/// own value, which stays the finished pill's, so a level that comes meanwhile is not lost.
struct VisorMove {
    var layer: CALayer
    var keyPath: String
    var additive = false
    var value: (CGFloat) -> Any
}

/// The eyes' violet turning into the bars' white.
func eyeColour(_ open: CGFloat) -> CGColor {
    let mixed = VisorSpot.iris.map { $0 + (1 - $0) * open }
    return CGColor(srgbRed: mixed[0], green: mixed[1], blue: mixed[2], alpha: 1)
}

/// How far `x` is from `a` to `b`, 0 to 1.
func part(_ x: CGFloat, _ a: CGFloat, _ b: CGFloat) -> CGFloat { min(max((x - a) / (b - a), 0), 1) }

/// How much of Hyper shows while the pill is `open`: he is gone before it is all there.
func hyperShows(_ open: CGFloat) -> CGFloat { 1 - part(open, 0, 0.8) }
