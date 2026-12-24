// Issue 507: what macOS does with a downloaded program that nobody has agreed to open yet, when an
// app starts it. Used by rig/probe/run-downloaded.sh, on a GitHub-hosted Mac only.
//
//   downloaded start WAY SECONDS DIR PROGRAM ARG...   start it, end it after SECONDS, say how it went
//   downloaded question FILE [BUTTON]                 what macOS asks on the screen; press BUTTON
//
// WAY is `ordinary` or `own`, the two ways to start it that may differ in whether macOS asks.

import AppKit
import ApplicationServices

let env = ProcessInfo.processInfo.environment
// The two checks of rig/probe/guard.sh.
guard env["GITHUB_ACTIONS"] == "true", env["RUNNER_ENVIRONMENT"] == "github-hosted",
      NSUserName() == "runner", env["ImageOS"]?.hasPrefix("macos") == true else {
    FileHandle.standardError.write("REFUSED: runs only on a GitHub-hosted macOS runner\n".data(using: .utf8)!)
    exit(2)
}

func write(_ answer: [String: Any], to path: String) {
    let data = try! JSONSerialization.data(withJSONObject: answer, options: [.sortedKeys])
    try! data.write(to: URL(fileURLWithPath: path), options: .atomic)
}

func now() -> Double { Double(DispatchTime.now().uptimeNanoseconds) / 1e9 }

func start(_ way: String, _ limit: Double, _ dir: String, _ command: [String]) {
    var answer: [String: Any] = ["way": way]
    defer { write(answer, to: dir + "/app.json") }
    var attributes: posix_spawnattr_t?
    var files: posix_spawn_file_actions_t?
    posix_spawnattr_init(&attributes)
    posix_spawn_file_actions_init(&files)
    // A group of its own, so the whole of it can be ended, and held until it is told to go on.
    posix_spawnattr_setflags(&attributes, Int16(POSIX_SPAWN_SETPGROUP | POSIX_SPAWN_START_SUSPENDED | POSIX_SPAWN_CLOEXEC_DEFAULT))
    posix_spawnattr_setpgroup(&attributes, 0)
    posix_spawn_file_actions_addopen(&files, 0, "/dev/null", O_RDONLY, 0)
    posix_spawn_file_actions_addopen(&files, 1, dir + "/output.txt", O_WRONLY | O_CREAT | O_TRUNC, 0o644)
    posix_spawn_file_actions_addopen(&files, 2, dir + "/errors.txt", O_WRONLY | O_CREAT | O_TRUNC, 0o644)
    if way == "own" {
        typealias Call = @convention(c) (UnsafeMutablePointer<posix_spawnattr_t?>, Int32) -> Int32
        guard let found = dlsym(UnsafeMutableRawPointer(bitPattern: -2), "responsibility_spawnattrs_setdisclaim") else {
            answer["error"] = "this macOS has no way to do it"
            return
        }
        let failed = unsafeBitCast(found, to: Call.self)(&attributes, 1)
        guard failed == 0 else { answer["error"] = "refused: \(failed)"; return }
    }
    var arguments: [UnsafeMutablePointer<CChar>?] = command.map { strdup($0) } + [nil]
    var pid: pid_t = 0
    let began = now()
    let failed = posix_spawn(&pid, command[0], &files, &attributes, &arguments, environ)
    answer["start_ms"] = Int((now() - began) * 1000)
    guard failed == 0 else { answer["error"] = String(cString: strerror(failed)); return }
    kill(pid, SIGCONT)

    var status: Int32 = 0
    /// Whether it ended before `time`.
    func ended(by time: Double) -> Bool {
        while now() < time {
            if waitpid(pid, &status, WNOHANG) == pid { return true }
            usleep(20_000)
        }
        return false
    }
    // At its limit it is asked to end, and made to 2 seconds later.
    var how = "by itself"
    if !ended(by: began + limit) {
        how = "asked at the limit"
        let asked = now()
        kill(-pid, SIGTERM)
        if !ended(by: asked + 2) {
            how = "made to, after the limit"
            kill(-pid, SIGKILL)
            if !ended(by: now() + 10) { how = "still there 10 seconds after SIGKILL" }
        }
        answer["ending_ms"] = Int((now() - asked) * 1000)
    }
    answer["how"] = how
    answer["after_ms"] = Int((now() - began) * 1000)
    // One that is still there has no status.
    answer["status"] = how.hasPrefix("still") ? "no end" : status & 0x7f == 0 ? "exit \((status >> 8) & 0xff)" : "signal \(status & 0x7f)"
    answer["group_left"] = kill(-pid, 0) == 0
}

/// macOS's question is a window of this process of the system.
func question(_ file: String, _ button: String?) {
    let agent = NSWorkspace.shared.runningApplications.first { $0.executableURL?.lastPathComponent == "CoreServicesUIAgent" }
    var texts: [String] = [], buttons: [String: AXUIElement] = [:], failures: [Int32] = []
    func value(_ element: AXUIElement, _ name: String) -> CFTypeRef? {
        var found: CFTypeRef?
        let error = AXUIElementCopyAttributeValue(element, name as CFString, &found)
        // An element may lack an attribute; anything else is a question that was not read.
        if ![.success, .noValue, .attributeUnsupported].contains(error) { failures.append(error.rawValue) }
        return found
    }
    func walk(_ element: AXUIElement, _ depth: Int) {
        let role = value(element, kAXRoleAttribute) as? String
        if role == kAXStaticTextRole, let text = value(element, kAXValueAttribute) as? String { texts.append(text) }
        if role == kAXButtonRole, let title = value(element, kAXTitleAttribute) as? String, !title.isEmpty { buttons[title] = element }
        guard depth < 12, let below = value(element, kAXChildrenAttribute) as? [AXUIElement] else { return }
        below.forEach { walk($0, depth + 1) }
    }
    var windows = 0
    if let agent {
        let app = AXUIElementCreateApplication(agent.processIdentifier)
        windows = (value(app, kAXWindowsAttribute) as? [AXUIElement])?.count ?? 0
        walk(app, 0)
    }
    // With no such process there is no question.
    let read = AXIsProcessTrusted() && failures.isEmpty
    var answer: [String: Any] = ["process": agent != nil, "read": read, "failures": failures, "windows": windows,
                                 "texts": texts, "buttons": buttons.keys.sorted()]
    if let button {
        answer["pressed"] = buttons[button].map { "\(button): \(AXUIElementPerformAction($0, kAXPressAction as CFString).rawValue)" } ?? "no \(button) button"
    }
    write(answer, to: file)
}

let words = Array(CommandLine.arguments.dropFirst())
switch words.first {
case "start" where words.count >= 5: start(words[1], Double(words[2])!, words[3], Array(words[4...]))
case "question" where words.count >= 2: question(words[1], words.count > 2 ? words[2] : nil)
default: exit(64)
}
