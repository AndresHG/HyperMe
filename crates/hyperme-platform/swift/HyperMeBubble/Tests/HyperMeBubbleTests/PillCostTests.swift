// #1659: where the processor goes while a dictation listens. Each part of a level's way is run 30
// times a second for 20 s, with the made-up voice of the gate, in windows far off every screen. A
// measure and not a check: it runs only with HYPER_PILL_COST=1, on a quiet Mac, and prints one line a
// part. It uses nothing newer than spec 1364, so it also runs on the build before a change.
import AppKit
import XCTest

@testable import HyperMeBubble

@MainActor
final class PillCostTests: XCTestCase {
    func testWhereALevelGoes() throws {
        try XCTSkipUnless(ProcessInfo.processInfo.environment["HYPER_PILL_COST"] == "1", "a measure, by hand")
        let held = NSRect(x: -12, y: 32, width: 120, height: 32)
        func listening(_ look: DictationLook) -> BubbleController {
            _ = NSApplication.shared
            let controller = kept(BubbleController(look: look, emit: { _ in }))
            controller.apply(.place(x: -20_000, y: -20_000, glideMs: 0))
            controller.apply(.show(true))
            controller.apply(.activity(.listening, pill: held))
            return controller
        }
        let (black, glass) = (listening(.black), listening(.glass))
        let pill = try XCTUnwrap(black.pill).view.look
        let parts: [(String, @MainActor (Float) -> Void)] = [
            ("the timer alone", { _ in }),
            ("the glass pill's bars", { glass.view.hyper.setLevel(CGFloat($0)) }),
            ("the glass pill, whole way", { glass.apply(.level($0)) }),
            ("the black pill's bars", { pill.setLevel(CGFloat($0)) }),
            ("the black pill, whole way", { black.apply(.level($0)) }),
        ]
        for round in 1...2 {
            for (name, level) in parts {
                RunLoop.main.run(until: Date(timeIntervalSinceNow: 1))
                var clock = 0.0
                let timer = Timer(timeInterval: 1.0 / 30, repeats: true) { _ in
                    MainActor.assumeIsolated {
                        clock += 1.0 / 30
                        level(Float(HyperLayer.madeUpLevel(at: clock)))
                    }
                }
                RunLoop.main.add(timer, forMode: .common)
                let before = clock_gettime_nsec_np(CLOCK_PROCESS_CPUTIME_ID)
                RunLoop.main.run(until: Date(timeIntervalSinceNow: 20))
                let used = Double(clock_gettime_nsec_np(CLOCK_PROCESS_CPUTIME_ID) - before) / 1e9
                timer.invalidate()
                print(String(format: "pill-cost: round %d, %@: %.3f%% of a core", round, name, used / 20 * 100))
            }
        }
    }
}
