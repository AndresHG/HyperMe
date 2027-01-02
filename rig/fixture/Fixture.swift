// Spec 671, slice 8a (design 9): the live job's fixture app, "the app the user is typing in".
// One window with a text field and a secure field. It writes what happens to it, in its own
// words, to the log named on the command line, so the live job's verdicts rest on what the
// fixture saw and not on what the job says it sent. Modelled on the probe's fixture
// (rig/probe/Fixture.swift).
//
//   keydown code=<virtual key>   (each key this app receives)
//   mousedown at=<x>,<y>         (each left press this app receives; global, top-left origin)
//   fullscreen | windowed        its window has filled the screen, on a Space of its own, or is back
//   ready pid=<pid> window=<number> field=<x,y,w,h> secure=<x,y,w,h> ax=<0|1> listen=<0|1> post=<0|1>
//     (global, top-left origin; the last three are what macOS grants a bare binary the script
//     starts on this runner, as the rig build is started: evidence for a paste or key that never
//     arrives)
//   active | inactive        the app gained or lost the front
//   key | unkey              its window gained or lost key
//   text len=<n>             the text field's text changed (its text is read by `value`)
//   secure len=<n>           the secure field changed: its length only, never its text
//   state <tag> active=<0|1> key=<0|1> front=<pid> responder=<text|secure|none> sel=<loc>,<len>
//         text=<n> secure=<n> secureinput=<0|1>   (whether macOS keeps keys from listeners now)
//   mark <word>              written as asked, so the job can say which stretch it watches
//   slow-paste sent=<n> read=<n>  a held ⌘V (below): the clipboard's change count when the key came
//                                 and when the field was let read it
//   did <command>            a command from the control file was done
//
// It takes commands from the control file, one a line, read every 100 ms:
//
//   focus text | focus secure    makes that field the first responder
//   raise                        orders its window in front of other apps' windows without
//                                making it active, so a click can reach the field (#1061)
//   select <location> <length>   sets the text field's selection
//   state <tag>                  writes one state line, as above
//   value <file>                 writes the text field's text to <file>
//   clear                        empties both fields (spec 1049 AC-7: before a paste again)
//   slow-paste <ms>              holds the next ⌘V that long, as a busy app does (#1390)
//   quit-app <pid>               asks that app to quit, as Quit in the Dock does
//   under <x> <y>                moves the window so the middle of its text field is at that point
//                                (global, top-left origin): what lies under Hyper is then a field
//                                a stray click would change (spec 1364)
//   home                         puts the window back where it started
//   fullscreen on | off          fills the screen with the window, on a Space of its own, or leaves
//   mark <word>                  writes `mark <word>`
//   quit
//
//   swiftc -O rig/fixture/Fixture.swift -o fixture && ./fixture LOG CONTROL
//
// It is not part of any product. Runs only on a GitHub-hosted macOS runner (the checks of
// rig/probe/guard.sh), as the probe's fixture does.

import AppKit
import Carbon.HIToolbox

let env = ProcessInfo.processInfo.environment
// Two independent checks (rig/probe/guard.sh): the variables, and the machine. NSUserName reads
// the login user from the system, so exporting variables on a person's Mac does not pass.
guard env["GITHUB_ACTIONS"] == "true", env["RUNNER_ENVIRONMENT"] == "github-hosted",
      NSUserName() == "runner", env["ImageOS"]?.hasPrefix("macos") == true else {
    FileHandle.standardError.write("REFUSED: the live fixture runs only on a GitHub-hosted macOS runner\n".data(using: .utf8)!)
    exit(2)
}
guard CommandLine.arguments.count == 3 else {
    FileHandle.standardError.write("usage: fixture LOG CONTROL\n".data(using: .utf8)!)
    exit(64)
}
let logPath = CommandLine.arguments[1]
let controlPath = CommandLine.arguments[2]
FileManager.default.createFile(atPath: logPath, contents: nil)
FileManager.default.createFile(atPath: controlPath, contents: nil)
let log = FileHandle(forWritingAtPath: logPath)!

func write(_ line: String) {
    log.seekToEndOfFile()
    log.write((line + "\n").data(using: .utf8)!)
}

/// A view's frame in global screen coordinates with the origin at the top left, as CGEvent and
/// CGWindowList use.
func globalRect(_ view: NSView) -> String {
    guard let window = view.window, let screen = NSScreen.screens.first else { return "0,0,0,0" }
    let onScreen = window.convertToScreen(view.convert(view.bounds, to: nil))
    let y = screen.frame.height - onScreen.maxY
    return "\(Int(onScreen.minX)),\(Int(y)),\(Int(onScreen.width)),\(Int(onScreen.height))"
}

final class Fixture: NSObject, NSApplicationDelegate, NSWindowDelegate, NSTextFieldDelegate {
    var window: NSWindow!
    let field = NSTextField(frame: NSRect(x: 40, y: 110, width: 520, height: 28))
    let secure = NSSecureTextField(frame: NSRect(x: 40, y: 50, width: 520, height: 28))
    var control: FileHandle?
    var pending = ""
    /// How long the next ⌘V waits, in ms; 0 for none.
    var slowPaste = 0
    var home = NSPoint.zero

    func applicationDidFinishLaunching(_ notification: Notification) {
        window = NSWindow(contentRect: NSRect(x: 200, y: 300, width: 600, height: 200),
                          styleMask: [.titled], backing: .buffered, defer: false)
        window.title = "Rig live fixture"
        window.delegate = self
        let content = NSView(frame: window.contentLayoutRect)
        window.contentView = content
        field.stringValue = "Dictate here: "
        field.delegate = self
        secure.delegate = self
        content.addSubview(field)
        content.addSubview(secure)
        window.makeKeyAndOrderFront(nil)
        home = window.frame.origin
        NSApp.activate(ignoringOtherApps: true)
        window.makeFirstResponder(field)
        // Evidence, not a verdict: each key that reaches this app (an Escape a card's tap
        // took never does).
        NSEvent.addLocalMonitorForEvents(matching: [.keyDown]) { [self] event in
            write("keydown code=\(event.keyCode)")
            if slowPaste > 0, event.keyCode == 9, event.modifierFlags.contains(.command) {
                let sent = NSPasteboard.general.changeCount
                Thread.sleep(forTimeInterval: Double(slowPaste) / 1000)
                slowPaste = 0
                write("slow-paste sent=\(sent) read=\(NSPasteboard.general.changeCount)")
            }
            return event
        }
        // A press meant for something over this window that came through to it (spec 1364, R-13).
        NSEvent.addLocalMonitorForEvents(matching: [.leftMouseDown]) { event in
            let at = event.cgEvent?.location ?? .zero
            write("mousedown at=\(Int(at.x)),\(Int(at.y))")
            return event
        }
        control = FileHandle(forReadingAtPath: controlPath)
        Timer.scheduledTimer(withTimeInterval: 0.1, repeats: true) { [weak self] _ in self?.poll() }
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.5) { [self] in
            write("ready pid=\(getpid()) window=\(window.windowNumber) field=\(globalRect(field)) secure=\(globalRect(secure)) ax=\(AXIsProcessTrusted() ? 1 : 0) listen=\(CGPreflightListenEventAccess() ? 1 : 0) post=\(CGPreflightPostEventAccess() ? 1 : 0)")
        }
    }

    func applicationDidBecomeActive(_ notification: Notification) { write("active") }
    func applicationDidResignActive(_ notification: Notification) { write("inactive") }
    func windowDidBecomeKey(_ notification: Notification) { write("key") }
    func windowDidResignKey(_ notification: Notification) { write("unkey") }
    func windowDidEnterFullScreen(_ notification: Notification) { write("fullscreen") }
    func windowDidExitFullScreen(_ notification: Notification) {
        window.styleMask.remove(.resizable)
        write("windowed")
    }

    func controlTextDidChange(_ obj: Notification) {
        if (obj.object as? NSTextField) === secure {
            write("secure len=\(secure.stringValue.count)")
        } else {
            write("text len=\(field.stringValue.count)")
        }
    }

    /// The field whose editor has the focus, if any.
    func responder() -> String {
        if field.currentEditor() != nil && window.firstResponder === field.currentEditor() { return "text" }
        if secure.currentEditor() != nil && window.firstResponder === secure.currentEditor() { return "secure" }
        return "none"
    }

    func selection() -> String {
        guard let editor = field.currentEditor() else { return "none" }
        let r = editor.selectedRange
        return "\(r.location),\(r.length)"
    }

    func poll() {
        guard let control else { return }
        let data = control.readDataToEndOfFile()
        guard !data.isEmpty, let text = String(data: data, encoding: .utf8) else { return }
        pending += text
        while let newline = pending.firstIndex(of: "\n") {
            let line = String(pending[..<newline])
            pending = String(pending[pending.index(after: newline)...])
            run(line)
        }
    }

    func run(_ line: String) {
        let words = line.split(separator: " ", maxSplits: 1).map(String.init)
        guard let command = words.first else { return }
        let rest = words.count > 1 ? words[1] : ""
        switch command {
        case "focus":
            window.makeFirstResponder(rest == "secure" ? secure : field)
        case "raise":
            window.orderFrontRegardless()
        case "select":
            let n = rest.split(separator: " ").compactMap { Int($0) }
            if n.count == 2 {
                if field.currentEditor() == nil { window.makeFirstResponder(field) }
                field.currentEditor()?.selectedRange = NSRange(location: n[0], length: n[1])
            }
        case "state":
            let front = NSWorkspace.shared.frontmostApplication?.processIdentifier ?? 0
            write("state \(rest) active=\(NSApp.isActive ? 1 : 0) key=\(window.isKeyWindow ? 1 : 0) front=\(front) responder=\(responder()) sel=\(selection()) text=\(field.stringValue.count) secure=\(secure.stringValue.count) secureinput=\(IsSecureEventInputEnabled() ? 1 : 0)")
        case "value":
            try? field.stringValue.write(toFile: rest, atomically: true, encoding: .utf8)
        case "clear":
            field.stringValue = ""
            secure.stringValue = ""
        case "slow-paste":
            slowPaste = Int(rest) ?? 0
        case "quit-app":
            Int32(rest).flatMap { NSRunningApplication(processIdentifier: $0) }?.terminate()
        case "under":
            let to = rest.split(separator: " ").compactMap { Double($0) }
            if to.count == 2, let screen = NSScreen.screens.first {
                let now = window.convertToScreen(field.convert(field.bounds, to: nil))
                window.setFrameOrigin(NSPoint(
                    x: window.frame.minX + to[0] - now.midX,
                    y: window.frame.minY + screen.frame.height - to[1] - now.midY))
            }
        case "home":
            window.setFrameOrigin(home)
        case "fullscreen":
            if window.styleMask.contains(.fullScreen) != (rest == "on") {
                // Only a window that can be resized may fill the screen.
                window.styleMask.insert(.resizable)
                window.collectionBehavior.insert(.fullScreenPrimary)
                window.toggleFullScreen(nil)
            }
        case "mark":
            write("mark \(rest)")
        case "quit":
            write("did quit")
            NSApp.terminate(nil)
            return
        default:
            write("unknown \(line)")
            return
        }
        write("did \(command)")
    }
}

let app = NSApplication.shared
let delegate = Fixture()
app.delegate = delegate
app.setActivationPolicy(.regular)
// An Edit menu, as every app a user dictates into has: in AppKit ⌘V (and ⌘A, ⌘C, ⌘X) reach a
// text field only as the key equivalents of these items, so without it the app's paste arrives
// and does nothing (the first trial run, 11 December 2026).
let menu = NSMenu()
let appItem = NSMenuItem()
appItem.submenu = NSMenu()
menu.addItem(appItem)
let editItem = NSMenuItem()
let edit = NSMenu(title: "Edit")
edit.addItem(withTitle: "Cut", action: #selector(NSText.cut(_:)), keyEquivalent: "x")
edit.addItem(withTitle: "Copy", action: #selector(NSText.copy(_:)), keyEquivalent: "c")
edit.addItem(withTitle: "Paste", action: #selector(NSText.paste(_:)), keyEquivalent: "v")
edit.addItem(withTitle: "Select All", action: #selector(NSText.selectAll(_:)), keyEquivalent: "a")
editItem.submenu = edit
menu.addItem(editItem)
app.mainMenu = menu
app.run()
