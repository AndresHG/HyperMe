// #1559: the helper that asks whether a click or a key is lost when HyperMe's key filter goes. While
// the quick panel or a card is open, an active event tap takes the keys it answers to
// (crates/hyperme-platform/src/card_keys/macos.rs). Removed straight after it handled a key, it took
// with it whatever macOS had waiting behind that key: about half of the clicks sent within 0.8 ms (run
// 51794621274). The filter is HyperMe's own, in crates/hyperme-platform/examples/card_keys_hold.rs.
//
//   key-filter <out.tsv> <rounds per gap> <card_keys_hold>
//
// Each round holds Escape and sends, close behind the key that ends the filter:
//   release, press    the mouse button's release or press, behind Escape's key-up
//   key               another key's release (F18), behind Escape's key-up
//   typed             the button's release, behind a key the panel does not take (F17), which ends
//                     the filter as typing does
// and says `taken` or `lost`: whether the system had it 1 s later. A round starts about 0.3 s after the
// one before, when the filter before it is on its way out. Then, `after`: Escape for the filter
// must not reach other apps, neither its press nor its release, and an Escape 5 ms later must
// reach them whole. And `again`: a filter made at once behind the last one takes its Escape, 5 ms
// later and once the last one is removed.
//
// A round of these two that is not clean goes on listening for up to 3 s after its result is settled,
// and says in its last columns what came of the press it missed. Its result stays as it was.
//
// It posts input, so it refuses to run anywhere but a GitHub-hosted macOS runner (AC-27), with the
// checks of rig/probe/guard.sh. It is not part of any product.
import AppKit

let env = ProcessInfo.processInfo.environment
guard env["GITHUB_ACTIONS"] == "true", env["RUNNER_ENVIRONMENT"] == "github-hosted",
      NSUserName() == "runner", env["ImageOS"]?.hasPrefix("macos") == true else {
    FileHandle.standardError.write(Data("REFUSED: the key filter helper runs only on a GitHub-hosted macOS runner; it posts input and starts nothing here\n".utf8))
    exit(2)
}

/// Lets go of what a round may hold, once there are rounds.
var letGo: () -> Void = {}
func fail(_ why: String) -> Never {
    letGo()
    FileHandle.standardError.write(Data("key-filter: \(why)\n".utf8))
    exit(1)
}
let args = CommandLine.arguments
guard args.count == 4, let perGap = Int(args[2]) else { fail("usage: key-filter OUT.TSV ROUNDS CARD_KEYS_HOLD") }
func now() -> UInt64 { clock_gettime_nsec_np(CLOCK_UPTIME_RAW) }
let ESCAPE: CGKeyCode = 53
let F17: CGKeyCode = 64
let F18: CGKeyCode = 79
/// Microseconds from the key that ends the filter to what comes behind it.
let GAPS: [UInt64] = [0, 150, 300, 450, 600, 800]
let KINDS = ["release", "press", "key", "typed"]
let AFTER_ROUNDS = 8
/// What the filter's process says when its filter took Escape.
let TOOK = "event Key(Escape)"
// A filter's process that died is a failed answer, not the end of this one.
signal(SIGPIPE, SIG_IGN)

/// The filter's process, spoken to line by line.
final class Holder {
    let process = Process()
    let input = Pipe()
    let output = Pipe()
    var lines: [String] = []
    /// What a filter said: the `make` it came from, and when the filter said it, its process printed it
    /// and it was read here.
    struct Said { let n: Int, what: String, took: UInt64, printed: UInt64, read: UInt64 }
    private var log: [Said] = []
    /// How often `make` was said, and when the last filter was about to be stored.
    private(set) var makes = 0
    private(set) var stored: UInt64 = 0
    var rest = Data()
    let lock = NSCondition()
    init(_ path: String) {
        process.executableURL = URL(fileURLWithPath: path)
        process.standardInput = input
        process.standardOutput = output
        output.fileHandleForReading.readabilityHandler = { [self] handle in
            let data = handle.availableData
            if data.isEmpty { handle.readabilityHandler = nil; return }
            rest.append(data)
            while let end = rest.firstIndex(of: 10) {
                let line = String(decoding: rest[rest.startIndex..<end], as: UTF8.self)
                rest = Data(rest[(end + 1)...])
                let cells = line.components(separatedBy: "\t")
                lock.lock()
                if cells.count == 4, let n = Int(cells[1]), let took = UInt64(cells[2]), let printed = UInt64(cells[3]) {
                    log.append(Said(n: n, what: cells[0], took: took, printed: printed, read: now()))
                }
                if cells.count == 2, cells[0] == "made", let at = UInt64(cells[1]) { stored = at }
                lines.append(cells[0]); lock.broadcast(); lock.unlock()
            }
        }
        do { try process.run() } catch { fail("could not start \(path): \(error)") }
    }
    func say(_ line: String) { try? input.fileHandleForWriting.write(contentsOf: Data((line + "\n").utf8)) }
    /// Every line up to the first that starts with one of `ends`; it must come in 8 s.
    func hear(_ ends: [String]) -> [String] {
        let limit = Date(timeIntervalSinceNow: 8)
        lock.lock()
        defer { lock.unlock() }
        while true {
            if let at = lines.firstIndex(where: { line in ends.contains { line.hasPrefix($0) } }) {
                let heard = Array(lines[...at])
                lines.removeSubrange(...at)
                return heard
            }
            if !lock.wait(until: limit) { fail("no answer from the filter's process: \(ends)") }
        }
    }
    /// Holds Escape; what it said when it could not.
    func make() -> String? {
        makes += 1
        say("make")
        let answer = hear(["made", "refused"]).last ?? ""
        return answer == "made" ? nil : answer
    }
    /// Lets go of whatever is left; what it said since `make`.
    func end() -> String {
        say("end")
        return hear(["gone"]).filter { $0 != "gone" }.joined(separator: "; ")
    }
    /// What `end` would answer, with the filter left as it is.
    func look() -> String {
        say("look")
        return hear(["looked"]).filter { $0 != "looked" }.joined(separator: "; ")
    }
    /// It said just this since `make`, and nothing else so far.
    func saidOnly(_ line: String) -> Bool { lock.lock(); defer { lock.unlock() }; return lines == [line] }
    /// The first Escape the filter of the `n`th `make` reported.
    func escape(_ n: Int) -> Said? { lock.lock(); defer { lock.unlock() }; return log.first { $0.n == n && $0.what == TOOK } }
}

let source = CGEventSource(stateID: .hidSystemState)
let states: [CGEventSourceStateID] = [.hidSystemState, .combinedSessionState]
func button(_ down: Bool) -> Bool { states.allSatisfy { CGEventSource.buttonState($0, button: .left) == down } }
func key(_ down: Bool) -> Bool { states.allSatisfy { CGEventSource.keyState($0, key: F18) == down } }
func until(_ ms: Int, _ yes: () -> Bool) -> Bool {
    let end = now() + UInt64(ms) * 1_000_000
    while now() < end { if yes() { return true }; usleep(2_000) }
    return yes()
}
/// `mark` tells this helper's own Escapes apart in `seen`.
func postKey(_ code: CGKeyCode, _ down: Bool, mark: Int64 = 0) {
    let event = CGEvent(keyboardEventSource: source, virtualKey: code, keyDown: down)
    event?.flags = []
    event?.setIntegerValueField(.eventSourceUserData, value: mark)
    event?.post(tap: .cghidEventTap)
}
func postMouse(_ type: CGEventType, _ at: CGPoint) {
    CGEvent(mouseEventSource: source, mouseType: type, mouseCursorPosition: at, mouseButton: .left)?.post(tap: .cghidEventTap)
}

/// The Escapes that got past every filter, as the app in front would get them: "1 down", "2 up", …
var seen: [String] = []
let seenLock = NSLock()
/// When each of them was last seen.
var seenAt: [String: UInt64] = [:]
func takeSeen() -> [String] { seenLock.lock(); defer { seen = []; seenLock.unlock() }; return seen }

/// One round: what the system had of it 1 s later, what was said, and the ms it took to arrive.
func oneRound(_ kind: String, _ gap: UInt64, _ holder: Holder, _ at: CGPoint) -> (String, String, String) {
    func reads(_ down: Bool) -> Bool { kind == "key" ? key(down) : button(down) }
    func send(_ down: Bool) {
        if kind == "key" { postKey(F18, down) } else { postMouse(down ? .leftMouseDown : .leftMouseUp, at) }
    }
    var result = "taken"
    postMouse(.mouseMoved, at)
    if !until(1_000, { button(false) && key(false) }) { result = "left out: not up before the round" }
    // Down before the filter is made: F18 would end it, as any key it does not take.
    if kind != "press" {
        send(true)
        if !until(1_000, { reads(true) }) { result = "left out: the press was not taken" }
    }
    if let refused = holder.make() { result = "left out: \(refused)" }
    usleep(100_000)
    let last = kind == "typed" ? F17 : ESCAPE
    if kind != "typed" { postKey(ESCAPE, true); usleep(60_000) }
    let ended = now()
    postKey(last, kind == "typed")
    while now() < ended + gap * 1_000 {}
    let sent = now()
    send(kind == "press")
    let arrived = until(1_000, { reads(kind == "press") })
    let wait = arrived ? String((now() - sent) / 1_000_000) : "-"
    if !arrived, result == "taken" { result = "lost" }
    if kind == "typed" { postKey(F17, false) }
    usleep(20_000)
    let said = holder.end()
    // Typing ends the filter with `Released`; otherwise it must have taken Escape.
    if said != (kind == "typed" ? "event Released" : TOOK) { result = "left out: the filter said '\(said)'" }
    // The next round starts with everything up, whatever this one did.
    if kind == "press" { send(false) }
    var more = 0
    while !until(200, { reads(false) }), more < 5 { more += 1; send(false) }
    return (result, more > 0 ? "let go by \(more) more" : "", wait)
}

/// What came of the press `mark`, posted at `posted`, in the 3 s after its round's result was settled: by
/// the filter of the `n`th `make` or behind the filters, or never; the ms from its post until it was
/// there and until the filter's report was read; and whether the helper may have dropped the filter.
func arrival(_ holder: Holder, _ n: Int, _ mark: Int, _ posted: UInt64, _ raced: () -> Bool = { false }) -> [String] {
    func behind() -> UInt64? { seenLock.lock(); defer { seenLock.unlock() }; return seenAt["\(mark) down"].flatMap { $0 >= posted ? $0 : nil } }
    func ms(_ at: UInt64) -> String { String((at - posted) / 1_000_000) }
    _ = until(3_000) { holder.escape(n).map { $0.took >= posted } ?? false || behind() != nil }
    let race = raced() ? "yes" : "-"
    if let said = holder.escape(n), said.took >= posted { return ["filter", ms(said.took), ms(said.read), race] }
    if let at = behind() { return ["behind", ms(at), "-", race] }
    return ["never", "-", "-", race]
}

/// Escape for the filter, then one 5 ms after it: what the app in front would get, and for a round that
/// is not clean what came of the press it missed.
func afterRound(_ holder: Holder) -> (String, String, [String]) {
    if let refused = holder.make() { return ("left out: \(refused)", "", []) }
    usleep(100_000)
    _ = takeSeen()
    let first = now()
    postKey(ESCAPE, true, mark: 1); usleep(60_000); postKey(ESCAPE, false, mark: 1)
    usleep(5_000)
    let second = now()
    postKey(ESCAPE, true, mark: 2); usleep(20_000); postKey(ESCAPE, false, mark: 2)
    usleep(300_000)
    let got = takeSeen()
    let all = got == ["2 down", "2 up"]
    // A clean round ends its filter at once; any other is judged first, with the filter still there.
    let clean = all && holder.saidOnly(TOOK)
    let said = clean ? holder.end() : holder.look()
    defer { if !clean { _ = holder.end() } }
    if said != TOOK { return ("left out: the filter said '\(said)'", "", arrival(holder, holder.makes, 1, first)) }
    if got.contains(where: { $0.hasPrefix("1") }) { return ("leaked", got.joined(separator: ", "), arrival(holder, holder.makes, 1, first)) }
    return all ? ("clean", got.joined(separator: ", "), []) : ("swallowed", got.joined(separator: ", "), arrival(holder, holder.makes, 2, second))
}

/// A filter made at once behind one that Escape ended: it must take its own Escape `wait` ms later.
func againRound(_ holder: Holder, _ wait: UInt32) -> (String, String, [String]) {
    if let refused = holder.make() { return ("left out: \(refused)", "", []) }
    let one = holder.makes
    usleep(100_000)
    _ = takeSeen()
    postKey(ESCAPE, true, mark: 1); usleep(60_000); postKey(ESCAPE, false, mark: 1)
    if let refused = holder.make() { return ("left out: \(refused)", "", []) }
    usleep(wait * 1_000)
    let second = now()
    postKey(ESCAPE, true, mark: 2); usleep(60_000); postKey(ESCAPE, false, mark: 2)
    usleep(300_000)
    let got = takeSeen()
    let clean = got.isEmpty && holder.saidOnly(TOOK)
    let said = clean ? holder.end() : holder.look()
    defer { if !clean { _ = holder.end() } }
    if got.isEmpty && said == TOOK { return ("clean", said, []) }
    // The first filter's report, handled once the second one was stored, may have dropped the second.
    let came = arrival(holder, holder.makes, 2, second) { holder.escape(one).map { $0.printed > holder.stored } ?? false }
    return got.isEmpty ? ("not taken", said, came) : ("leaked", got.joined(separator: ", "), came)
}

func rounds(_ at: CGPoint) {
    letGo = {
        postMouse(.leftMouseUp, at)
        for code in [F17, F18, ESCAPE] { postKey(code, false) }
        // macOS drops an event whose sender has ended (#1221).
        usleep(700_000)
    }
    guard FileManager.default.createFile(atPath: args[1], contents: nil), let file = FileHandle(forWritingAtPath: args[1]) else {
        fail("cannot write \(args[1])")
    }
    func row(_ cells: [String]) { file.write(Data((cells.joined(separator: "\t") + "\n").utf8)) }
    row(["kind", "gap us", "result", "said", "wait ms", "came by", "came ms", "read ms", "helper race"])
    let holder = Holder(args[3])
    for _ in 0..<perGap {
        for gap in GAPS {
            for kind in KINDS.shuffled() {
                let (result, said, wait) = oneRound(kind, gap, holder, at)
                row([kind, String(gap), result, said, wait])
            }
        }
    }
    // Listens only, behind every other filter, and only now: it is not there in the rounds above.
    let callback: CGEventTapCallBack = { _, type, event, _ in
        let mark = event.getIntegerValueField(.eventSourceUserData)
        if event.getIntegerValueField(.keyboardEventKeycode) == Int64(ESCAPE), mark == 1 || mark == 2 {
            seenLock.lock(); let name = "\(mark) \(type == .keyDown ? "down" : "up")"; seen.append(name); seenAt[name] = now(); seenLock.unlock()
        }
        return Unmanaged.passUnretained(event)
    }
    let mask: CGEventMask = (1 << CGEventType.keyDown.rawValue) | (1 << CGEventType.keyUp.rawValue)
    guard let port = CGEvent.tapCreate(tap: .cgSessionEventTap, place: .tailAppendEventTap, options: .listenOnly,
                                       eventsOfInterest: mask, callback: callback, userInfo: nil) else { fail("cannot listen") }
    CFRunLoopAddSource(CFRunLoopGetMain(), CFMachPortCreateRunLoopSource(nil, port, 0), .commonModes)
    CGEvent.tapEnable(tap: port, enable: true)
    usleep(200_000)
    for _ in 0..<AFTER_ROUNDS {
        let (result, said, came) = afterRound(holder)
        row(["after", "-", result, said, "-"] + came)
    }
    // The last filter is removed 300 ms after its key: an Escape before that, and one after.
    for i in 0..<AFTER_ROUNDS {
        let (result, said, came) = againRound(holder, i % 2 == 0 ? 5 : 400)
        row(["again", "-", result, said, "-"] + came)
    }
}

let app = NSApplication.shared
app.setActivationPolicy(.accessory)
// The clicks land on a small panel of its own that never takes the front.
let panel = NSPanel(contentRect: NSRect(x: 200, y: 200, width: 200, height: 120), styleMask: [.borderless, .nonactivatingPanel],
                    backing: .buffered, defer: false)
panel.level = .floating
panel.isMovable = false
panel.hidesOnDeactivate = false
panel.orderFrontRegardless()
// Quartz's y runs down from the first screen's top.
let at = CGPoint(x: 300, y: (NSScreen.screens.first?.frame.height ?? 0) - 260)
Thread {
    usleep(1_000_000)
    rounds(at)
    exit(0)
}.start()
app.run()
