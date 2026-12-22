// Issue 1213: what another app on this Mac hears of a real press, for live::panel_click_outside.
// Watches only: it posts nothing, opens no window and changes no event.
//
//   rig-press-watch SECONDS
//
// An app of its own in the background, as HyperMe is, that holds the monitor the quick panel closes
// on (`NSEvent.addGlobalMonitorForEvents`) and, beside it, a listen-only event tap. It prints
// `ready listen=1|0 tap=1|0`, then one line per left press each one hears: `monitor X Y` or
// `tap X Y` (top-left points). A press the tap hears and the monitor does not is lost in AppKit's
// monitor; one both hear, with no `panel_event` mark from the app, is lost in the app.
import AppKit

setvbuf(stdout, nil, _IOLBF, 0)
guard CommandLine.arguments.count == 2, let seconds = Double(CommandLine.arguments[1]), seconds > 0 else {
    FileHandle.standardError.write("usage: rig-press-watch SECONDS\n".data(using: .utf8)!)
    exit(64)
}

func say(_ who: String, _ event: CGEvent?) {
    let at = event?.location ?? CGPoint(x: -1, y: -1)
    print("\(who) \(Int(at.x)) \(Int(at.y))")
}

let app = NSApplication.shared
app.setActivationPolicy(.accessory)
let monitor = NSEvent.addGlobalMonitorForEvents(matching: [.leftMouseDown]) { say("monitor", $0.cgEvent) }
let tap = CGEvent.tapCreate(
    tap: .cgSessionEventTap, place: .tailAppendEventTap, options: .listenOnly,
    eventsOfInterest: 1 << CGEventMask(CGEventType.leftMouseDown.rawValue),
    callback: { _, type, event, _ in
        if type == .leftMouseDown { say("tap", event) }
        return Unmanaged.passUnretained(event)
    }, userInfo: nil)
if let tap {
    CFRunLoopAddSource(CFRunLoopGetMain(), CFMachPortCreateRunLoopSource(nil, tap, 0), .commonModes)
}
DispatchQueue.main.async {
    print("ready listen=\(CGPreflightListenEventAccess() ? 1 : 0) tap=\(tap == nil ? 0 : 1) monitor=\(monitor == nil ? 0 : 1)")
}
DispatchQueue.main.asyncAfter(deadline: .now() + seconds) { exit(0) }
app.run()
