// Spec 1049, slice 1 (section 9, "Reading the native panel"): the accessibility reader. The end
// to end driver reads web pages through WebDriver, which cannot see a native window; this reads a
// window of another app by its accessibility tree, as a screen reader does, and prints one JSON
// line per element: what it says and the state of each row.
//
//   reader trust                       {"ax_trusted": …}: whether this process may read others
//   reader tree PID [--window TITLE]   every element of that app's windows (or of the one whose
//                                      title is TITLE), depth first, one JSON line each:
//                                      depth, role, subrole, id (AXIdentifier), title, label
//                                      (AXDescription), value, selected, enabled, focused, frame
//                                      (global, top-left points); a field the element does not
//                                      have is left out. Exits 1, with one {"error": …} line,
//                                      when it may not read or finds no such window.
//   reader menu PID [--choose TITLE]   the menu that app shows now (a ⋯ menu popped up, spec 1049
//                                      slice 3), as `tree` prints it: the AXMenu among the app's
//                                      children and its items. With --choose, presses the item of
//                                      that title, as a click on it does, and prints {"chose": …}.
//                                      Exits 1, with one {"error": …} line, when no menu is open
//                                      or it has no such item.
//   reader tray PID [--choose TITLE]   the app's menu-bar icon (AXExtrasMenuBar, #1261), as `tree`
//                                      prints it, and under it its menu and items while it is
//                                      open: Tauri's tray attaches the menu only while it shows,
//                                      so before its first opening it reads as the icon alone,
//                                      whose frame is where to click. Closed again, macOS may
//                                      still list it and its items, at a size of 0. With --choose, presses that item of the
//                                      open menu and prints {"chose": …}. Exits 1, with one
//                                      {"error": …} line, when there is no icon or no such item.
//   reader fixture LOG                 opens the reader's own fixture window, whose tree is known,
//                                      and writes `ready pid=<pid>` to LOG (rig/probe/test-reader.sh);
//                                      once LOG.menu exists it pops up a menu (Alpha, Beta) and
//                                      writes `chose <title>` to LOG when an item is chosen;
//                                      once LOG.tray exists, its menu-bar icon's menu opens (Can,
//                                      and Cannot, which is greyed out)
//
//   swiftc -O rig/probe/Reader.swift -o reader
//
// `tree` only reads, but `fixture` opens a window, so the whole tool runs only on a GitHub-hosted
// macOS runner (the checks of rig/probe/guard.sh), as the probe does. What the lines mean for the
// panel (which tab is shown, the rows in order) is decided by scripts/rig-e2e-lib.sh
// (`panel_tabs_verdict`), tested offline on recorded lines.

import AppKit
import ApplicationServices

let env = ProcessInfo.processInfo.environment
// Two independent checks (rig/probe/guard.sh): the variables, and the machine. NSUserName reads
// the login user from the system, so exporting variables on a person's Mac does not pass.
guard env["GITHUB_ACTIONS"] == "true", env["RUNNER_ENVIRONMENT"] == "github-hosted",
      NSUserName() == "runner", env["ImageOS"]?.hasPrefix("macos") == true else {
    FileHandle.standardError.write("REFUSED: the accessibility reader runs only on a GitHub-hosted macOS runner\n".data(using: .utf8)!)
    exit(2)
}

func usage() -> Never {
    FileHandle.standardError.write("usage: reader trust | tree PID [--window TITLE] | menu PID [--choose TITLE] | tray PID [--choose TITLE] | fixture LOG\n".data(using: .utf8)!)
    exit(64)
}

func line(_ fields: [String: Any]) {
    let data = try! JSONSerialization.data(withJSONObject: fields, options: [.sortedKeys])
    FileHandle.standardOutput.write(data + "\n".data(using: .utf8)!)
}

func fail(_ why: String, _ more: [String: Any] = [:]) -> Never {
    line(more.merging(["error": why]) { a, _ in a })
    exit(1)
}

func attribute(_ element: AXUIElement, _ name: String) -> CFTypeRef? {
    var value: CFTypeRef?
    guard AXUIElementCopyAttributeValue(element, name as CFString, &value) == .success else { return nil }
    return value
}

func string(_ element: AXUIElement, _ name: String) -> String? {
    attribute(element, name) as? String
}

/// A value as JSON takes it: text, a number or a flag; other kinds (an element, a range) are left out.
func plain(_ value: CFTypeRef?) -> Any? {
    switch value {
    case let s as String: return s
    case let n as NSNumber: return n
    default: return nil
    }
}

func frame(_ element: AXUIElement) -> [Double]? {
    guard let p = attribute(element, kAXPositionAttribute), let s = attribute(element, kAXSizeAttribute),
          CFGetTypeID(p) == AXValueGetTypeID(), CFGetTypeID(s) == AXValueGetTypeID() else { return nil }
    var origin = CGPoint.zero, size = CGSize.zero
    AXValueGetValue(p as! AXValue, .cgPoint, &origin)
    AXValueGetValue(s as! AXValue, .cgSize, &size)
    return [origin.x, origin.y, size.width, size.height].map { (Double($0) * 10).rounded() / 10 }
}

// A panel holds tens of elements; the limits only stop a runaway tree.
let maxDepth = 40
let maxElements = 5000
var printed = 0

func walk(_ element: AXUIElement, _ depth: Int) {
    guard depth <= maxDepth, printed < maxElements else { return }
    var fields: [String: Any] = ["depth": depth]
    fields["role"] = string(element, kAXRoleAttribute)
    fields["subrole"] = string(element, kAXSubroleAttribute)
    fields["id"] = string(element, kAXIdentifierAttribute)
    fields["title"] = string(element, kAXTitleAttribute)
    fields["label"] = string(element, kAXDescriptionAttribute)
    fields["value"] = plain(attribute(element, kAXValueAttribute))
    fields["selected"] = plain(attribute(element, kAXSelectedAttribute))
    fields["enabled"] = plain(attribute(element, kAXEnabledAttribute))
    fields["focused"] = plain(attribute(element, kAXFocusedAttribute))
    fields["frame"] = frame(element)
    line(fields)
    printed += 1
    for child in (attribute(element, kAXChildrenAttribute) as? [AXUIElement]) ?? [] {
        walk(child, depth + 1)
    }
}

/// The menu `pid` shows now (spec 1049 slice 3): where AppKit puts a popped-up menu differs, so
/// the app's own children come first, then its focused element and the trees under its windows.
/// The menu bar is skipped, since its menus are not the one popped up.
func openMenu(_ pid: pid_t) -> AXUIElement? {
    let app = AXUIElementCreateApplication(pid)
    var queue = (attribute(app, kAXChildrenAttribute) as? [AXUIElement]) ?? []
    if let focused = attribute(app, kAXFocusedUIElementAttribute) {
        queue.insert(focused as! AXUIElement, at: 0)
    }
    var seen = 0
    while !queue.isEmpty, seen < 3000 {
        let element = queue.removeFirst()
        seen += 1
        let role = string(element, kAXRoleAttribute)
        if role == kAXMenuRole { return element }
        if role == kAXMenuBarRole { continue }
        queue += (attribute(element, kAXChildrenAttribute) as? [AXUIElement]) ?? []
    }
    return nil
}

/// Whether `element` has a size: a closed menu-bar menu stays listed at 0 by 0 (#1261).
func onScreen(_ element: AXUIElement) -> Bool {
    var size = CGSize.zero
    guard let value = attribute(element, kAXSizeAttribute) else { return false }
    return AXValueGetValue(value as! AXValue, .cgSize, &size) && size.width > 0 && size.height > 0
}

/// Presses the item of `menu` titled `title`, as a click on it does; prints what it chose.
func choose(_ title: String, in menu: AXUIElement) {
    let items = (attribute(menu, kAXChildrenAttribute) as? [AXUIElement]) ?? []
    guard let item = items.first(where: { string($0, kAXTitleAttribute) == title }) else {
        fail("the menu has no item \(title)", ["items": items.map { string($0, kAXTitleAttribute) ?? "" }])
    }
    let result = AXUIElementPerformAction(item, kAXPressAction as CFString)
    guard result == .success else { fail("the press was refused", ["code": Int(result.rawValue)]) }
    line(["chose": title])
}

let args = Array(CommandLine.arguments.dropFirst())

switch args.first {
case "trust":
    guard args.count == 1 else { usage() }
    line(["command": "trust", "ax_trusted": AXIsProcessTrusted()])

case "tree":
    guard args.count == 2 || (args.count == 4 && args[2] == "--window"), let pid = pid_t(args[1]) else { usage() }
    let title = args.count == 4 ? args[3] : nil
    guard AXIsProcessTrusted() else { fail("this process may not use accessibility", ["ax_trusted": false]) }
    let windows = (attribute(AXUIElementCreateApplication(pid), kAXWindowsAttribute) as? [AXUIElement]) ?? []
    let chosen = windows.filter { title == nil || string($0, kAXTitleAttribute) == title }
    guard !chosen.isEmpty else {
        fail(title.map { "no window titled \($0)" } ?? "the app has no window",
             ["pid": Int(pid), "windows": windows.map { string($0, kAXTitleAttribute) ?? "" }])
    }
    for window in chosen { walk(window, 0) }

case "menu":
    guard args.count == 2 || (args.count == 4 && args[2] == "--choose"), let pid = pid_t(args[1]) else { usage() }
    guard AXIsProcessTrusted() else { fail("this process may not use accessibility", ["ax_trusted": false]) }
    guard let menu = openMenu(pid) else {
        let app = AXUIElementCreateApplication(pid)
        let roles = ((attribute(app, kAXChildrenAttribute) as? [AXUIElement]) ?? []).map { string($0, kAXRoleAttribute) ?? "" }
        fail("no menu is open", ["pid": Int(pid), "app_children": roles])
    }
    if args.count == 2 {
        walk(menu, 0)
    } else {
        choose(args[3], in: menu)
    }

case "tray":
    guard args.count == 2 || (args.count == 4 && args[2] == "--choose"), let pid = pid_t(args[1]) else { usage() }
    guard AXIsProcessTrusted() else { fail("this process may not use accessibility", ["ax_trusted": false]) }
    let extras = attribute(AXUIElementCreateApplication(pid), kAXExtrasMenuBarAttribute)
    let icons = extras.flatMap { attribute($0 as! AXUIElement, kAXChildrenAttribute) as? [AXUIElement] } ?? []
    guard let icon = icons.first else { fail("the app has no menu-bar icon", ["pid": Int(pid)]) }
    if args.count == 2 {
        walk(icon, 0)
    } else {
        let menus = ((attribute(icon, kAXChildrenAttribute) as? [AXUIElement]) ?? [])
            .filter { string($0, kAXRoleAttribute) == kAXMenuRole && onScreen($0) }
        guard let menu = menus.first else { fail("the menu-bar menu is not open", ["pid": Int(pid)]) }
        choose(args[3], in: menu)
    }

case "fixture":
    // The fixture's tree, which rig/probe/test-reader.sh expects: a window titled "Reader
    // fixture" holding three tab buttons (To do on), two rows (the first selected) and a field.
    guard args.count == 2 else { usage() }
    let logPath = args[1]
    FileManager.default.createFile(atPath: logPath, contents: nil)

    final class Row: NSView {
        var picked = false
        override func isAccessibilityElement() -> Bool { true }
        override func accessibilityRole() -> NSAccessibility.Role? { .row }
        override func isAccessibilitySelected() -> Bool { picked }
    }

    // Spec 1049 AC-10a, Q-8: a row built as the panel's rows are (QuickPanelRowView: a group, set
    // with setters, its selection from `isAccessibilitySelected`), drawn selected; a reader in
    // another process must read it selected, as the live job's checks of the highlight do.
    final class PanelRow: NSView {
        override func isAccessibilitySelected() -> Bool { true }
    }

    final class Delegate: NSObject, NSApplicationDelegate {
        var window: NSWindow!
        var icon: NSStatusItem!
        let log: String
        init(log: String) { self.log = log }

        func applicationDidFinishLaunching(_ notification: Notification) {
            window = NSWindow(contentRect: NSRect(x: 300, y: 300, width: 360, height: 240),
                              styleMask: [.titled], backing: .buffered, defer: false)
            window.title = "Reader fixture"
            let content = NSView(frame: window.contentLayoutRect)
            window.contentView = content
            for (i, (id, name)) in [("tab:todo", "To do"), ("tab:chat", "Chat"), ("tab:dictations", "Dictations")].enumerated() {
                let tab = NSButton(frame: NSRect(x: 20 + i * 110, y: 190, width: 100, height: 28))
                tab.setButtonType(.radio)
                tab.title = name
                tab.state = i == 0 ? .on : .off
                tab.setAccessibilityIdentifier(id)
                content.addSubview(tab)
            }
            for (i, (id, label)) in [("row:task:1", "Call the bank"), ("row:task:2", "Water the plants")].enumerated() {
                let row = Row(frame: NSRect(x: 20, y: 140 - i * 36, width: 320, height: 28))
                row.picked = i == 0
                row.setAccessibilityIdentifier(id)
                row.setAccessibilityLabel(label)
                content.addSubview(row)
            }
            let probe = PanelRow(frame: NSRect(x: 20, y: 64, width: 320, height: 20))
            probe.setAccessibilityElement(true)
            probe.setAccessibilityRole(.group)
            probe.setAccessibilityIdentifier("probe:panel-row")
            probe.setAccessibilityLabel("Panel row")
            content.addSubview(probe)
            let field = NSTextField(frame: NSRect(x: 20, y: 30, width: 320, height: 24))
            field.stringValue = "rig"
            field.setAccessibilityIdentifier("ask")
            content.addSubview(field)
            window.orderFront(nil)
            icon = NSStatusBar.system.statusItem(withLength: NSStatusItem.variableLength)
            icon.button?.title = "Rig"
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.5) { [self] in
                try? "ready pid=\(getpid())\n".write(toFile: log, atomically: true, encoding: .utf8)
            }
            // `reader tray`'s case (#1261): once LOG.tray exists, the icon's menu opens as Tauri's
            // tray opens it (tray-icon's on_tray_click): attached only while it shows.
            Timer.scheduledTimer(withTimeInterval: 0.2, repeats: true) { [self] timer in
                guard FileManager.default.fileExists(atPath: log + ".tray") else { return }
                timer.invalidate()
                let menu = NSMenu(title: "Rig")
                menu.autoenablesItems = false
                for (title, can) in [("Can", true), ("Cannot", false)] {
                    let item = NSMenuItem(title: title, action: #selector(chose(_:)), keyEquivalent: "")
                    item.target = self
                    item.isEnabled = can
                    menu.addItem(item)
                }
                icon.menu = menu
                icon.button?.performClick(nil)
                icon.menu = nil
            }
            // `reader menu`'s case: once LOG.menu exists, a menu pops up over the field, as the
            // panel's ⋯ menu does, and tracks until an item is chosen.
            Timer.scheduledTimer(withTimeInterval: 0.2, repeats: true) { [self] timer in
                guard FileManager.default.fileExists(atPath: log + ".menu") else { return }
                timer.invalidate()
                let menu = NSMenu(title: "More")
                for title in ["Alpha", "Beta"] {
                    menu.addItem(NSMenuItem(title: title, action: #selector(chose(_:)), keyEquivalent: ""))
                    menu.items.last?.target = self
                }
                note("menu up")
                let chosen = menu.popUp(positioning: nil, at: NSPoint(x: 20, y: 60), in: content)
                note("menu returned chosen=\(chosen)")
            }
        }

        func note(_ text: String) {
            if let handle = FileHandle(forWritingAtPath: log) {
                handle.seekToEndOfFile()
                handle.write("\(text)\n".data(using: .utf8)!)
            }
        }

        @objc func chose(_ item: NSMenuItem) {
            if let handle = FileHandle(forWritingAtPath: log) {
                handle.seekToEndOfFile()
                handle.write("chose \(item.title)\n".data(using: .utf8)!)
                handle.closeFile()
            }
        }
    }

    let app = NSApplication.shared
    let delegate = Delegate(log: logPath)
    app.delegate = delegate
    app.setActivationPolicy(.accessory)
    app.run()

default:
    usage()
}
