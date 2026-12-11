// Spec 391, AC-20: Hyper rendered offscreen in each state, against reference images with a
// tolerance (R-46, R-51). The render, the comparison and the reference files are shared with the
// bubble's renders (OffscreenRender.swift). Looks under test are shapes, gradients, masks and
// shadows only, which CARenderer draws. Each render compared prints one line (spec 671, AC-24; see
// BubbleRenderTests). The references are made on the CI runner by the "Approve images" workflow,
// which runs, after a deliberate change of look:
//   HYPER_RECORD=1 swift test --filter RenderTests
// To also write every render, at both sizes on both backdrops, as PNG files for a person to look
// at (a folder outside the repository):
//   HYPER_RENDER_OUT=/some/folder swift test --filter HyperRenderTests
import AppKit
import QuartzCore
import XCTest

@testable import HyperMeBubble

@MainActor
final class HyperRenderTests: XCTestCase {
    /// One state to render: how to put Hyper in it.
    private struct Case {
        let name: String
        let reduceMotion: Bool
        /// A Reduce motion case settles in the same still pose as this one: it is compared with
        /// that case's reference rather than keeping an identical copy.
        var sameAs: String? = nil
        let setUp: (HyperLayer) -> Void
    }

    private static let cases: [Case] = [
        Case(name: "rest", reduceMotion: false) { $0.setMode(.still, animated: false) },
        Case(name: "working", reduceMotion: false) { $0.setMode(.working, animated: false) },
        Case(name: "done", reduceMotion: false) { $0.setMode(.done, animated: false) },
        Case(name: "error", reduceMotion: false) { $0.setMode(.error, animated: false) },
        Case(name: "panel-upleft", reduceMotion: false) {
            $0.setMode(.alive, animated: false)
            $0.setPanel(.upLeft, animated: false)
        },
        Case(name: "panel-above", reduceMotion: false) {
            $0.setMode(.alive, animated: false)
            $0.setPanel(.above, animated: false)
        },
        Case(name: "panel-upright", reduceMotion: false) {
            $0.setMode(.alive, animated: false)
            $0.setPanel(.upRight, animated: false)
        },
        // Down and to the side, and straight down (owner, 4 December 2026, where the panel opens).
        Case(name: "panel-downleft", reduceMotion: false) {
            $0.setMode(.alive, animated: false)
            $0.setPanel(.downLeft, animated: false)
        },
        Case(name: "panel-downright", reduceMotion: false) {
            $0.setMode(.alive, animated: false)
            $0.setPanel(.downRight, animated: false)
        },
        Case(name: "panel-below", reduceMotion: false) {
            $0.setMode(.alive, animated: false)
            $0.setPanel(.below, animated: false)
        },
        Case(name: "dictating", reduceMotion: false) {
            $0.setMode(.listening, animated: false)
            $0.setLevel(0.6)
        },
        // Hands-free (the Locked status): the web pill's ✕ and ✓ at the ends, the bars between.
        Case(name: "hands-free", reduceMotion: false) {
            $0.setMode(.listening, animated: false)
            $0.setHandsFree(true, animated: false)
            $0.setLevel(0.6)
        },
        // Each button under the pointer: its circle lighter, the ✕'s symbol white.
        Case(name: "hands-free-hover-cancel", reduceMotion: false) {
            $0.setMode(.listening, animated: false)
            $0.setHandsFree(true, animated: false)
            $0.setLevel(0.6)
            $0.setHovered(.cancel)
        },
        Case(name: "hands-free-hover-finish", reduceMotion: false) {
            $0.setMode(.listening, animated: false)
            $0.setHandsFree(true, animated: false)
            $0.setLevel(0.6)
            $0.setHovered(.finish)
        },
        // Something waits (D-16): the amber mark by the head with each kind's icon, at rest; while
        // working, the dot held where its orbit crosses the mark (x 89, the near half of the
        // ellipse), so the render shows it passing behind the mark (1b A, a default).
        Case(name: "waiting-task", reduceMotion: false) {
            $0.setMode(.still, animated: false)
            $0.setWaitingMark(.task)
        },
        Case(name: "waiting-meeting", reduceMotion: false) {
            $0.setMode(.still, animated: false)
            $0.setWaitingMark(.meeting)
        },
        Case(name: "waiting-connector", reduceMotion: false) {
            $0.setMode(.still, animated: false)
            $0.setWaitingMark(.connector)
        },
        Case(name: "waiting-other", reduceMotion: false) {
            $0.setMode(.still, animated: false)
            $0.setWaitingMark(.other)
        },
        Case(name: "waiting-working", reduceMotion: false) {
            $0.setMode(.working, animated: false)
            $0.setWaitingMark(.meeting)
            CATransaction.begin()
            CATransaction.setDisableActions(true)
            let c = HyperEffect.orbitCentre, r = HyperEffect.orbitRadius
            let cos = (89 - c.x) / r.width
            $0.dotGroup.position = CGPoint(x: 89, y: c.y + (1 - cos * cos).squareRoot() * r.height)
            CATransaction.commit()
        },
        // The sheet open up and to the right: the presenting hand is raised on the mark's side.
        Case(name: "waiting-panel-upright", reduceMotion: false) {
            $0.setMode(.alive, animated: false)
            $0.setPanel(.upRight, animated: false)
            $0.setWaitingMark(.meeting)
        },
        // The sheet open straight above: the lifted right hand comes nearest the mark; the held
        // pose clears it by 4.5 units (its flourish may pass behind the disc for a moment).
        Case(name: "waiting-panel-above", reduceMotion: false) {
            $0.setMode(.alive, animated: false)
            $0.setPanel(.above, animated: false)
            $0.setWaitingMark(.meeting)
        },
        // Working with the dot visible beside the mark, on the near side of its orbit.
        Case(name: "waiting-working-beside", reduceMotion: false) {
            $0.setMode(.working, animated: false)
            $0.setWaitingMark(.meeting)
            CATransaction.begin()
            CATransaction.setDisableActions(true)
            let c = HyperEffect.orbitCentre, r = HyperEffect.orbitRadius
            $0.dotGroup.position = CGPoint(x: c.x + r.width * 0.5, y: c.y + r.height * 0.75.squareRoot())
            CATransaction.commit()
        },
        // Done with the mark: the spark mirrored on the left of the head.
        Case(name: "waiting-done", reduceMotion: false) {
            $0.setMode(.still, animated: false)
            $0.setWaitingMark(.task)
            $0.setMode(.done, animated: true)
            $0.spark.opacity = 1
        },
        // Reduce motion: the mark fades in and settles exactly as the still one.
        Case(name: "reduce-waiting", reduceMotion: true, sameAs: "waiting-meeting") {
            $0.setMode(.still, animated: true)
            $0.setWaitingMark(.meeting)
            $0.playWaitingMoment()
        },
        // Reduce motion: the same states arrive by a fade and hold still poses.
        Case(name: "reduce-working", reduceMotion: true, sameAs: "working") { $0.setMode(.working, animated: true) },
        Case(name: "reduce-done", reduceMotion: true, sameAs: "done") { $0.setMode(.done, animated: true) },
        Case(name: "reduce-panel-upleft", reduceMotion: true, sameAs: "panel-upleft") {
            $0.setMode(.alive, animated: true)
            $0.setPanel(.upLeft, animated: true)
        },
    ]

    /// Renders Hyper at `size` points in a state over a backdrop, with every animation removed
    /// first, so the image is the pose the state settles in.
    private func render(_ c: Case, size: CGFloat, on backdrop: Backdrop) throws -> CGImage {
        let hyper = HyperLayer(size: size)
        hyper.reduceMotion = { c.reduceMotion }
        hyper.frame = CGRect(x: 0, y: 0, width: size, height: size)
        c.setUp(hyper)
        hyper.allSublayers().forEach { $0.removeAllAnimations() }
        hyper.setContentsScale(OffscreenRender.scale)
        return try OffscreenRender.render(hyper, size: size, on: backdrop)
    }

    private func difference(_ a: CGImage, _ b: CGImage) -> Double { OffscreenRender.difference(a, b) }

    private static let pixelTolerance = OffscreenRender.pixelTolerance

    /// AC-20, R-46, R-51: each state at 72 and 96 pt on a light and a dark desktop matches its
    /// reference image within the tolerance. The largest difference seen is printed, so CI's log
    /// shows how close its GPU comes.
    func testEachStateMatchesItsReference() throws {
        let record = OffscreenRender.record
        var worst = (0.0, "")
        defer { print("Hyper renders: largest difference \(worst.0 * 100)% of pixels (\(worst.1))") }
        for c in Self.cases {
            for size in [CGFloat(72), 96] {
                for backdrop in Backdrop.allCases {
                    let name = "hyper-\(c.name)-\(Int(size))-\(backdrop.rawValue).png"
                    let image = try render(c, size: size, on: backdrop)
                    try OffscreenRender.writeOut(image, name)
                    let referenceName = "hyper-\(c.sameAs ?? c.name)-\(Int(size))-\(backdrop.rawValue).png"
                    if record {
                        if c.sameAs == nil { try OffscreenRender.write(image, reference: referenceName) }
                        continue
                    }
                    let reference = try OffscreenRender.reference(referenceName)
                    let off = difference(image, reference)
                    OffscreenRender.compared(name, with: referenceName, difference: off)
                    if off > worst.0 { worst = (off, name) }
                    XCTAssertLessThanOrEqual(
                        off, Self.pixelTolerance, "\(name) against \(referenceName): \(off * 100)% of pixels differ")
                }
            }
        }
    }

    /// AC-20: the comparison catches a real change of look (here, the error pose against rest).
    func testTheComparisonSeesADifferentPose() throws {
        let rest = try render(Self.cases[0], size: 96, on: .dark)
        let error = try render(Self.cases[3], size: 96, on: .dark)
        XCTAssertGreaterThan(difference(rest, error), Self.pixelTolerance)
        XCTAssertEqual(difference(rest, try render(Self.cases[0], size: 96, on: .dark)), 0)
    }

    /// AC-20, review of PR 469: changes that differ only in the face, as small as a smile swapped
    /// for a flat mouth or the catchlight-sized eyes closing a little, exceed the tolerance at
    /// the smaller size on both backdrops, by a clear margin.
    func testFaceChangesAreSeen() throws {
        let flatMouth = Case(name: "flat-mouth", reduceMotion: false) {
            $0.setMode(.still, animated: false)
            $0.smile.opacity = 0
            $0.flatMouth.opacity = 1
        }
        let narrowEyes = Case(name: "narrow-eyes", reduceMotion: false) {
            $0.setMode(.still, animated: false)
            $0.eyes.transform = CATransform3DMakeScale(1, 0.8, 1)
        }
        for backdrop in Backdrop.allCases {
            let rest = try render(Self.cases[0], size: 72, on: backdrop)
            for change in [flatMouth, narrowEyes] {
                let off = difference(rest, try render(change, size: 72, on: backdrop))
                print("Hyper renders: \(change.name) on \(backdrop) differs in \(off * 100)% of pixels")
                XCTAssertGreaterThan(off, Self.pixelTolerance * 2.5, "\(change.name) on \(backdrop)")
            }
        }
    }
}
