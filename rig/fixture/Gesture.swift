// Spec 671, slice 8a (design 9): the helper that posts the live job's gestures. It posts mouse
// and key events at the HID level, as a person's hand would, so they reach whatever is at that
// place or has the focus. That is why it refuses to run anywhere but a GitHub-hosted macOS
// runner (AC-27), with the checks of rig/probe/guard.sh, before it reads its arguments.
//
//   gesture move <x> <y>       the pointer to a point (global, top-left origin)
//   gesture click <x> <y>      the pointer there, then one left click
//   gesture doubleclick <x> <y>
//                              the pointer there, then two left clicks as a double-click: the
//                              second press and release carry click state 2 (spec 1049 AC-7)
//   gesture twice <x> <y> <ms> the pointer there, then two left clicks whose presses are that long
//                              apart, each a click of its own (spec 1364 AC-5: a second click on a
//                              button that is gone); prints the milliseconds between the two
//   gesture key escape|down|left|return|shift_return|cmd_z|cmd_a|cmd_return|a|2|6|tab|cmd_2|cmd_4|cmd_k|option_space|option_space_held|shift_option_space|space hid|session
//                              one press of that key, with its modifier when it has one, at that
//                              level (spec 1049 slice 3: the panel's keys as a hand types them;
//                              slice 4: ⌘↵, paste again; slice 5: Tab, ⌘2 and ⌘4 in the ask box,
//                              and ⌥Space, the quick panel's own shortcut; ← and ⌘A, the caret
//                              and the whole text in the ask box)
//   gesture type <text> hid|session
//                              that text typed one character at a time, each a key press and
//                              release carrying the character, as a keyboard's keys do (spec 1049
//                              AC-10: the ask box's text typed as a hand types it, run 50668125428);
//                              a line break is ↵, the character after it posted at once (#1176)
//   gesture dock <pid>         one left click on that app's tile in the Dock (#1028), found
//                              through the Dock's accessibility; prints the point clicked
//   gesture minimise <pid>     one left click on the minimise button of that app's one window
//                              that has one (Home: the bubble and the pill have none)
//   gesture close <pid>        one left click on the close button of that same window (#1193: the
//                              idle check opens Home at start and closes it, as a person does)
//   gesture title <pid>        one left click in the middle of the title strip of that window
//   gesture frame <pid>        no input: prints that window's frame and the main display's bounds,
//                              `x y width height` each, global top-left points (#1061)
//   gesture switch             one ⌘Tab, as a hand presses it: back to the app used before
//   gesture drag <x1> <y1> <x2> <y2> <seconds>
//                              a press at the first point, the pointer dragged in a straight line
//                              to the second over that long (events paced for 120 a second, as
//                              the slice 0 spike did), and the release there (spec 1049 AC-6);
//                              prints the events posted and the rate the runner reached
//   gesture cursor <out.png>   no input: the cursor the system shows now, whichever app set it, as
//                              `arrow` or `other`, with its size and hot spot; its image to
//                              <out.png> (spec 1049 5.3: whether the resize cursor shows over the
//                              quick panel's grip while another app is in front). Evidence only
//   gesture hold fn|right_option <ms> hid|session [<times>]
//                              that modifier key pressed and, that long after, let go, as the
//                              two flags-changed events a keyboard sends; the right Option key
//                              carries its device bit, as HyperMe's hotkey reads it (spec 1037,
//                              R-9: the dictation key and the command key). With <times>, that
//                              often, 170 ms apart: twice for 80 ms is hands-free. To hold it
//                              during a drag, run it beside `gesture drag` (spec 1364 AC-9)
//   gesture cut <ms> <after>   Fn held that long at the HID level, and Escape pressed <after> ms
//                              after the press (1435 AC-3: a pill cut short while it opens, which
//                              a second program, started once the pill is seen, comes too late for).
//                              Prints `fn down`, `escape` and `fn up`, each with the uptime ms and
//                              the wall clock's Unix ms, tab-separated
//   gesture scroll <x> <y> <dy-points> <seconds>
//                              a trackpad flick at that point (#1191): continuous pixel scroll
//                              events, as a trackpad sends them, with the finger's phases (began,
//                              changed at 120 a second over that long, ended) carrying <dy-points>
//                              in all, then the momentum's (begin, 40 continues whose deltas decay
//                              from the finger's last speed, end). A positive <dy-points> scrolls
//                              towards the end of a page (content moves up). Prints each event
//                              and the distance posted, finger and momentum
//
//   swiftc -O rig/fixture/Gesture.swift -o gesture
//
// Each press and release of the mouse button is waited for (#1221, below): the helper ends when the
// system has taken them. When it has not in 2 s, it says so and ends with status 3: posted, not taken.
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
    FileHandle.standardError.write("usage: gesture move X Y | click X Y | doubleclick X Y | twice X Y MS | drag X1 Y1 X2 Y2 SECONDS | scroll X Y DY SECONDS | cursor OUT.PNG | key escape|down|left|return|shift_return|cmd_z|cmd_a|cmd_return hid|session | type TEXT hid|session | dock PID | minimise PID | close PID | title PID | frame PID | switch | hold fn|right_option MS hid|session [TIMES] | cut MS AFTER\n".data(using: .utf8)!)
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
    stayFor(event?.type)
}

// #1221: macOS refuses an event whose sender has ended by the time it handles it ("Sender is
// prohibited from synthesizing events"), and while HyperMe starts it handled a release up to 661 ms
// late: the button then stayed down (run 51431033257: 27 of 240 clicks with this helper gone within
// 60 ms of the release, 0 of 160 with it there for 2 s). So after each press and release it stays
// until the button reads as posted, at the HID level and in the login session. The press too: a
// button not yet down reads as let go. Keys, moves and scrolls are not waited for.
// BUTTON-WAIT begin
/// What the system did not take in 2 s: the first press or release, said at the end.
var untaken: String?

func say(_ why: String) {
    FileHandle.standardError.write("gesture: #1221: \(why)\n".data(using: .utf8)!)
}

func buttonReads(_ down: Bool) -> Bool {
    [CGEventSourceStateID.hidSystemState, .combinedSessionState].allSatisfy { CGEventSource.buttonState($0, button: .left) == down }
}

/// Stays until the button reads as an event of this type leaves it; other events need no wait.
func stayFor(_ type: CGEventType?, reads: (Bool) -> Bool = buttonReads,
             clock: () -> Double = { Double(clock_gettime_nsec_np(CLOCK_UPTIME_RAW)) / 1e6 },
             pause: () -> Void = { usleep(5_000) }) {
    let down: Bool
    switch type {
    case .leftMouseDown: down = true
    case .leftMouseUp: down = false
    default: return
    }
    let from = clock()
    while !reads(down) {
        if clock() - from >= 2000 {
            untaken = untaken ?? (down ? "press" : "release")
            return
        }
        pause()
    }
    let waited = clock() - from
    if waited > 100 { say("the system took the \(down ? "press" : "release") at least \(Int(waited)) ms late") }
}

/// The helper's status at its end: 3 when an event was posted and not taken.
func status() -> Int32 {
    guard let untaken else { return 0 }
    say("the button's \(untaken) was posted, and the system had not taken it 2 s later")
    return 3
}
// BUTTON-WAIT end

// Option with the right Option key's device bit (NX_DEVICERALTKEYMASK, 0x40), as a keyboard's
// right Option sends it.
extension CGEventFlags {
    static let maskRightAlternate = CGEventFlags(rawValue: CGEventFlags.maskAlternate.rawValue | 0x40)
}

func fail(_ why: String) -> Never {
    FileHandle.standardError.write("gesture: \(why)\n".data(using: .utf8)!)
    exit(1)
}

func attribute<T>(_ element: AXUIElement, _ name: String) -> T? {
    var value: CFTypeRef?
    guard AXUIElementCopyAttributeValue(element, name as CFString, &value) == .success else { return nil }
    return value as? T
}

func children(_ element: AXUIElement) -> [AXUIElement] {
    attribute(element, kAXChildrenAttribute) ?? []
}

func pressAndRelease(_ at: CGPoint) {
    post(CGEvent(mouseEventSource: source, mouseType: .leftMouseDown, mouseCursorPosition: at, mouseButton: .left))
    post(CGEvent(mouseEventSource: source, mouseType: .leftMouseUp, mouseCursorPosition: at, mouseButton: .left))
}

func leftClick(_ at: CGPoint) {
    post(CGEvent(mouseEventSource: source, mouseType: .mouseMoved, mouseCursorPosition: at, mouseButton: .left))
    usleep(300_000)
    pressAndRelease(at)
}

// Two clicks with `gap` ms from press to press; how long it was, since the first one's release may
// be taken late (#1221).
func clickTwice(_ at: CGPoint, gap: Double) -> Int {
    post(CGEvent(mouseEventSource: source, mouseType: .mouseMoved, mouseCursorPosition: at, mouseButton: .left))
    usleep(300_000)
    let first = Date()
    pressAndRelease(at)
    let left = gap / 1000 - Date().timeIntervalSince(first)
    if left > 0 { usleep(UInt32(left * 1e6)) }
    let apart = Int((Date().timeIntervalSince(first) * 1000).rounded())
    pressAndRelease(at)
    return apart
}

// A double-click as a hand makes one: the pointer there, then two presses and releases within the
// double-click interval, the first pair with click state 1 and the second with 2, which is what
// AppKit reads as `clickCount` (spec 1049 AC-7).
func doubleClick(_ at: CGPoint) {
    post(CGEvent(mouseEventSource: source, mouseType: .mouseMoved, mouseCursorPosition: at, mouseButton: .left))
    usleep(300_000)
    for state in [1, 2] as [Int64] {
        for type in [CGEventType.leftMouseDown, .leftMouseUp] {
            let event = CGEvent(mouseEventSource: source, mouseType: type, mouseCursorPosition: at, mouseButton: .left)
            event?.setIntegerValueField(.mouseEventClickState, value: state)
            post(event)
        }
    }
}

// The centre of the app's Dock tile, by its name: the Dock's list holds one item per tile.
func dockTile(of pid: pid_t) -> CGPoint {
    guard let app = NSRunningApplication(processIdentifier: pid), let name = app.localizedName else {
        fail("no running app with pid \(pid)")
    }
    guard AXIsProcessTrusted() else { fail("no accessibility: the Dock's tiles cannot be read") }
    guard let dock = NSRunningApplication.runningApplications(withBundleIdentifier: "com.apple.dock").first else {
        fail("the Dock is not running")
    }
    var titles: [String] = []
    for list in children(AXUIElementCreateApplication(dock.processIdentifier))
    where (attribute(list, kAXRoleAttribute) as String?) == kAXListRole {
        for item in children(list) {
            let title: String = attribute(item, kAXTitleAttribute) ?? ""
            titles.append(title)
            guard title == name,
                  let p: AXValue = attribute(item, kAXPositionAttribute),
                  let s: AXValue = attribute(item, kAXSizeAttribute) else { continue }
            var origin = CGPoint.zero, size = CGSize.zero
            AXValueGetValue(p, .cgPoint, &origin)
            AXValueGetValue(s, .cgSize, &size)
            return CGPoint(x: origin.x + size.width / 2, y: origin.y + size.height / 2)
        }
    }
    fail("no Dock tile named '\(name)'; tiles: \(titles.joined(separator: ", "))")
}

// The frame of an accessibility element, in global top-left points.
func frame(_ element: AXUIElement) -> CGRect? {
    guard let p: AXValue = attribute(element, kAXPositionAttribute),
          let s: AXValue = attribute(element, kAXSizeAttribute) else { return nil }
    var origin = CGPoint.zero, size = CGSize.zero
    AXValueGetValue(p, .cgPoint, &origin)
    AXValueGetValue(s, .cgSize, &size)
    return CGRect(origin: origin, size: size)
}

// The app's first window that has a minimise button (Home: the bubble and the pill have none),
// with the frame of that window's button `named` (the minimise button unless another is named).
func windowWithButton(of pid: pid_t, named: String = kAXMinimizeButtonAttribute) -> (window: CGRect, button: CGRect) {
    guard AXIsProcessTrusted() else { fail("no accessibility: the app's windows cannot be read") }
    let windows: [AXUIElement] = attribute(AXUIElementCreateApplication(pid), kAXWindowsAttribute) ?? []
    for window in windows {
        guard let _: AXUIElement = attribute(window, kAXMinimizeButtonAttribute),
              let button: AXUIElement = attribute(window, named),
              let b = frame(button), let w = frame(window) else { continue }
        return (w, b)
    }
    fail("none of the app's \(windows.count) windows has a minimise button")
}

switch args.first {
case "frame":
    guard args.count == 2, let pid = pid_t(args[1]) else { usage() }
    let w = windowWithButton(of: pid).window
    let d = CGDisplayBounds(CGMainDisplayID())
    print([w.minX, w.minY, w.width, w.height, d.minX, d.minY, d.width, d.height]
        .map { String(Int($0.rounded())) }.joined(separator: " "))
case "minimise":
    guard args.count == 2, let pid = pid_t(args[1]) else { usage() }
    let b = windowWithButton(of: pid).button
    let at = CGPoint(x: b.midX, y: b.midY)
    leftClick(at)
    print("\(Int(at.x)) \(Int(at.y))")
case "close":
    guard args.count == 2, let pid = pid_t(args[1]) else { usage() }
    let b = windowWithButton(of: pid, named: kAXCloseButtonAttribute).button
    let at = CGPoint(x: b.midX, y: b.midY)
    leftClick(at)
    print("\(Int(at.x)) \(Int(at.y))")
case "title":
    guard args.count == 2, let pid = pid_t(args[1]) else { usage() }
    // The middle of the part of the window's title strip that is on screen, level with its
    // buttons: no control there. Accessibility says whose element is at that point before the
    // click, so a point off screen or under another window fails with what is there (#1028).
    let found = windowWithButton(of: pid)
    let shown = found.window.intersection(CGDisplayBounds(CGMainDisplayID()))
    guard !shown.isNull, shown.width > 0 else {
        fail("the window \(found.window) is off the display \(CGDisplayBounds(CGMainDisplayID()))")
    }
    let at = CGPoint(x: max(shown.midX, found.button.maxX + 40), y: found.button.midY)
    // Only another app's element there is a miss; an element accessibility cannot name (a web
    // view's title strip answers no hit test, run 50181490211) gets the click.
    var hit: AXUIElement?
    var owner: pid_t = 0
    if AXUIElementCopyElementAtPosition(AXUIElementCreateSystemWide(), Float(at.x), Float(at.y), &hit) == .success,
       let element = hit, AXUIElementGetPid(element, &owner) == .success, owner != pid {
        let role: String = attribute(element, kAXRoleAttribute) ?? "an element"
        fail("at \(Int(at.x)) \(Int(at.y)) is \(role) of pid \(owner), not \(pid); window \(found.window), display \(CGDisplayBounds(CGMainDisplayID()))")
    }
    leftClick(at)
    print("\(Int(at.x)) \(Int(at.y))")
case "dock":
    guard args.count == 2, let pid = pid_t(args[1]) else { usage() }
    let at = dockTile(of: pid)
    leftClick(at)
    print("\(Int(at.x)) \(Int(at.y))")
case "switch":
    guard args.count == 1 else { usage() }
    // Command down, Tab down and up, Command up; the Tab carries Command, as a hand's does. Each
    // event's modifiers are written out, never taken from the HID state (issue 960).
    func key(_ code: CGKeyCode, _ down: Bool) -> CGEvent {
        guard let event = CGEvent(keyboardEventSource: source, virtualKey: code, keyDown: down) else {
            fail("the ⌘Tab event could not be made")
        }
        return event
    }
    let commandDown = key(55, true), tabDown = key(48, true), tabUp = key(48, false), commandUp = key(55, false)
    commandDown.flags = .maskCommand
    commandDown.post(tap: .cghidEventTap)
    usleep(60_000)
    tabDown.flags = .maskCommand
    tabDown.post(tap: .cghidEventTap)
    usleep(60_000)
    tabUp.flags = .maskCommand
    tabUp.post(tap: .cghidEventTap)
    usleep(60_000)
    commandUp.flags = []
    commandUp.post(tap: .cghidEventTap)
    usleep(60_000)
case "drag":
    guard args.count == 6, let x1 = Double(args[1]), let y1 = Double(args[2]), let x2 = Double(args[3]),
          let y2 = Double(args[4]), let seconds = Double(args[5]), seconds > 0 else { usage() }
    let from = CGPoint(x: x1, y: y1), to = CGPoint(x: x2, y: y2)
    // As spikes/quickpanel-child/Spike.swift posted its drag: the pointer there, a press, a
    // straight glide, a short rest, the release. Each event is posted without post()'s 60 ms
    // pause, which would cut the pace to 16 a second.
    func send(_ type: CGEventType, _ at: CGPoint) {
        let event = CGEvent(mouseEventSource: source, mouseType: type, mouseCursorPosition: at, mouseButton: .left)
        event?.flags = []
        event?.post(tap: .cghidEventTap)
    }
    send(.mouseMoved, from)
    usleep(300_000)
    send(.leftMouseDown, from)
    stayFor(.leftMouseDown)
    usleep(100_000)
    let n = max(1, Int(seconds * 120))
    let start = Date()
    for i in 1...n {
        let t = Double(i) / Double(n)
        send(.leftMouseDragged, CGPoint(x: x1 + (x2 - x1) * t, y: y1 + (y2 - y1) * t))
        // Each event waits for its time on the clock; one already late is followed at once.
        let due = start.addingTimeInterval(seconds * t)
        let wait = due.timeIntervalSinceNow
        if wait > 0 { usleep(UInt32(wait * 1e6)) }
    }
    let took = Date().timeIntervalSince(start)
    usleep(200_000)
    send(.leftMouseUp, to)
    stayFor(.leftMouseUp)
    print(String(format: "posted %d drag events over %.1f s (%.0f a second; paced for 120)", n, took, Double(n) / took))
case "cursor":
    guard args.count == 2 else { usage() }
    guard let cursor = NSCursor.currentSystem else { fail("the system named no cursor") }
    let tiff = cursor.image.tiffRepresentation
    if let tiff, let png = NSBitmapImageRep(data: tiff)?.representation(using: .png, properties: [:]) {
        FileManager.default.createFile(atPath: args[1], contents: png)
    }
    let kind = tiff != nil && tiff == NSCursor.arrow.image.tiffRepresentation ? "arrow" : "other"
    print(kind + String(format: " size %.0fx%.0f hotspot %.0f,%.0f", cursor.image.size.width,
                        cursor.image.size.height, cursor.hotSpot.x, cursor.hotSpot.y))
case "scroll":
    guard args.count == 5, let x = Double(args[1]), let y = Double(args[2]), let dy = Double(args[3]),
          let seconds = Double(args[4]), seconds > 0, dy != 0 else { usage() }
    let at = CGPoint(x: x, y: y)
    // A scroll goes to the window under the pointer, so the pointer goes there first.
    post(CGEvent(mouseEventSource: source, mouseType: .mouseMoved, mouseCursorPosition: at, mouseButton: .left))
    usleep(300_000)
    // Scroll phases (NSEvent.Phase) and momentum phases (CGMomentumScrollPhase) by value.
    let began: Int64 = 1, changed: Int64 = 2, ended: Int64 = 4
    let momentumBegin: Int64 = 1, momentumContinue: Int64 = 2, momentumEnd: Int64 = 3
    var posted = 0
    var finger = 0.0, momentum = 0.0
    // One event: `points` towards the end of the page (the wheel's sign is the other way: a wheel
    // turned up, or two fingers moved down, scrolls towards the top).
    func send(_ points: Double, phase: Int64, momentumPhase: Int64) {
        let wheel = Int32((-points).rounded())
        guard let event = CGEvent(scrollWheelEvent2Source: source, units: .pixel, wheelCount: 1, wheel1: wheel, wheel2: 0, wheel3: 0) else {
            fail("the scroll event could not be made")
        }
        event.location = at
        event.setIntegerValueField(.scrollWheelEventIsContinuous, value: 1)
        event.setIntegerValueField(.scrollWheelEventPointDeltaAxis1, value: Int64(wheel))
        event.setDoubleValueField(.scrollWheelEventFixedPtDeltaAxis1, value: -points)
        event.setIntegerValueField(.scrollWheelEventScrollPhase, value: phase)
        event.setIntegerValueField(.scrollWheelEventMomentumPhase, value: momentumPhase)
        event.flags = []
        event.post(tap: .cghidEventTap)
        posted += 1
        print(String(format: "event %d phase %lld momentum %lld points %.1f", posted, phase, momentumPhase, points))
    }
    let step = 1.0 / 120
    let n = max(2, Int((seconds * 120).rounded()))
    let each = dy / Double(n)
    send(0, phase: began, momentumPhase: 0)
    for _ in 1...n {
        usleep(UInt32(step * 1e6))
        send(each, phase: changed, momentumPhase: 0)
        finger += each
    }
    usleep(UInt32(step * 1e6))
    send(0, phase: ended, momentumPhase: 0)
    // The momentum starts at the finger's last speed and loses 8% an event, as AppKit's does
    // roughly; 40 events at 120 a second.
    var speed = each
    usleep(UInt32(step * 1e6))
    send(speed, phase: 0, momentumPhase: momentumBegin)
    momentum += speed
    for _ in 1...40 {
        usleep(UInt32(step * 1e6))
        speed *= 0.92
        send(speed, phase: 0, momentumPhase: momentumContinue)
        momentum += speed
    }
    usleep(UInt32(step * 1e6))
    send(0, phase: 0, momentumPhase: momentumEnd)
    print(String(format: "posted %d scroll events: %.0f points by the finger, %.0f by the momentum, %.0f in all", posted, finger, momentum, finger + momentum))
case "move":
    post(CGEvent(mouseEventSource: source, mouseType: .mouseMoved, mouseCursorPosition: point(), mouseButton: .left))
case "click":
    leftClick(point())
case "doubleclick":
    doubleClick(point())
case "twice":
    guard args.count == 4, let x = Double(args[1]), let y = Double(args[2]), let gap = Double(args[3]), gap > 0 else { usage() }
    print(clickTwice(CGPoint(x: x, y: y), gap: gap))
case "key":
    // `hid` posts where a keyboard's keys enter; `session` where the login session's do (after
    // the HID level's taps).
    // Virtual key codes as a US keyboard sends them; the flags are written out on the line before
    // each post (issue 960), Shift or Command on the press of ⇧↵, ⌘Z and ⌘↵ only.
    // `a`: a plain letter, typing into the app in front (spec 1049 5.4: it lets the panel keys go).
    // `1`: the first choice of a card. `2` and `6`: the digits of a menu's choices (spec 1291 R-20). ⌘K: Later on an alert (R-24).
    // Slice 5: Tab, ⌘2 and ⌘4 typed in the ask box; ⌥Space, the panel's shortcut (Option on the
    // press of the space bar), the same held down for 1.2 s with its repeats, ⇧⌥Space, and the
    // space bar alone (#1493).
    let codes: [String: CGKeyCode] = ["escape": 53, "down": 125, "left": 123, "return": 36, "shift_return": 36, "cmd_z": 6, "cmd_a": 0,
                                      "cmd_return": 36, "a": 0, "1": 18, "2": 19, "6": 22, "tab": 48, "cmd_2": 19, "cmd_4": 21, "cmd_k": 40, "option_space": 49, "option_space_held": 49,
                                      "shift_option_space": 49, "space": 49]
    guard args.count == 3, let code = codes[args[1]], ["hid", "session"].contains(args[2]) else { usage() }
    let at: CGEventTapLocation = args[2] == "hid" ? .cghidEventTap : .cgSessionEventTap
    for down in [true, false] {
        guard let event = CGEvent(keyboardEventSource: source, virtualKey: code, keyDown: down) else {
            FileHandle.standardError.write("gesture: the \(args[1]) event could not be made\n".data(using: .utf8)!)
            exit(1)
        }
        // As a keyboard's event carries it; one made in code has none (#1224 AC-10, #1493).
        event.timestamp = clock_gettime_nsec_np(CLOCK_UPTIME_RAW)
        if down && args[1] == "shift_return" {
            event.flags = .maskShift
            event.post(tap: at)
        } else if down && ["cmd_z", "cmd_a", "cmd_return", "cmd_2", "cmd_4", "cmd_k"].contains(args[1]) {
            event.flags = .maskCommand
            event.post(tap: at)
        } else if down && args[1] == "option_space" {
            event.flags = .maskAlternate
            event.post(tap: at)
        } else if down && args[1] == "option_space_held" {
            event.flags = .maskAlternate
            event.post(tap: at)
            // Repeats as a held key sends them: after 400 ms, one each 40 ms.
            usleep(400_000)
            event.setIntegerValueField(.keyboardEventAutorepeat, value: 1)
            for _ in 0..<20 {
                event.flags = .maskAlternate
                event.post(tap: at)
                usleep(40_000)
            }
        } else if down && args[1] == "shift_option_space" {
            event.flags = [.maskShift, .maskAlternate]
            event.post(tap: at)
        } else {
            event.flags = []
            event.post(tap: at)
        }
        usleep(60_000)
    }
case "type":
    // Each character is a press and a release of one key that carries it (a virtual key of 0 with
    // the character as its Unicode string), with no modifier: the field editor inserts it as it
    // inserts a keyboard's character, and reports the edit as typing does.
    guard args.count == 3, !args[1].isEmpty, ["hid", "session"].contains(args[2]) else { usage() }
    let at: CGEventTapLocation = args[2] == "hid" ? .cghidEventTap : .cgSessionEventTap
    for character in args[1] {
        if character == "\n" {
            for down in [true, false] {
                let event = CGEvent(keyboardEventSource: source, virtualKey: 36, keyDown: down)
                event?.flags = []
                event?.post(tap: at)
            }
            continue
        }
        let units = Array(String(character).utf16)
        for down in [true, false] {
            guard let event = CGEvent(keyboardEventSource: source, virtualKey: 0, keyDown: down) else {
                fail("the key event for '\(character)' could not be made")
            }
            event.keyboardSetUnicodeString(stringLength: units.count, unicodeString: units)
            event.flags = []
            event.post(tap: at)
            usleep(30_000)
        }
    }
case "hold":
    // A modifier key's press and release are flags-changed events with that key's code; the flags
    // are written out (issue 960): the Fn bit, or Option with the right key's device bit
    // (.maskRightAlternate), as crates/hyperme-platform/src/hotkey reads them.
    guard (4...5).contains(args.count), let ms = UInt32(args[2]), ["fn", "right_option"].contains(args[1]),
          ["hid", "session"].contains(args[3]), let times = args.count == 5 ? Int(args[4]) : 1, times > 0 else { usage() }
    let at: CGEventTapLocation = args[3] == "hid" ? .cghidEventTap : .cgSessionEventTap
    func modifier(_ down: Bool) -> CGEvent {
        guard let event = CGEvent(keyboardEventSource: source, virtualKey: args[1] == "fn" ? 63 : 61, keyDown: down) else {
            fail("the \(args[1]) event could not be made")
        }
        event.type = .flagsChanged
        return event
    }
    for n in 1...times {
        if n > 1 { usleep(110_000) }
        let press = modifier(true)
        // An event made in code carries no time (0); a keyboard's carries when it was pressed, in
        // nanoseconds on the uptime clock, and HyperMe times the press from it (#1224 AC-10).
        press.timestamp = clock_gettime_nsec_np(CLOCK_UPTIME_RAW)
        if args[1] == "fn" {
            press.flags = .maskSecondaryFn
            press.post(tap: at)
        } else {
            press.flags = .maskRightAlternate
            press.post(tap: at)
        }
        usleep(ms * 1000)
        let release = modifier(false)
        release.flags = []
        release.post(tap: at)
        usleep(60_000)
    }
case "cut":
    guard args.count == 3, let ms = UInt64(args[1]), let after = UInt64(args[2]), ms <= 5_000, after + 100 <= ms else { usage() }
    // Every event is made before the first is posted, and a request to stop waits for the end: once
    // Fn is down, nothing ends this program before it is let go.
    guard let press = CGEvent(keyboardEventSource: source, virtualKey: 63, keyDown: true),
          let release = CGEvent(keyboardEventSource: source, virtualKey: 63, keyDown: false),
          let escape = CGEvent(keyboardEventSource: source, virtualKey: 53, keyDown: true),
          let escaped = CGEvent(keyboardEventSource: source, virtualKey: 53, keyDown: false) else { fail("the events of a cut could not be made") }
    press.type = .flagsChanged
    release.type = .flagsChanged
    for stop in [SIGINT, SIGTERM, SIGHUP, SIGPIPE] { signal(stop, SIG_IGN) }
    func uptime() -> UInt64 { clock_gettime_nsec_np(CLOCK_UPTIME_RAW) }
    var told = ""
    func tell(_ what: String, _ at: UInt64) {
        let wall = Date().timeIntervalSince1970 * 1000 - Double(uptime() - at) / 1e6
        told += String(format: "%@\t%.1f\t%.1f\n", what, Double(at) / 1e6, wall)
    }
    let from = uptime()
    press.timestamp = from
    press.flags = .maskSecondaryFn
    press.post(tap: .cghidEventTap)
    // Not a sleep: on a runner those end tens of ms late, and the pill opens in 180.
    while uptime() - from < after * 1_000_000 {}
    escape.timestamp = uptime()
    escape.flags = []
    escape.post(tap: .cghidEventTap)
    // Once it is posted: what is said of it is never earlier than it was.
    let cut = uptime()
    usleep(60_000)
    escaped.timestamp = uptime()
    escaped.flags = []
    escaped.post(tap: .cghidEventTap)
    let held = (uptime() - from) / 1000
    if held < ms * 1000 { usleep(UInt32(ms * 1000 - held)) }
    release.timestamp = uptime()
    release.flags = []
    release.post(tap: .cghidEventTap)
    let up = uptime()
    tell("fn down", from)
    tell("escape", cut)
    tell("fn up", up)
    print(told, terminator: "")
    usleep(60_000)
default:
    usage()
}

exit(status())
