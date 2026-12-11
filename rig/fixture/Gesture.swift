// Spec 671, slice 8a (design 9): the helper that posts the live job's gestures. It posts mouse
// and key events at the HID level, as a person's hand would, so they reach whatever is at that
// place or has the focus. That is why it refuses to run anywhere but a GitHub-hosted macOS
// runner (AC-27), with the checks of rig/probe/guard.sh, before it reads its arguments.
//
//   gesture move <x> <y>       the pointer to a point (global, top-left origin)
//   gesture click <x> <y>      the pointer there, then one left click
//   gesture key escape hid|session   one press of Escape, at that level
//
//   swiftc -O rig/fixture/Gesture.swift -o gesture
//
// It is not part of any product.

import AppKit

let env = ProcessInfo.processInfo.environment
guard env["GITHUB_ACTIONS"] == "true", env["RUNNER_ENVIRONMENT"] == "github-hosted",
      NSUserName() == "runner", env["ImageOS"]?.hasPrefix("macos") == true else {
    FileHandle.standardError.write("REFUSED: the gesture helper runs only on a GitHub-hosted macOS runner; it posts input and starts nothing here\n".data(using: .utf8)!)
    exit(2)
}

func usage() -> Never {
    FileHandle.standardError.write("usage: gesture move X Y | click X Y | key escape hid|session\n".data(using: .utf8)!)
    exit(64)
}

let args = Array(CommandLine.arguments.dropFirst())
let source = CGEventSource(stateID: .hidSystemState)

func point() -> CGPoint {
    guard args.count == 3, let x = Double(args[1]), let y = Double(args[2]) else { usage() }
    return CGPoint(x: x, y: y)
}

// Every event carries no modifier: a source made from the HID system state lends an event the
// combined modifier flags, and on a runner those can still hold Command after the app's own
// posted ⌘V (issue 960: the Escape arrived as ⌘Esc, which no card takes). A person's bare key or
// click has none.
func post(_ event: CGEvent?) {
    event?.flags = []
    event?.post(tap: .cghidEventTap)
    usleep(60_000)
}

switch args.first {
case "move":
    post(CGEvent(mouseEventSource: source, mouseType: .mouseMoved, mouseCursorPosition: point(), mouseButton: .left))
case "click":
    let at = point()
    post(CGEvent(mouseEventSource: source, mouseType: .mouseMoved, mouseCursorPosition: at, mouseButton: .left))
    usleep(300_000)
    post(CGEvent(mouseEventSource: source, mouseType: .leftMouseDown, mouseCursorPosition: at, mouseButton: .left))
    post(CGEvent(mouseEventSource: source, mouseType: .leftMouseUp, mouseCursorPosition: at, mouseButton: .left))
case "key":
    // `hid` posts where a keyboard's keys enter; `session` where the login session's do (after
    // the HID level's taps).
    guard args.count == 3, args[1] == "escape", ["hid", "session"].contains(args[2]) else { usage() }
    let at: CGEventTapLocation = args[2] == "hid" ? .cghidEventTap : .cgSessionEventTap
    for down in [true, false] {
        guard let event = CGEvent(keyboardEventSource: source, virtualKey: 53, keyDown: down) else {
            FileHandle.standardError.write("gesture: the Escape event could not be made\n".data(using: .utf8)!)
            exit(1)
        }
        event.flags = []
        event.post(tap: at)
        usleep(60_000)
    }
default:
    usage()
}
