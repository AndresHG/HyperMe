// Spec 671, slice 5: what a binary may do on a GitHub-hosted Mac runner (design.md section 8).
// Each command prints one JSON line, and appends it to FILE with `--out FILE`, so the same
// binary can answer from the job's shell and from inside an app bundle started with `open`.
//
//   probe trust                     the permission checks the app makes, and a Metal device
//   probe post FIXTURE_LOG          click the fixture's button and field, type "rig42"
//   probe ax FIXTURE_LOG            read the fixture's focused field through Accessibility
//   probe tap                       create the event tap the hotkey creates; post keys; count
//   probe microphone                what macOS says of the microphone; asks for nothing, opens nothing
//   probe prompt [BUTTON]           what macOS's own question says about opening a program; press BUTTON
//   probe capture FIXTURE_LOG DIR   capture the fixture's window as check-corners.swift does
//
// `post` only says what it sent; whether it landed is read from the fixture's own log by
// run-permissions.sh. Runs only on a GitHub-hosted macOS runner (the checks of rig/probe/guard.sh).

import AppKit
import ApplicationServices
import AVFoundation
import CoreGraphics
import Metal

let env = ProcessInfo.processInfo.environment
// Two independent checks (rig/probe/guard.sh): the variables, and the machine. NSUserName reads
// the login user from the system, so exporting variables on a person's Mac does not pass.
guard env["GITHUB_ACTIONS"] == "true", env["RUNNER_ENVIRONMENT"] == "github-hosted",
      NSUserName() == "runner", env["ImageOS"]?.hasPrefix("macos") == true else {
    FileHandle.standardError.write("REFUSED: probe runs only on a GitHub-hosted macOS runner\n".data(using: .utf8)!)
    exit(2)
}

var args = Array(CommandLine.arguments.dropFirst())
var outPath: String?
if let i = args.firstIndex(of: "--out"), i + 1 < args.count {
    outPath = args[i + 1]
    args.removeSubrange(i...(i + 1))
}

func emit(_ fields: [String: Any]) -> Never {
    var all = fields
    all["exe"] = CommandLine.arguments[0]
    all["bundle"] = Bundle.main.bundleIdentifier ?? ""
    let data = try! JSONSerialization.data(withJSONObject: all, options: [.sortedKeys])
    let line = String(data: data, encoding: .utf8)! + "\n"
    FileHandle.standardOutput.write(line.data(using: .utf8)!)
    if let outPath {
        if !FileManager.default.fileExists(atPath: outPath) {
            FileManager.default.createFile(atPath: outPath, contents: nil)
        }
        if let handle = FileHandle(forWritingAtPath: outPath) {
            handle.seekToEndOfFile()
            handle.write(line.data(using: .utf8)!)
        }
    }
    exit(0)
}

/// The fixture's `ready` line: its pid, window number and two rectangles.
struct Ready {
    let pid: pid_t
    let window: Int
    let button: CGRect
    let field: CGRect
}

func ready(_ logPath: String) -> Ready? {
    guard let text = try? String(contentsOfFile: logPath, encoding: .utf8),
          let line = text.split(separator: "\n").first(where: { $0.hasPrefix("ready ") }) else { return nil }
    var values: [String: String] = [:]
    for part in line.split(separator: " ").dropFirst() {
        let kv = part.split(separator: "=", maxSplits: 1)
        if kv.count == 2 { values[String(kv[0])] = String(kv[1]) }
    }
    func rect(_ s: String?) -> CGRect? {
        guard let n = s?.split(separator: ",").compactMap({ Double($0) }), n.count == 4 else { return nil }
        return CGRect(x: n[0], y: n[1], width: n[2], height: n[3])
    }
    guard let pid = values["pid"].flatMap({ pid_t($0) }), let window = values["window"].flatMap({ Int($0) }),
          let button = rect(values["button"]), let field = rect(values["field"]) else { return nil }
    return Ready(pid: pid, window: window, button: button, field: field)
}

func center(_ r: CGRect) -> CGPoint { CGPoint(x: r.midX, y: r.midY) }

/// A click as the app's gestures would post it: HID system state, at the HID location.
func click(_ point: CGPoint) {
    let source = CGEventSource(stateID: .hidSystemState)
    for type in [CGEventType.leftMouseDown, .leftMouseUp] {
        let event = CGEvent(mouseEventSource: source, mouseType: type, mouseCursorPosition: point, mouseButton: .left)
        // No modifier from the HID system state rides on it (issue 960).
        event?.flags = []
        event?.post(tap: .cghidEventTap)
        usleep(50_000)
    }
}

/// Key presses as the paste does (crates/hyperme-platform/src/paste/macos.rs).
func type(_ keys: [CGKeyCode]) {
    let source = CGEventSource(stateID: .hidSystemState)
    for key in keys {
        for down in [true, false] {
            let event = CGEvent(keyboardEventSource: source, virtualKey: key, keyDown: down)
            event?.flags = []
            event?.post(tap: .cghidEventTap)
            usleep(30_000)
        }
    }
}

func axValue(_ element: AXUIElement, _ attribute: String) -> (AXError, CFTypeRef?) {
    var value: CFTypeRef?
    let error = AXUIElementCopyAttributeValue(element, attribute as CFString, &value)
    return (error, value)
}

/// Red, green and blue (0...255) of the pixel at (x, y) of an image, origin top left.
func rgb(_ image: CGImage, _ x: Int, _ y: Int) -> [Int] {
    var data = [UInt8](repeating: 0, count: 4)
    let ctx = CGContext(data: &data, width: 1, height: 1, bitsPerComponent: 8, bytesPerRow: 4,
                        space: CGColorSpaceCreateDeviceRGB(),
                        bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    ctx.draw(image, in: CGRect(x: -x, y: y - image.height + 1, width: image.width, height: image.height))
    return [Int(data[0]), Int(data[1]), Int(data[2])]
}

func isRed(_ c: [Int]) -> Bool { c[0] > 200 && c[1] < 60 && c[2] < 60 }

func screencapture(_ arguments: [String]) -> CGImage? {
    let task = Process()
    task.executableURL = URL(fileURLWithPath: "/usr/sbin/screencapture")
    task.arguments = arguments
    try? task.run()
    task.waitUntilExit()
    guard let path = arguments.last,
          let source = CGImageSourceCreateWithURL(URL(fileURLWithPath: path) as CFURL, nil) else { return nil }
    return CGImageSourceCreateImageAtIndex(source, 0, nil)
}

switch args.first {
case "trust":
    emit([
        "command": "trust",
        "ax_trusted": AXIsProcessTrusted(),
        "preflight_post": CGPreflightPostEventAccess(),
        "preflight_listen": CGPreflightListenEventAccess(),
        "preflight_screen_capture": CGPreflightScreenCaptureAccess(),
        // 0 not determined, 1 restricted, 2 denied, 3 authorized.
        "microphone_status": AVCaptureDevice.authorizationStatus(for: .audio).rawValue,
        "metal_device": MTLCreateSystemDefaultDevice()?.name ?? "",
    ])

case "microphone":
    emit(["command": "microphone",
          // 0 not determined, 1 restricted, 2 denied, 3 authorized.
          "microphone_status": AVCaptureDevice.authorizationStatus(for: .audio).rawValue])

case "post":
    guard args.count == 2, let fixture = ready(args[1]) else { emit(["command": "post", "error": "no ready line"]) }
    NSRunningApplication(processIdentifier: fixture.pid)?.activate()
    usleep(500_000)
    click(center(fixture.button))
    usleep(300_000)
    click(center(fixture.field))
    usleep(300_000)
    // r i g 4 2
    type([15, 34, 5, 21, 19])
    usleep(800_000)
    emit(["command": "post", "sent_clicks": 2, "sent_text": "rig42",
          "front_pid_after": NSWorkspace.shared.frontmostApplication?.processIdentifier ?? -1,
          "fixture_pid": fixture.pid])

case "ax":
    guard args.count == 2, let fixture = ready(args[1]) else { emit(["command": "ax", "error": "no ready line"]) }
    let system = AXUIElementCreateSystemWide()
    let (appError, focusedApp) = axValue(system, kAXFocusedApplicationAttribute)
    var focusedPid: pid_t = -1
    if appError == .success, let focusedApp { AXUIElementGetPid(focusedApp as! AXUIElement, &focusedPid) }
    let app = AXUIElementCreateApplication(fixture.pid)
    let (elementError, element) = axValue(app, kAXFocusedUIElementAttribute)
    var value = ""
    var valueError = AXError.noValue
    if elementError == .success, let element {
        let (e, v) = axValue(element as! AXUIElement, kAXValueAttribute)
        valueError = e
        value = (v as? String) ?? ""
    }
    emit(["command": "ax", "ax_trusted": AXIsProcessTrusted(),
          "focused_app_error": appError.rawValue, "focused_app_pid": focusedPid,
          "fixture_pid": fixture.pid, "focused_element_error": elementError.rawValue,
          "value_error": valueError.rawValue, "value": value])

case "prompt":
    // The question is a window of this process of the system. `texts` is empty when there is none.
    let agent = NSWorkspace.shared.runningApplications.first { $0.executableURL?.lastPathComponent == "CoreServicesUIAgent" }
    var texts: [String] = [], buttons: [String: AXUIElement] = [:]
    func walk(_ element: AXUIElement, _ depth: Int) {
        let role = axValue(element, kAXRoleAttribute).1 as? String
        if role == kAXStaticTextRole, let text = axValue(element, kAXValueAttribute).1 as? String { texts.append(text) }
        if role == kAXButtonRole, let title = axValue(element, kAXTitleAttribute).1 as? String { buttons[title] = element }
        guard depth < 12, let below = axValue(element, kAXChildrenAttribute).1 as? [AXUIElement] else { return }
        below.forEach { walk($0, depth + 1) }
    }
    if let agent { walk(AXUIElementCreateApplication(agent.processIdentifier), 0) }
    var pressed: Any = NSNull()
    if args.count == 2 {
        pressed = buttons[args[1]].map { AXUIElementPerformAction($0, kAXPressAction as CFString).rawValue as Any } ?? "no such button"
    }
    emit(["command": "prompt", "found": agent != nil, "ax_trusted": AXIsProcessTrusted(), "texts": texts,
          "buttons": buttons.keys.filter { !$0.isEmpty }.sorted(), "pressed": pressed])

case "tap":
    // The hotkey's tap (crates/hyperme-platform/src/hotkey/macos.rs): session, head insert,
    // listen only, flags changed and key down and up.
    let received = UnsafeMutablePointer<Int>.allocate(capacity: 1)
    received.pointee = 0
    let mask = (1 << CGEventType.keyDown.rawValue) | (1 << CGEventType.keyUp.rawValue)
        | (1 << CGEventType.flagsChanged.rawValue)
    let tap = CGEvent.tapCreate(tap: .cgSessionEventTap, place: .headInsertEventTap, options: .listenOnly,
                                eventsOfInterest: CGEventMask(mask),
                                callback: { _, type, event, info in
                                    if type == .keyDown || type == .keyUp || type == .flagsChanged {
                                        info!.assumingMemoryBound(to: Int.self).pointee += 1
                                    }
                                    return Unmanaged.passUnretained(event)
                                }, userInfo: UnsafeMutableRawPointer(received))
    guard let tap else {
        emit(["command": "tap", "created": false, "posted": 0, "received": 0])
    }
    let runLoopSource = CFMachPortCreateRunLoopSource(nil, tap, 0)
    CFRunLoopAddSource(CFRunLoopGetCurrent(), runLoopSource, .commonModes)
    CGEvent.tapEnable(tap: tap, enable: true)
    // Right Shift down and up, three times: a modifier, so nothing is typed into the app in front.
    let source = CGEventSource(stateID: .hidSystemState)
    var posted = 0
    for _ in 0..<3 {
        for down in [true, false] {
            let event = CGEvent(keyboardEventSource: source, virtualKey: 60, keyDown: down)
            event?.flags = []
            event?.post(tap: .cghidEventTap)
            posted += 1
            CFRunLoopRunInMode(.defaultMode, 0.1, false)
        }
    }
    CFRunLoopRunInMode(.defaultMode, 1.0, false)
    emit(["command": "tap", "created": true, "enabled": CGEvent.tapIsEnabled(tap: tap),
          "posted": posted, "received": received.pointee])

case "capture":
    guard args.count == 3, let fixture = ready(args[1]) else { emit(["command": "capture", "error": "no ready line"]) }
    let dir = args[2]
    let list = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]] ?? []
    let mine = list.first { ($0[kCGWindowNumber as String] as? Int) == fixture.window }
    let name = mine?[kCGWindowName as String] as? String ?? ""
    let window = screencapture(["-x", "-o", "-l", String(fixture.window), "\(dir)/window.png"])
    let full = screencapture(["-x", "\(dir)/full.png"])
    var windowRGB: [Int] = []
    var fullRGB: [Int] = []
    // The field and button sit in the lower half; a quarter from the top is plain red.
    if let window { windowRGB = rgb(window, window.width / 2, window.height / 4) }
    if let full, let screen = NSScreen.screens.first {
        let scale = Double(full.width) / screen.frame.width
        let x = Double(fixture.field.midX) * scale
        let y = Double(fixture.field.minY - 40) * scale
        fullRGB = rgb(full, Int(x), Int(y))
    }
    emit(["command": "capture", "window_listed": mine != nil, "window_name_visible": !name.isEmpty,
          "window_image": window != nil, "window_pixel": windowRGB, "window_red": !windowRGB.isEmpty && isRed(windowRGB),
          "full_image": full != nil, "full_pixel": fullRGB, "full_red": !fullRGB.isEmpty && isRed(fullRGB)])

default:
    FileHandle.standardError.write("usage: probe trust|microphone|post|ax|tap|capture … [--out FILE]\n".data(using: .utf8)!)
    exit(64)
}
