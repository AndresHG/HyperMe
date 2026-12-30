#!/usr/bin/env bash
# #1364: the window list tool asks the window server twice, and a window that comes or goes between
# the two answers gets no place in the order. This compiles only the lines between the WINDOW-LIST
# marks of scripts/rig-windows.swift, with made-up windows, so it reads no screen and runs on any
# Mac. Called by scripts/test-rig-guards.sh.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd -P)"
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
{
  echo 'import CoreGraphics'
  echo 'import Foundation'
  sed -n '/^\/\/ WINDOW-LIST begin$/,/^\/\/ WINDOW-LIST end$/p' "${1:-$here/../../scripts/rig-windows.swift}"
} > "$scratch/main.swift"
grep -q '^func merged' "$scratch/main.swift" || { echo "no WINDOW-LIST lines in the window list tool" >&2; exit 1; }
cat >> "$scratch/main.swift" <<'SWIFT'
func window(_ number: Int, _ on: Bool) -> [String: Any] {
    var one: [String: Any] = [kCGWindowNumber as String: number]
    if on { one[kCGWindowIsOnscreen as String] = true } // the key is left out off screen
    return one
}
func told(_ ordered: [Int], _ all: [(Int, Bool)]) -> [String] {
    merged(ordered: ordered.map { window($0, true) }, all: all.map { window($0.0, $0.1) })
        .map { "\($0.0[kCGWindowNumber as String] as? Int ?? -1) \($0.1)" }
}
var bad = 0
func check(_ name: String, _ got: [String], _ want: [String]) {
    if got != want { print("wrong: \(name): \(got), not \(want)"); bad += 1 }
}
// As in run 52764586838, focus/held.tsv: Hyper 41, the fixture 9, the wallpaper 7, the backstop 2;
// 30 is off screen, and 51 is the pill.
check("the two agree: the ordered ones, then the others",
      told([41, 9, 7, 2], [(2, true), (30, false), (9, true), (41, true), (7, true)]), ["41 1", "9 1", "7 1", "2 1", "30 0"])
check("the pill came up between them: no order",
      told([41, 9, 7, 2], [(2, true), (51, true), (30, false), (9, true), (41, true), (7, true)]),
      ["41 1", "9 1", "7 1", "2 1", "51 ?", "30 0"])
check("a window hidden between them: no order",
      told([51, 41, 9], [(9, true), (51, false), (41, true)]), ["41 1", "9 1", "51 ?"])
check("a window closed between them: no order", told([51, 41, 9], [(9, true), (41, true)]), ["41 1", "9 1", "51 ?"])
exit(bad == 0 ? 0 : 1)
SWIFT
swiftc "$scratch/main.swift" -o "$scratch/list"
"$scratch/list"
