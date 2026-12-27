// Issue 1630: whether a program hears that the Mac is left, on a GitHub-hosted Mac runner. It listens
// to the four events HyperMe closes a meeting on (`presence::watch_leaving`), from a bare program
// started by the job's shell, as the live job starts the app. Opens no window and no stream.
// Each line is one JSON object; `tick`, once a second, has the clock that stops while the Mac sleeps
// (`up`) beside the one that goes on (`all`), so a real sleep shows as a jump between them.
//
//   leave SECONDS

import AppKit

let env = ProcessInfo.processInfo.environment
guard env["GITHUB_ACTIONS"] == "true", env["RUNNER_ENVIRONMENT"] == "github-hosted",
      NSUserName() == "runner", env["ImageOS"]?.hasPrefix("macos") == true else {
    FileHandle.standardError.write(Data("REFUSED: leave runs only on a GitHub-hosted macOS runner\n".utf8))
    exit(2)
}

func secs(_ clock: clockid_t) -> Double { (Double(clock_gettime_nsec_np(clock)) / 1e6).rounded() / 1e3 }
func emit(_ what: String) {
    print("{\"ev\":\"\(what)\",\"up\":\(secs(CLOCK_UPTIME_RAW)),\"all\":\(secs(CLOCK_MONOTONIC_RAW))}")
    fflush(stdout)
}

let app = NSApplication.shared
app.setActivationPolicy(.accessory)
let workspace = NSWorkspace.shared.notificationCenter
let distributed: NotificationCenter = DistributedNotificationCenter.default()
var kept: [NSObjectProtocol] = []
for (center, name, word) in [
    (workspace, NSWorkspace.willSleepNotification, "will_sleep"),
    (workspace, NSWorkspace.didWakeNotification, "did_wake"),
    (workspace, NSWorkspace.willPowerOffNotification, "will_power_off"),
    (workspace, NSWorkspace.sessionDidResignActiveNotification, "session_resigned"),
    (distributed, Notification.Name("com.apple.screenIsLocked"), "locked"),
    (distributed, Notification.Name("com.apple.screenIsUnlocked"), "unlocked"),
] {
    kept.append(center.addObserver(forName: name, object: nil, queue: .main) { _ in emit(word) })
}
Timer.scheduledTimer(withTimeInterval: 1, repeats: true) { _ in emit("tick") }
Timer.scheduledTimer(withTimeInterval: Double(CommandLine.arguments[1])!, repeats: false) { _ in
    emit("end")
    exit(0)
}
emit("listening")
app.run()
