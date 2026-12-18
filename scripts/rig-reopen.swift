// #1028: does to one running app what a click on its Dock icon does: activates it, then sends it
// the reopen Apple Event (kAEReopenApplication), which AppKit hands to the app's
// applicationShouldHandleReopen (Tauri's RunEvent::Reopen). The end-to-end run
// (scripts/rig-e2e.sh) uses it to reach the app's reopen path on a GitHub-hosted Mac.
//
//   rig-reopen <pid>
//
//   swiftc -O scripts/rig-reopen.swift -o rig-reopen
//
// It targets the pid it is given and nothing else. It is not part of any product.

import AppKit

let args = CommandLine.arguments
guard args.count == 2, let pid = pid_t(args[1]), pid > 0 else {
    FileHandle.standardError.write("usage: rig-reopen <pid>\n".data(using: .utf8)!)
    exit(64)
}
guard let app = NSRunningApplication(processIdentifier: pid) else {
    FileHandle.standardError.write("rig-reopen: no running app with pid \(pid)\n".data(using: .utf8)!)
    exit(1)
}
app.activate()
let event = NSAppleEventDescriptor(
    eventClass: AEEventClass(kCoreEventClass),
    eventID: AEEventID(kAEReopenApplication),
    targetDescriptor: NSAppleEventDescriptor(processIdentifier: pid),
    returnID: AEReturnID(kAutoGenerateReturnID),
    transactionID: AETransactionID(kAnyTransactionID)
)
do {
    _ = try event.sendEvent(options: [.noReply], timeout: 5)
} catch {
    FileHandle.standardError.write("rig-reopen: the reopen event was not sent: \(error)\n".data(using: .utf8)!)
    exit(1)
}
