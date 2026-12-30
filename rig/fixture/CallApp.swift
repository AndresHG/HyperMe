// Spec 1291 AC-33: another program that takes the microphone, or starts and stops sound quickly, for
// the live checks of the app's sensor (crates/hyperme-platform/examples/call_watch.rs reads it).
//
//   call-app <log.tsv> mic <seconds>     holds the default input that long, then lets it go and
//                                        stays 3 s more: letting go is not the end of the program
//   call-app <log.tsv> client <seconds>  is in macOS's list of sound processes that long, silent, and
//                                        logs how many are in it after 5 s
//   call-app <log.tsv> sound <seconds>   starts and stops silence on the default output, 0.1 s each
//   call-app <log.tsv> hear <seconds>    writes what the default input gives to <log.tsv>.pcm, mono
//                                        16-bit, and logs `hearing <rate> <first sample, Unix ms>`, and
//                                        `lost <samples>` where macOS gave it a piece fewer
//
// The log has one line for each thing done: its name, a tab, and when, in milliseconds of the clock
// the sensor uses (CLOCK_MONOTONIC_RAW). Nothing it hears is kept but by `hear`, for the rig's own tone.
//
// It opens the microphone, so it refuses to run anywhere but a GitHub-hosted macOS runner (AC-27),
// with the checks of rig/probe/guard.sh. It is not part of any product.
import AVFoundation
import CoreAudio

let env = ProcessInfo.processInfo.environment
guard env["GITHUB_ACTIONS"] == "true", env["RUNNER_ENVIRONMENT"] == "github-hosted",
      NSUserName() == "runner", env["ImageOS"]?.hasPrefix("macos") == true else {
    FileHandle.standardError.write(Data("REFUSED: the call app runs only on a GitHub-hosted macOS runner; it opens the microphone and starts nothing here\n".utf8))
    exit(2)
}

func fail(_ why: String) -> Never {
    FileHandle.standardError.write(Data("call-app: \(why)\n".utf8))
    exit(1)
}
let args = CommandLine.arguments
guard args.count == 4, let seconds = Double(args[3]) else { fail("usage: call-app LOG.TSV mic|client|sound|hear SECONDS") }
guard FileManager.default.createFile(atPath: args[1], contents: nil),
      let out = FileHandle(forWritingAtPath: args[1]) else { fail("cannot write \(args[1])") }
func log(_ what: String) {
    out.write(Data("\(what)\t\(clock_gettime_nsec_np(CLOCK_MONOTONIC_RAW) / 1_000_000)\n".utf8))
}

let engine = AVAudioEngine()
func start() {
    do { try engine.start() } catch { fail("the sound did not start: \(error)") }
}
switch args[2] {
case "mic":
    let format = engine.inputNode.outputFormat(forBus: 0)
    engine.inputNode.installTap(onBus: 0, bufferSize: 4096, format: format) { _, _ in }
    log("opening")
    start()
    log("opened")
    Thread.sleep(forTimeInterval: seconds)
    // macOS stops it when a sound device changes: then nothing was held.
    if !engine.isRunning { fail("macOS stopped the microphone early") }
    log("closing")
    engine.stop()
    log("closed")
    Thread.sleep(forTimeInterval: 3)
case "client":
    // Asking for the device is what lists a program; the engine's output is opened and never runs.
    engine.connect(engine.mainMixerNode, to: engine.outputNode, format: nil)
    engine.prepare()
    Thread.sleep(forTimeInterval: 5)
    var address = AudioObjectPropertyAddress(mSelector: kAudioHardwarePropertyProcessObjectList,
                                             mScope: kAudioObjectPropertyScopeGlobal, mElement: kAudioObjectPropertyElementMain)
    var size: UInt32 = 0
    let status = AudioObjectGetPropertyDataSize(AudioObjectID(kAudioObjectSystemObject), &address, 0, nil, &size)
    if status != noErr { fail("the list of sound processes could not be read: \(status)") }
    log("processes \(Int(size) / MemoryLayout<AudioObjectID>.size)")
    Thread.sleep(forTimeInterval: seconds)
case "sound":
    let format = AVAudioFormat(standardFormatWithSampleRate: 48000, channels: 1)!
    let silence = AVAudioSourceNode(format: format) { isSilence, _, _, list in
        isSilence.pointee = true
        for buffer in UnsafeMutableAudioBufferListPointer(list) {
            if let data = buffer.mData { memset(data, 0, Int(buffer.mDataByteSize)) }
        }
        return noErr
    }
    engine.attach(silence)
    engine.connect(silence, to: engine.mainMixerNode, format: format)
    let end = Date(timeIntervalSinceNow: seconds)
    while Date() < end {
        start()
        log("start")
        Thread.sleep(forTimeInterval: 0.1)
        engine.stop()
        log("stop")
        Thread.sleep(forTimeInterval: 0.1)
    }
case "hear":
    let format = engine.inputNode.outputFormat(forBus: 0)
    let path = args[1] + ".pcm"
    guard FileManager.default.createFile(atPath: path, contents: nil),
          let sound = FileHandle(forWritingAtPath: path) else { fail("cannot write \(path)") }
    var next: AVAudioFramePosition?
    engine.inputNode.installTap(onBus: 0, bufferSize: 4096, format: format) { buffer, when in
        guard let samples = buffer.floatChannelData?[0] else { return }
        if let next {
            if when.sampleTime != next { log("lost \(when.sampleTime - next)") }
        } else {
            let ago = AVAudioTime.seconds(forHostTime: mach_absolute_time()) - AVAudioTime.seconds(forHostTime: when.hostTime)
            log("hearing \(Int(format.sampleRate)) \(Int((Date().timeIntervalSince1970 - ago) * 1000))")
        }
        next = when.sampleTime + AVAudioFramePosition(buffer.frameLength)
        var pcm = Data(capacity: Int(buffer.frameLength) * 2)
        for i in 0 ..< Int(buffer.frameLength) {
            withUnsafeBytes(of: Int16(max(-1, min(1, samples[i])) * 32767).littleEndian) { pcm.append(contentsOf: $0) }
        }
        sound.write(pcm)
    }
    start()
    Thread.sleep(forTimeInterval: seconds)
default:
    fail("no such thing to do: \(args[2])")
}
