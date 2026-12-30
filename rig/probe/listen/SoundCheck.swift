// Issue 1630: does macOS's recording of a program's sound go silent by itself on a physical Mac?
//   SoundCheck tone LOG                       plays a quiet tone until it is ended
//   SoundCheck look LOG                       says what kind of output there is, and starts nothing
//   SoundCheck listen LOG STOP PID MINUTES    records that one program, and says only numbers
// It can hear nothing but the tone's program: PID has to be this same program, and macOS is asked again what the
// recording holds. No microphone: it refuses an output device that has inputs. No sample is kept or written.
import AVFoundation
import CoreAudio
import CoreGraphics
import Foundation

let args = CommandLine.arguments
guard args.count > 2 else { exit(1) }
FileManager.default.createFile(atPath: args[2], contents: nil)
let file = FileHandle(forWritingAtPath: args[2])!, begun = DispatchTime.now().uptimeNanoseconds, writing = NSLock()
func since() -> Double { Double(DispatchTime.now().uptimeNanoseconds - begun) / 1e9 }
/// One line. Times are seconds from this program's start, never the hour.
func say(_ ev: String, _ more: [String: Any] = [:]) {
    var all = more; all["ev"] = ev; all["t"] = (since() * 1000).rounded() / 1000
    let line = try! JSONSerialization.data(withJSONObject: all, options: .sortedKeys) + Data("\n".utf8)
    writing.lock(); file.write(line); writing.unlock()
}
func stop(_ why: String) -> Never { say("not_measured", ["why": why]); say("end"); exit(3) }

let system = AudioObjectID(kAudioObjectSystemObject)
func at(_ s: AudioObjectPropertySelector, _ scope: AudioObjectPropertyScope = kAudioObjectPropertyScopeGlobal) -> AudioObjectPropertyAddress {
    .init(mSelector: s, mScope: scope, mElement: kAudioObjectPropertyElementMain)
}
func number<T>(_ id: AudioObjectID, _ s: AudioObjectPropertySelector, _ zero: T) -> T? {
    var a = at(s), v = zero, size = UInt32(MemoryLayout<T>.size)
    return AudioObjectGetPropertyData(id, &a, 0, nil, &size, &v) == noErr ? v : nil
}
func uid(_ id: AudioObjectID) -> String? {
    var a = at(kAudioDevicePropertyDeviceUID), size = UInt32(MemoryLayout<Unmanaged<CFString>?>.size), v: Unmanaged<CFString>?
    return AudioObjectGetPropertyData(id, &a, 0, nil, &size, &v) == noErr ? v?.takeRetainedValue() as String? : nil
}
func output() -> AudioObjectID { number(system, kAudioHardwarePropertyDefaultSystemOutputDevice, AudioObjectID(0)) ?? 0 }
func inputs(_ id: AudioObjectID) -> Int {
    var a = at(kAudioDevicePropertyStreams, kAudioObjectPropertyScopeInput), size: UInt32 = 0
    return AudioObjectGetPropertyDataSize(id, &a, 0, nil, &size) == noErr ? Int(size) / MemoryLayout<AudioObjectID>.size : -1
}
/// What kind of output it is and its rate. Never its name, which may be a person's.
func kind(_ id: AudioObjectID) -> [String: Any] {
    let t = number(id, kAudioDevicePropertyTransportType, UInt32(0)) ?? 0
    let four = withUnsafeBytes(of: t.bigEndian) { String(decoding: $0, as: UTF8.self) }
    return ["kind": t == 0 ? "unknown" : four, "rate": number(id, kAudioDevicePropertyNominalSampleRate, 0.0) ?? 0, "inputs": inputs(id)]
}
// macOS slows the timers of a program with no window (120 s took 192 in the first rehearsal), and may let the Mac
// sleep. Neither, while this runs. It goes with the process and is no setting.
let awake = ProcessInfo.processInfo.beginActivity(options: [.userInitiated, .idleSystemSleepDisabled], reason: "HyperMe Sound Check")
var signals: [DispatchSourceSignal] = []
func onEnd(_ work: @escaping () -> Void) {
    for s in [SIGTERM, SIGINT] {
        signal(s, SIG_IGN)
        let source = DispatchSource.makeSignalSource(signal: s, queue: .global()); source.setEventHandler(handler: work); source.resume(); signals.append(source)
    }
}

if args[1] == "tone" {
    let engine = AVAudioEngine(), made = UnsafeMutablePointer<Int>.allocate(capacity: 1); made.pointee = 0
    let format = AVAudioFormat(standardFormatWithSampleRate: 48000, channels: 1)!
    var phase = 0.0
    // 1% of full scale, -40 dB: quiet, and never a whole block of zeros. SOUND_CHECK_SILENT is the rehearsal's.
    let loud = ProcessInfo.processInfo.environment["SOUND_CHECK_SILENT"] == "1" ? 0 : 0.01
    let tone = AVAudioSourceNode(format: format) { _, _, count, list in
        let p = UnsafeMutableAudioBufferListPointer(list)[0].mData!.assumingMemoryBound(to: Float.self)
        for i in 0..<Int(count) { p[i] = Float(sin(phase) * loud); phase += 2 * .pi * 440 / 48000 }
        if phase > 2e6 * .pi { phase = phase.truncatingRemainder(dividingBy: 2 * .pi) }
        made.pointee += Int(count)
        return noErr
    }
    engine.attach(tone); engine.connect(tone, to: engine.mainMixerNode, format: format)
    NotificationCenter.default.addObserver(forName: .AVAudioEngineConfigurationChange, object: engine, queue: .main) { _ in
        say("restarted"); try? engine.start()
    }
    do { try engine.start() } catch { stop("the tone did not start") }
    say("tone", ["pid": getpid(), "zero": Double(begun) / 1e9])
    onEnd { engine.stop(); say("end"); exit(0) }
    let timer = DispatchSource.makeTimerSource(queue: .main); timer.schedule(deadline: .now() + 1, repeating: 1)
    timer.setEventHandler { say("made", ["frames": made.pointee]); if since() > 1700 || getppid() == 1 { engine.stop(); say("end"); exit(0) } }
    timer.resume()
    dispatchMain()
}

let env = ProcessInfo.processInfo.environment
let hosted = env["GITHUB_ACTIONS"] == "true" && env["RUNNER_ENVIRONMENT"] == "github-hosted" && NSUserName() == "runner"
let device = output()
say("output", kind(device).merging(["also_the_tones": number(system, kAudioHardwarePropertyDefaultOutputDevice, AudioObjectID(0)) == device, "zero": Double(begun) / 1e9]) { a, _ in a })
guard device != 0, let deviceUID = uid(device) else { stop("there is no output") }
guard inputs(device) == 0 || hosted else { stop("this output also has a microphone") }
// A display may drop its output when it sleeps, and headphones may switch theirs.
guard hosted || number(device, kAudioDevicePropertyTransportType, UInt32(0)) == kAudioDeviceTransportTypeBuiltIn else { stop("the output is not the Mac's own") }
guard hosted || number(system, kAudioHardwarePropertyDefaultOutputDevice, AudioObjectID(0)) == device else { stop("alerts and sound have different outputs") }
if args[1] == "look" { say("end"); exit(0) }

guard args[1] == "listen", args.count == 6, let pid = pid_t(args[4]), let minutes = Double(args[5]), minutes <= 20 else { exit(1) }
let stopFile = args[3]
func path(_ p: pid_t) -> String {
    var b = [CChar](repeating: 0, count: 4096); return proc_pidpath(p, &b, 4096) > 0 ? String(cString: b) : ""
}
guard path(pid) == path(getpid()), path(pid) != "" else { stop("that program is not the tone's") }

var a = at(kAudioHardwarePropertyTranslatePIDToProcessObject), who = pid, object = AudioObjectID(0), size = UInt32(MemoryLayout<AudioObjectID>.size)
guard AudioObjectGetPropertyData(system, &a, UInt32(MemoryLayout<pid_t>.size), &who, &size, &object) == noErr, object != 0 else { stop("macOS does not know the tone's program") }
let what = CATapDescription(monoMixdownOfProcesses: [object])
what.isPrivate = true; what.muteBehavior = .unmuted

var tap = AudioObjectID(0), both = AudioObjectID(0), proc: AudioDeviceIOProcID?
let ending = NSLock(); var ended = false
let queue = DispatchQueue(label: "sound")
// All of these are touched on `queue` only.
var last: Double?, zeros: Double?, silent = false, blocks = 0, dead = 0, holes = 0, from: Double?, peak: Float = 0, clock = 0.0
func finish(_ why: String, _ code: Int32) -> Never {
    ending.lock(); if ended { ending.unlock(); while true { sleep(1) } }; ended = true; ending.unlock()
    if both != 0 {
        if let proc { AudioDeviceStop(both, proc); AudioDeviceDestroyIOProcID(both, proc) }
        AudioHardwareDestroyAggregateDevice(both)
    }
    if tap != 0 { AudioHardwareDestroyProcessTap(tap) }
    queue.sync { say("sum", ["blocks": blocks, "silent_blocks": dead, "breaks": holes, "seconds": from.map { max(clock - $0, 0) } ?? 0, "peak": Double(peak)]) }
    say(code == 0 ? "stopped" : "not_measured", ["why": why]); say("end"); exit(code)
}
onEnd { finish("asked to stop", 0) }
// macOS's question: nobody answers for 2 minutes, or it is refused, which gives only zeros.
var opened = false
/// Whether a question of macOS is on the screen: only the names of the programs that have a window there are read.
let standIn = hosted ? env["SOUND_CHECK_STANDIN"] : nil // The rehearsal's own: a file is the question, and no block is heard.
func asked() -> Bool {
    if let standIn { return FileManager.default.fileExists(atPath: standIn) }
    let all = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]] ?? []
    return all.contains { $0[kCGWindowOwnerName as String] as? String == "UserNotificationCenter" }
}
Thread.detachNewThread {
    var shown = false, gone: Double?
    while true {
        Thread.sleep(forTimeInterval: 0.5)
        if FileManager.default.fileExists(atPath: stopFile) {
            if opened { finish("asked to stop", 0) } else { say("not_measured", ["why": "asked to stop before it began"]); say("end"); exit(3) }
        }
        if queue.sync(execute: { from }) != nil {} else if !asked() { if shown, gone == nil { gone = since(); say("question_gone") } } else { gone = nil; if !shown { shown = true; say("question") } }
        if !opened { if since() > 120 { say("not_measured", ["why": "no answer to macOS's question"]); say("end"); exit(3) }; continue }
        if kill(pid, 0) != 0 { finish("the tone's program ended", 3) }
        let (b, f, now) = queue.sync { (blocks, from, clock) }
        if f == nil, b > 48000 / 512 * 10 { finish("only silence: refused, or no tone", 3) }
        if f == nil, let gone, since() - gone > 13 { finish("the question went away and the tone is not heard", 3) }
        if since() > 130, f == nil, gone == nil { finish("no sound at all: no answer to macOS's question, or none came", 3) }
        if f != nil, since() - now > 5 { say("no_blocks", ["at": now]); finish("no more blocks came", 0) }
        if let f, now - f >= minutes * 60 { finish("the time is over", 0) }
    }
}
say("asking")
guard AudioHardwareCreateProcessTap(what, &tap) == noErr else { finish("macOS made no recording", 3) }
// Asked again: it holds that one program, and is no list of programs to leave out.
var d = at(kAudioTapPropertyDescription), dSize = UInt32(MemoryLayout<Unmanaged<CATapDescription>?>.size), dRef: Unmanaged<CATapDescription>?
let read = AudioObjectGetPropertyData(tap, &d, 0, nil, &dSize, &dRef)
guard read == noErr, let held = dRef?.takeRetainedValue(), held.processes == [object], !held.isExclusive else { finish("the recording is not limited to the tone", 3) }
say("limited", ["programs": held.processes.count])
guard AudioHardwareCreateAggregateDevice([
    kAudioAggregateDeviceNameKey: "HyperMe Sound Check", kAudioAggregateDeviceUIDKey: UUID().uuidString,
    kAudioAggregateDeviceMainSubDeviceKey: deviceUID, kAudioAggregateDeviceIsPrivateKey: true,
    kAudioAggregateDeviceIsStackedKey: false, kAudioAggregateDeviceTapAutoStartKey: true,
    kAudioAggregateDeviceSubDeviceListKey: [[kAudioSubDeviceUIDKey: deviceUID]],
    kAudioAggregateDeviceTapListKey: [[kAudioSubTapDriftCompensationKey: true, kAudioSubTapUIDKey: what.uuid.uuidString]],
] as CFDictionary, &both) == noErr else { finish("macOS made no device for it", 3) }
let rate = number(both, kAudioDevicePropertyNominalSampleRate, 0.0) ?? 48000
let made = AudioDeviceCreateIOProcIDWithBlock(&proc, both, queue) { _, input, time, _, _ in
    // The tap is the last. What comes before it, on GitHub's device only, is never looked at.
    if standIn != nil { return }
    guard let b = UnsafeMutableAudioBufferListPointer(UnsafeMutablePointer(mutating: input)).last, let data = b.mData, b.mDataByteSize > 0 else { return }
    let channels = Int(max(b.mNumberChannels, 1)), count = Int(b.mDataByteSize) / 4, p = data.assumingMemoryBound(to: Float.self)
    guard time.pointee.mFlags.contains(.hostTimeValid) else { say("untimed"); return }
    let first = AVAudioTime.seconds(forHostTime: time.pointee.mHostTime) - Double(begun) / 1e9, to = first + Double(count / channels) / rate
    blocks += 1; clock = to
    var top: Float = 0
    for i in 0..<count { top = max(top, abs(p[i])) }
    peak = max(peak, top)
    if from != nil, let last, first - last > 0.005 { holes += 1; if holes <= 2000 { say("break", ["at": first, "ms": ((first - last) * 10000).rounded() / 10]) } }
    last = max(last ?? to, to)
    if top == 0 {
        if from != nil { dead += 1 }
        if zeros == nil { zeros = first }
        if from != nil, !silent, to - zeros! >= 0.05 { silent = true; say("silent", ["at": zeros!]) }
    } else {
        if from == nil { from = first; say("first_sound", ["at": first]) }
        if silent { say("sound_again", ["at": first]) }
        silent = false; zeros = nil
    }
}
guard made == noErr else { finish("macOS gave no reader", 3) }
for (id, s, name) in [(system, kAudioHardwarePropertyServiceRestarted, "sound_service_restarted"), (system, kAudioHardwarePropertyDefaultSystemOutputDevice, "output_changed"), (system, kAudioHardwarePropertyDefaultOutputDevice, "output_changed"),
                      (device, kAudioDevicePropertyDeviceIsAlive, "output_gone"), (device, kAudioDevicePropertyNominalSampleRate, "rate_changed")] {
    var a = at(s); AudioObjectAddPropertyListenerBlock(id, &a, .global()) { _, _ in say(name, kind(output())) }
}
// This is where macOS asks. The start may come back before the answer; the blocks come after it.
let started = AudioDeviceStart(both, proc)
guard started == noErr else { finish("macOS did not start it", 3) }
opened = true; say("open")
dispatchMain()
