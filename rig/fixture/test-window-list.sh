#!/usr/bin/env bash
# #1364: the window list tool asks the window server twice, and a window that comes or goes between
# the two answers gets no place in the order. This compiles only the lines between the WINDOW-LIST
# marks of scripts/rig-windows.swift, with a made-up window server in place of the real one, so it
# reads no screen and runs on any Mac. Called by scripts/test-rig-guards.sh.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd -P)"
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
{
  echo 'import CoreGraphics'
  echo 'import Foundation'
  sed -n '/^\/\/ WINDOW-LIST begin$/,/^\/\/ WINDOW-LIST end$/p' "${1:-$here/../../scripts/rig-windows.swift}" \
    | sed 's/CGWindowListCopyWindowInfo/madeUpWindows/g'
} > "$scratch/main.swift"
for name in merged list; do
  grep -q "^func $name(" "$scratch/main.swift" || { echo "no $name() between the WINDOW-LIST marks" >&2; exit 1; }
done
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
if bad > 0 { exit(1) }
// list() itself, as `rig-windows list` runs it: the pill came up between its two calls.
func madeUpWindows(_ option: CGWindowListOption, _ relative: CGWindowID) -> CFArray? {
    (option.contains(.optionOnScreenOnly) ? [window(41, true), window(9, true)]
        : [window(9, true), window(51, true), window(30, false), window(41, true)]) as CFArray
}
list()
SWIFT
swiftc "$scratch/main.swift" -o "$scratch/list"
got=$("$scratch/list") || { echo "$got"; exit 1; }
got=$(cut -f1,5 <<< "$got" | tr '\t\n' ' ,')
[ "$got" = "41 1,9 1,51 ?,30 0," ] || { echo "wrong: list printed $got"; exit 1; }
