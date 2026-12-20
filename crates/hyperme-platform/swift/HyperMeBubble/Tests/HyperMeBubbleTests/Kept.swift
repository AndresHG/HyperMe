// #1137: every test controller is kept until the test run ends. xctest crashed once (signal 11)
// on a background thread, in AppKit's window coordinator (`_sendCompletedTransactions`) releasing
// an object that was already freed. The likely cause, inferred from that crash report and not
// reproduced: a test let go of a controller whose panel had just been ordered in, out or moved, and
// the panel was freed while the window server's transaction for it was still finishing. The app
// keeps its bubble and quick panel for its whole life, so it never frees them like that.
// The crash report's main thread was inside the glide test's own wait, with that test's
// controller alive: the freed object, if it was ours, came from an earlier test's panel. Keeping
// every controller is the part that bears on it; the glide test's wait in its `defer` only keeps
// its glide from running into the next test.
import AppKit

@MainActor
private var keptUntilTheRunEnds: [AnyObject] = []

/// Keeps `object` (a controller that owns windows) alive until the test process ends.
@MainActor
func kept<T: AnyObject>(_ object: T) -> T {
    keptUntilTheRunEnds.append(object)
    return object
}
