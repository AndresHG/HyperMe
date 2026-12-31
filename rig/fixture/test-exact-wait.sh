#!/usr/bin/env bash
# #1364: the frame sampler (`rig-windows frames`) wakes at its tick although macOS fires a timer late.
# This compiles only the lines between the EXACT-WAIT marks of scripts/rig-windows.swift, with a
# made-up clock and a made-up timer that is late by up to four times the wait, so it reads no screen
# and waits for nothing. That a real Mac's timer is no later than that is not shown here: the live
# job's samples show it. Called by scripts/test-rig-guards.sh.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd -P)"
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
sed -n '/^\/\/ EXACT-WAIT begin$/,/^\/\/ EXACT-WAIT end$/p' "${1:-$here/../../scripts/rig-windows.swift}" > "$scratch/main.swift"
for name in waitUntil tickAfter; do
  grep -q "^func $name(" "$scratch/main.swift" || { echo "no $name() between the EXACT-WAIT marks" >&2; exit 1; }
done
# The sampler itself waits so: its loop calls both, and nothing in the tool sleeps by usleep.
tool=${1:-$here/../../scripts/rig-windows.swift}
sed -n '/^func frames(/,/^}$/p' "$tool" > "$scratch/frames"
for call in 'waitUntil(next,' 'next = tickAfter(next,'; do
  grep -qF "$call" "$scratch/frames" || { echo "frames() does not call $call" >&2; exit 1; }
done
if grep -q usleep <<< "$(sed 's,//.*,,' "$tool")"; then echo "a usleep in $tool" >&2; exit 1; fi
cat >> "$scratch/main.swift" <<'SWIFT'
var bad = 0
func check(_ name: String, _ good: Bool, _ got: Any) {
    if !good { print("wrong: \(name): \(got)"); bad += 1 }
}
let tick: UInt64 = 16_666_666 // from 0: one tick of 60 a second
/// Waits for the tick with a timer late by `late` times what it was asked for.
func waited(late: UInt64) -> (at: UInt64, sleeps: Int, spun: UInt64) {
    var now: UInt64 = 0, sleeps = 0, slept: UInt64 = 0
    waitUntil(tick, now: { now += 100; return now }, sleep: { asked in // a look at the clock takes 0.1 µs
        sleeps += 1
        slept += asked * (1 + late)
        now += asked * (1 + late)
    })
    return (now, sleeps, now - slept)
}
for late in [0, 1, 4] as [UInt64] {
    let w = waited(late: late)
    check("a timer late \(late) times the wait: awake at the tick, within 0.01 ms", w.at >= tick && w.at < tick + 10_000, w)
    check("a timer late \(late) times the wait: under 0.3 ms of spinning", w.spun < 300_000, w)
    check("a timer late \(late) times the wait: 25 sleeps at most", w.sleeps <= 25, w)
}
check("the next tick, on time", tickAfter(100, period: 10, now: 103) == 110, tickAfter(100, period: 10, now: 103))
check("a late sample skips the ticks it missed and keeps the phase",
      tickAfter(100, period: 10, now: 137) == 140, tickAfter(100, period: 10, now: 137))
check("at a tick, the one after it: never two samples at one", tickAfter(100, period: 10, now: 120) == 130, tickAfter(100, period: 10, now: 120))
if bad > 0 { exit(1) }
SWIFT
sed -i '' '1i\
import Foundation
' "$scratch/main.swift"
swiftc "$scratch/main.swift" -o "$scratch/wait"
"$scratch/wait"
