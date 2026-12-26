// #1493, a throwaway probe: what macOS does with a registered ⌥Space. Runs only on a GitHub-hosted
// macOS runner (the checks of rig/probe/guard.sh).
//
//   hotkey hold shared|exclusive|none LOG [tap|slow]
//       an accessory app, as HyperMe is, that registers ⌥Space that way and writes
//       `registered status=<OSStatus>`, then `pressed` and `released`; with `tap`, a listen-only
//       session tap like HyperMe's (hotkey/macos.rs) also writes each space bar it sees. Each press is written
//       with when it was made (`stamp`, in microseconds on the uptime clock), as HyperMe takes it: the
//       tap's as it comes, the hotkey's by its age on Carbon's clock. The two must be the same. `slow`: the main thread stops for 400 ms at each press the tap sees, so the hotkey's
//       handler runs late, as in a busy app
//   hotkey post VARIANT
//       posts one press at the HID level: `flag` as rig/fixture/Gesture.swift does (the flag only),
//       `option` with the Option key pressed and let go around it, `repeat` held with 20 repeats,
//       `early` the same with Option let go before the space bar, `fn` with Fn held, `caps` with the
//       Caps Lock flag, `shift` ⇧⌥Space, `plain` the space bar alone

import AppKit
import Carbon

let env = ProcessInfo.processInfo.environment
guard env["GITHUB_ACTIONS"] == "true", env["RUNNER_ENVIRONMENT"] == "github-hosted",
      NSUserName() == "runner", env["ImageOS"]?.hasPrefix("macos") == true else {
    FileHandle.standardError.write("REFUSED: the hotkey probe runs only on a GitHub-hosted macOS runner\n".data(using: .utf8)!)
    exit(2)
}
func usage() -> Never {
    FileHandle.standardError.write("usage: hotkey hold shared|exclusive|none LOG [tap|slow] | post VARIANT\n".data(using: .utf8)!)
    exit(64)
}
let args = Array(CommandLine.arguments.dropFirst())
let space: CGKeyCode = 49
nonisolated(unsafe) var log: FileHandle?
nonisolated(unsafe) var tapPort: CFMachPort?
nonisolated(unsafe) var slow = false
func write(_ line: String) {
    log?.write("\(clock_gettime_nsec_np(CLOCK_UPTIME_RAW) / 1_000_000) \(line)\n".data(using: .utf8)!)
}

func post(_ variant: String) {
    let source = CGEventSource(stateID: .hidSystemState)
    func send(_ code: CGKeyCode, _ down: Bool, _ flags: CGEventFlags, modifier: Bool = false, again: Bool = false, wait: UInt32 = 60_000) {
        guard let event = CGEvent(keyboardEventSource: source, virtualKey: code, keyDown: down) else { exit(1) }
        if modifier { event.type = .flagsChanged }
        if again { event.setIntegerValueField(.keyboardEventAutorepeat, value: 1) }
        // As a keyboard's event carries it; one made in code has none.
        event.timestamp = clock_gettime_nsec_np(CLOCK_UPTIME_RAW)
        event.flags = flags
        event.post(tap: .cghidEventTap)
        usleep(wait)
    }
    let option: CGKeyCode = 58, fn: CGKeyCode = 63
    let alt = CGEventFlags(rawValue: CGEventFlags.maskAlternate.rawValue | 0x20) // the left key's bit
    switch variant {
    case "flag":
        send(space, true, .maskAlternate)
        send(space, false, [])
    case "option":
        send(option, true, alt, modifier: true)
        send(space, true, alt)
        send(space, false, alt)
        send(option, false, [], modifier: true)
    case "repeat", "early":
        send(option, true, alt, modifier: true)
        send(space, true, alt, wait: 400_000)
        for _ in 0..<20 { send(space, true, alt, again: true, wait: 40_000) }
        if variant == "early" {
            send(option, false, [], modifier: true)
            for _ in 0..<5 { send(space, true, [], again: true, wait: 40_000) }
            send(space, false, [])
        } else {
            send(space, false, alt)
            send(option, false, [], modifier: true)
        }
    case "fn":
        send(fn, true, .maskSecondaryFn, modifier: true, wait: 300_000)
        send(option, true, alt.union(.maskSecondaryFn), modifier: true)
        send(space, true, alt.union(.maskSecondaryFn))
        send(space, false, alt.union(.maskSecondaryFn))
        send(option, false, .maskSecondaryFn, modifier: true)
        send(fn, false, [], modifier: true)
    case "caps":
        let caps = alt.union(.maskAlphaShift)
        send(option, true, caps, modifier: true)
        send(space, true, caps)
        send(space, false, caps)
        send(option, false, [], modifier: true)
    case "shift":
        let shift: CGKeyCode = 56
        let shifted = CGEventFlags(rawValue: CGEventFlags.maskShift.rawValue | 0x2) // the left key's bit
        let both = alt.union(shifted)
        send(shift, true, shifted, modifier: true)
        send(option, true, both, modifier: true)
        send(space, true, both)
        send(space, false, both)
        send(option, false, shifted, modifier: true)
        send(shift, false, [], modifier: true)
    case "plain":
        send(space, true, [])
        send(space, false, [])
    default:
        usage()
    }
    // macOS can refuse an event whose sender has ended (#1221).
    usleep(700_000)
}

func hold(_ how: String, tap: Bool) -> Never {
    let app = NSApplication.shared
    app.setActivationPolicy(.accessory)
    if how != "none" {
        var kinds = [EventTypeSpec(eventClass: OSType(kEventClassKeyboard), eventKind: UInt32(kEventHotKeyPressed)),
                     EventTypeSpec(eventClass: OSType(kEventClassKeyboard), eventKind: UInt32(kEventHotKeyReleased))]
        let installed = InstallEventHandler(GetApplicationEventTarget(), { _, event, _ in
            let kind = GetEventKind(event) == UInt32(kEventHotKeyPressed) ? "pressed" : "released"
            // As HyperMe (`pressed_ago`, hotkey/mod.rs): an age below 0 or of a minute and more is "now".
            let raw = GetCurrentEventTime() - GetEventTime(event)
            let age = raw >= 0 && raw < 60 ? raw : 0
            let stamp = Int(clock_gettime_nsec_np(CLOCK_UPTIME_RAW) / 1000) - Int(age * 1e6)
            write("\(kind) secure=\(IsSecureEventInputEnabled() ? 1 : 0) stamp=\(stamp) age_ms=\(Int(age * 1000)) raw_age_ms=\(Int(raw * 1000))")
            return noErr
        }, 2, &kinds, nil, nil)
        var held: EventHotKeyRef?
        let status = RegisterEventHotKey(UInt32(space), UInt32(optionKey), EventHotKeyID(signature: 0x48595052, id: 1),
                                         GetApplicationEventTarget(), OptionBits(how == "exclusive" ? kEventHotKeyExclusive : 0), &held)
        write("registered how=\(how) status=\(status) handler=\(installed)")
    }
    if tap {
        let mask = CGEventMask(1 << CGEventType.keyDown.rawValue | 1 << CGEventType.keyUp.rawValue)
        let port = CGEvent.tapCreate(tap: .cgSessionEventTap, place: .headInsertEventTap, options: .listenOnly, eventsOfInterest: mask, callback: { _, type, event, _ in
            if type == .tapDisabledByTimeout || type == .tapDisabledByUserInput {
                write("tap-disabled \(type.rawValue)")
                // As HyperMe does: on again.
                if let tapPort { CGEvent.tapEnable(tap: tapPort, enable: true) }
            } else if event.getIntegerValueField(.keyboardEventKeycode) == Int64(space) {
                // HyperMe's matcher acts on exactly Option of the four, whatever Caps Lock and Fn say.
                let four: CGEventFlags = [.maskCommand, .maskAlternate, .maskControl, .maskShift]
                let chord = event.flags.intersection(four) == .maskAlternate ? 1 : 0
                write("tap-\(type == .keyDown ? "down" : "up") repeat=\(event.getIntegerValueField(.keyboardEventAutorepeat)) chord=\(chord) secure=\(IsSecureEventInputEnabled() ? 1 : 0) stamp=\(clock_gettime_nsec_np(CLOCK_UPTIME_RAW) / 1000)")
                if slow && type == .keyDown { usleep(400_000) }
            }
            return Unmanaged.passUnretained(event)
        }, userInfo: nil)
        if let port {
            tapPort = port
            CFRunLoopAddSource(CFRunLoopGetMain(), CFMachPortCreateRunLoopSource(nil, port, 0), .commonModes)
            CGEvent.tapEnable(tap: port, enable: true)
        }
        write("tap made=\(port == nil ? 0 : 1)")
    }
    DispatchQueue.main.async { write("ready") }
    app.run()
    exit(0)
}

if args.count == 2, args[0] == "post" {
    post(args[1])
} else if args.count == 3 || (args.count == 4 && ["tap", "slow"].contains(args[3])), args[0] == "hold", ["shared", "exclusive", "none"].contains(args[1]) {
    FileManager.default.createFile(atPath: args[2], contents: nil)
    log = FileHandle(forWritingAtPath: args[2])
    slow = args.last == "slow"
    hold(args[1], tap: args.count == 4)
} else {
    usage()
}
