// Issue 1630: the quiet tone of the sitting's 20 minutes. Its pitch rises slowly, so any piece of a recording of it says
// which moment it is (rig/live/candidate.py). Started by rig/live/candidate-tone.sh. It has no microphone and no recording.
//   Tone look LOG    says whether the output is the Mac's own speakers, and starts nothing
//   Tone play LOG    plays until it is ended, its parent has gone, the output changes, or 1700 s
import AVFoundation
import CoreAudio
import Foundation

let args = CommandLine.arguments
guard args.count == 3 else { exit(1) }
FileManager.default.createFile(atPath: args[2], contents: nil)
let file = FileHandle(forWritingAtPath: args[2])!, begun = DispatchTime.now().uptimeNanoseconds, writing = NSLock()
func since() -> Double { Double(DispatchTime.now().uptimeNanoseconds - begun) / 1e9 }
/// One line. Times are seconds from this program's start; `zero` is that start by CLOCK_UPTIME_RAW.
func say(_ ev: String, _ more: [String: Any] = [:]) {
    var all = more; all["ev"] = ev; all["t"] = (since() * 1000).rounded() / 1000
    let line = try! JSONSerialization.data(withJSONObject: all, options: .sortedKeys) + Data("\n".utf8)
    writing.lock(); file.write(line); writing.unlock()
}

if args[1] == "look" {
    func number<T>(_ id: AudioObjectID, _ what: AudioObjectPropertySelector, _ none: T) -> T {
        var a = AudioObjectPropertyAddress(mSelector: what, mScope: kAudioObjectPropertyScopeGlobal, mElement: kAudioObjectPropertyElementMain)
        var value = none, size = UInt32(MemoryLayout<T>.size)
        return AudioObjectGetPropertyData(id, &a, 0, nil, &size, &value) == noErr ? value : none
    }
    let env = ProcessInfo.processInfo.environment
    let hosted = env["GITHUB_ACTIONS"] == "true" && env["RUNNER_ENVIRONMENT"] == "github-hosted" && NSUserName() == "runner"
    let output = number(AudioObjectID(kAudioObjectSystemObject), kAudioHardwarePropertyDefaultOutputDevice, AudioObjectID(0))
    guard output != 0, hosted || number(output, kAudioDevicePropertyTransportType, UInt32(0)) == kAudioDeviceTransportTypeBuiltIn else {
        say("not_measured", ["why": "the output is not the Mac's own"]); exit(3)
    }
    say("ready"); exit(0)
}
guard args[1] == "play" else { exit(1) }

// 400 Hz, rising by 0.6 Hz a second; 1 % of full scale, -40 dB.
let from = 400.0, rise = 0.6, loud = 0.01, rate = 48000.0
// macOS slows the timers of a program with no window. This goes with the process and is no setting.
let awake = ProcessInfo.processInfo.beginActivity(options: [.userInitiated, .idleSystemSleepDisabled], reason: "HyperMe's test tone")
let engine = AVAudioEngine(), made = UnsafeMutablePointer<Int>.allocate(capacity: 1); made.pointee = 0
let format = AVAudioFormat(standardFormatWithSampleRate: rate, channels: 1)!
let tone = AVAudioSourceNode(format: format) { _, _, count, list in
    let p = UnsafeMutableAudioBufferListPointer(list)[0].mData!.assumingMemoryBound(to: Float.self)
    for i in 0..<Int(count) {
        let s = Double(made.pointee + i) / rate, turns = from * s + rise / 2 * s * s
        p[i] = Float(sin(2 * .pi * (turns - turns.rounded(.down))) * loud)
    }
    made.pointee += Int(count)
    return noErr
}
func end() -> Never { engine.stop(); say("end"); exit(0) }
engine.attach(tone); engine.connect(tone, to: engine.mainMixerNode, format: format)
NotificationCenter.default.addObserver(forName: .AVAudioEngineConfigurationChange, object: engine, queue: .main) { _ in
    // Never again on another output: it would play on headphones, or on the speakers of a screen.
    say("restarted"); end()
}
do { try engine.start() } catch { say("not_measured", ["why": "the tone did not start"]); exit(3) }
say("tone", ["zero": Double(begun) / 1e9, "from": from, "rise": rise])
var signals: [DispatchSourceSignal] = []
for s in [SIGTERM, SIGINT] {
    signal(s, SIG_IGN)
    let source = DispatchSource.makeSignalSource(signal: s, queue: .main); source.setEventHandler { end() }; source.resume(); signals.append(source)
}
let timer = DispatchSource.makeTimerSource(queue: .main); timer.schedule(deadline: .now() + 1, repeating: 1)
timer.setEventHandler { say("made", ["frames": made.pointee]); if since() > 1700 || getppid() == 1 { end() } }
timer.resume()
dispatchMain()
