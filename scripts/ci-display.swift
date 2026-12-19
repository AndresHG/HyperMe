// Is any display awake on this Mac (issue 1111)? AppKit runs no window animation, and calls no
// animation's completion, while every display sleeps, so the bubble's glide test cannot pass then.
// Exits 0 when at least one display is active, 10 when none is, 11 when it cannot tell (codes
// the toolchain never uses, so a compile error reads as "cannot tell").
//
//   swift scripts/ci-display.swift
import CoreGraphics

var count: UInt32 = 0
guard CGGetActiveDisplayList(0, nil, &count) == .success else {
    print("the active displays could not be listed")
    exit(11)
}
print("\(count) active display(s)")
exit(count > 0 ? 0 : 10)
