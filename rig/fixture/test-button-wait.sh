#!/usr/bin/env bash
# #1221: the gesture helper stays until the system has taken each press and release of the mouse
# button. This compiles only the lines between the BUTTON-WAIT marks of Gesture.swift, with a made-up
# button and clock, so it posts nothing and runs on any Mac. Called by scripts/test-rig-guards.sh.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd -P)"
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
sed -n '/^\/\/ BUTTON-WAIT begin$/,/^\/\/ BUTTON-WAIT end$/p' "${1:-$here/Gesture.swift}" > "$scratch/main.swift"
[ -s "$scratch/main.swift" ] || { echo "no BUTTON-WAIT lines in the gesture helper" >&2; exit 1; }
cat >> "$scratch/main.swift" <<'SWIFT'
// The made-up system takes an event `late` ms after it was posted (nil: never). How long the helper
// stayed, in ms, and the status it would end with.
func stay(_ type: CGEventType, late: Double?) -> [Double] {
    var now = 0.0
    untaken = nil
    stayFor(type, reads: { down in (late.map { now >= $0 } ?? false) == (down == (type == .leftMouseDown)) },
            clock: { now }, pause: { now += 5 })
    return [now, Double(status())]
}
var bad = 0
func check(_ name: String, _ got: [Double], _ want: [Double]) { if got != want { print("wrong: \(name): \(got)"); bad += 1 } }
check("a release taken at once: no wait", stay(.leftMouseUp, late: 0), [0, 0])
check("a release taken 661 ms later is waited for", stay(.leftMouseUp, late: 661), [665, 0])
check("a press taken late is waited for too: a button not yet down is not let go", stay(.leftMouseDown, late: 300), [300, 0])
check("a release never taken: 2 s, then status 3", stay(.leftMouseUp, late: nil), [2000, 3])
check("a press never taken: 2 s, then status 3", stay(.leftMouseDown, late: nil), [2000, 3])
check("a move is not waited for", stay(.mouseMoved, late: nil), [0, 0])
untaken = nil
for type in [CGEventType.leftMouseDown, .leftMouseUp] {
    var now = 0.0
    stayFor(type, reads: { _ in type == .leftMouseUp }, clock: { now }, pause: { now += 5 })
}
check("a press never taken is not forgotten when the release reads well", [Double(status())], [3])
exit(bad == 0 ? 0 : 1)
SWIFT
sed -i.bak '1i\
import AppKit
' "$scratch/main.swift"
swiftc "$scratch/main.swift" -o "$scratch/wait"
"$scratch/wait"
