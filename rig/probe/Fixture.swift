// Spec 671, slice 5: the probe's fixture app, "another app" for the probe to type into, read and
// capture. One red window with a button and a text field. It writes what happens to it, in its
// own words, to the log named on the command line, so the probe's answers rest on what the
// fixture saw and not on what the probe says it sent:
//
//   ready pid=<pid> window=<number> button=<x,y,w,h> field=<x,y,w,h>   (global, top-left origin)
//   active | inactive        the app gained or lost the front
//   click                    the button was pressed
//   text <value>             the field's text changed
//
//   swiftc -O rig/probe/Fixture.swift -o fixture && ./fixture LOG
//
// Runs only on a GitHub-hosted macOS runner (the checks of rig/probe/guard.sh).

import AppKit

let env = ProcessInfo.processInfo.environment
// Two independent checks (rig/probe/guard.sh): the variables, and the machine. NSUserName reads
// the login user from the system, so exporting variables on a person's Mac does not pass.
guard env["GITHUB_ACTIONS"] == "true", env["RUNNER_ENVIRONMENT"] == "github-hosted",
      NSUserName() == "runner", env["ImageOS"]?.hasPrefix("macos") == true else {
    FileHandle.standardError.write("REFUSED: fixture runs only on a GitHub-hosted macOS runner\n".data(using: .utf8)!)
    exit(2)
}
guard CommandLine.arguments.count == 2 else {
    FileHandle.standardError.write("usage: fixture LOG\n".data(using: .utf8)!)
    exit(64)
}
let logPath = CommandLine.arguments[1]
FileManager.default.createFile(atPath: logPath, contents: nil)
let log = FileHandle(forWritingAtPath: logPath)!

func write(_ line: String) {
    log.seekToEndOfFile()
    log.write((line + "\n").data(using: .utf8)!)
}

/// A view's frame in global screen coordinates with the origin at the top left, as CGEvent and
/// CGWindowList use.
func globalRect(_ view: NSView) -> String {
    guard let window = view.window, let screen = NSScreen.screens.first else { return "0,0,0,0" }
    let inWindow = view.convert(view.bounds, to: nil)
    let onScreen = window.convertToScreen(inWindow)
    let y = screen.frame.height - onScreen.maxY
    return "\(Int(onScreen.minX)),\(Int(y)),\(Int(onScreen.width)),\(Int(onScreen.height))"
}

final class Fixture: NSObject, NSApplicationDelegate, NSTextFieldDelegate {
    var window: NSWindow!
    let field = NSTextField(frame: NSRect(x: 40, y: 50, width: 320, height: 28))
    let button = NSButton(frame: NSRect(x: 40, y: 110, width: 120, height: 32))

    func applicationDidFinishLaunching(_ notification: Notification) {
        window = NSWindow(contentRect: NSRect(x: 200, y: 300, width: 400, height: 200),
                          styleMask: [.titled], backing: .buffered, defer: false)
        window.title = "Rig fixture"
        let content = NSView(frame: window.contentLayoutRect)
        content.wantsLayer = true
        content.layer?.backgroundColor = NSColor(srgbRed: 1, green: 0, blue: 0, alpha: 1).cgColor
        window.contentView = content
        button.title = "Probe"
        button.bezelStyle = .rounded
        button.target = self
        button.action = #selector(clicked)
        field.delegate = self
        content.addSubview(button)
        content.addSubview(field)
        window.makeKeyAndOrderFront(nil)
        NSApp.activate(ignoringOtherApps: true)
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.5) { [self] in
            write("ready pid=\(getpid()) window=\(window.windowNumber) button=\(globalRect(button)) field=\(globalRect(field))")
        }
    }

    func applicationDidBecomeActive(_ notification: Notification) { write("active") }
    func applicationDidResignActive(_ notification: Notification) { write("inactive") }
    @objc func clicked() { write("click") }
    func controlTextDidChange(_ obj: Notification) { write("text \(field.stringValue)") }
}

let app = NSApplication.shared
let delegate = Fixture()
app.delegate = delegate
app.setActivationPolicy(.regular)
app.run()
