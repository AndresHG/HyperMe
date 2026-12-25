// Spec 1049, 5.1 (#1243): how the quick panel opens and closes. The controller runs these on the
// panel's content; its window's frame never changes for them.
import AppKit

/// It opens in a 180 ms spring from scale 0.94, from the corner nearest Hyper, with a fade that ends
/// at 120 ms; it closes in 140 ms, ease-in, to 0.96 with a fade. With Reduce motion each is a
/// 100 ms fade.
enum QuickPanelShow {
    static let open = Tokens.Motion.base
    static let openFade = Tokens.Motion.fast
    static let openScale: CGFloat = 0.94
    /// The least opacity an opening, and a hop on its new side, starts at. From 0, with no shadow, the
    /// hosted Mac often drew nothing until the motion was over: most openings after the first,
    /// whatever the fade's length, and 10 of 16 hops with Reduce motion, though none of 16 full hops.
    /// From 0.01, or with the shadow, it drew the three openings recorded of each (runs 51619744711,
    /// 51622268676 and 51628691030, #1243). Why is not known.
    static let openOpacity: CGFloat = 0.01
    /// No token for this one: spec 1049, 5.1.
    static let close: TimeInterval = 0.14
    static let closeScale: CGFloat = 0.96
    static let reduced = QuickPanelMotion.reducedFade
    /// The key of either motion on the panel's content.
    static let key = "quickPanel.show"
    /// `hm_panel_close`'s cause when something else shows in the panel's place (R-14b, R-11): it
    /// goes at once. Any other cause fades.
    static let replaced: UInt8 = 1

    typealias Look = (opacity: CGFloat, scale: CGFloat)

    /// The place the panel scales from, in its own coordinates: the corner nearest Hyper; straight
    /// above or below, the place on that edge over Hyper's middle (the panel's own middle without
    /// Hyper).
    static func corner(side: UInt8, panel: NSRect, hyper: NSRect?) -> NSPoint {
        let x: CGFloat
        switch side {
        case 1, 4: x = panel.width
        case 3, 6: x = 0
        default: x = min(max((hyper?.midX ?? panel.midX) - panel.minX, 0), panel.width)
        }
        return NSPoint(x: x, y: side <= 3 ? 0 : panel.height)
    }

    /// A scale that leaves `corner` where it is, for a layer of `size` with `anchor` as its anchor
    /// point (AppKit sets a view's; the scale is made about it).
    static func scaled(_ scale: CGFloat, about corner: NSPoint, in size: CGSize, anchor: CGPoint) -> CATransform3D {
        let x = (corner.x - anchor.x * size.width) * (1 - scale)
        let y = (corner.y - anchor.y * size.height) * (1 - scale)
        return CATransform3DConcat(
            CATransform3DMakeScale(scale, scale, 1), CATransform3DMakeTranslation(x, y, 0))
    }

    /// The motion for a layer whose anchor point is `anchor`; `from` is the opacity and the scale
    /// it starts at when it takes over from the other motion, still running.
    static func motion(
        closing: Bool, reduced: Bool, corner: NSPoint, size: CGSize, anchor: CGPoint,
        from: Look? = nil
    ) -> CAAnimationGroup {
        let time = reduced ? Self.reduced : (closing ? close : open)
        let fade = CABasicAnimation(keyPath: "opacity")
        fade.fromValue = closing ? from?.opacity ?? 1 : max(from?.opacity ?? 0, openOpacity)
        fade.toValue = closing ? 0 : 1
        fade.duration = closing || reduced ? time : openFade
        fade.fillMode = .both
        var parts: [CAAnimation] = [fade]
        if !reduced {
            let start = from?.scale ?? (closing ? 1 : openScale)
            let grow = CAKeyframeAnimation(keyPath: "transform")
            let scales = closing
                ? [start, closeScale] : QuickPanelHop.springValues { start + (1 - start) * $0 }
            grow.values = scales.map {
                NSValue(caTransform3D: scaled($0, about: corner, in: size, anchor: anchor))
            }
            grow.duration = time
            parts.append(grow)
        }
        let group = CAAnimationGroup()
        group.animations = parts
        group.duration = time
        // The opening's curve is its spring's values and its fade's own.
        if closing { group.timingFunction = CAMediaTimingFunction(name: .easeIn) } else { fade.timingFunction = QuickPanelMotion.easing }
        group.fillMode = .both
        group.isRemovedOnCompletion = false
        return group
    }
}
