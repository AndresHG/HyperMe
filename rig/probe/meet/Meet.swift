// Spec 1293, slice 0: what macOS lets a meeting recorder do, on a GitHub-hosted Mac runner.
// Throwaway: measures, is part of no product. Every line it prints is one JSON object with `t`,
// seconds since the machine started, so the logs of several copies can be laid side by side.
//
//   meet assets [--install]            Apple's recognizer: is it there, are es-ES and en-US installed
//   meet devices                       the sound devices, and the default input and output
//   meet default in|out NAME           makes the device whose name starts with NAME the default
//   meet witness --secs N              which programs use the microphone or play sound: every notice
//                                      macOS sends, and beside it a reading every 100 ms
//   meet call --secs N [--mic] [--tone HZ] [--device NAME [--channel N]] [--mute-at S --mute-for S]
//                                      a stand-in for a call app: opens the microphone, plays a tone,
//                                      on that one channel of the device (from 1), or on all
//   meet voice --tone HZ --by X --secs N
//                                      a stand-in for the person's voice: the tone on channel 3 of
//                                      BlackHole 16ch and its opposite, X as loud, on the last channel
//                                      of BlackHole 2ch. A tap of the Mac's sound mixes the two and hears
//                                      nothing, while whoever opens the first device as a microphone hears it
//   meet record --secs N [--mic] [--mic-at S] [--tap] [--out DIR] [--skip PID] [--listen HZ,HZ]
//                                      a stand-in for HyperMe: each side to its own WAV, with levels. Of the
//                                      Mac's sound also every break over 5 ms, which its WAV does not show
//   meet hold --secs N --skip PID --out DIR
//                                      a witness beside HyperMe, until SIGTERM or N: DIR/played.wav, what
//                                      BlackHole 2ch was really given to play, read from its own input with no
//                                      tap; DIR/tap-a.wav and tap-b.wav, two recordings of the Mac's sound,
//                                      each made and read as HyperMe's. All in memory until the end
//   meet hear LOCALE FILE... [--alone] reads files with Apple's speech detector and recognizer
//
// Runs only on a GitHub-hosted macOS runner (the checks of rig/probe/guard.sh), but for `hear` and `witness`.

import AudioToolbox
import AVFoundation
import CoreAudio
import Foundation
import Speech

let env = ProcessInfo.processInfo.environment
// `hear` only reads the files it is given, and `witness` opens no stream and needs no permission: they
// may run anywhere.
guard ["hear", "witness"].contains(CommandLine.arguments.dropFirst().first) || (env["GITHUB_ACTIONS"] == "true" && env["RUNNER_ENVIRONMENT"] == "github-hosted"
      && NSUserName() == "runner" && env["ImageOS"]?.hasPrefix("macos") == true) else {
    FileHandle.standardError.write(Data("REFUSED: meet runs only on a GitHub-hosted macOS runner\n".utf8))
    exit(2)
}

var args = Array(CommandLine.arguments.dropFirst())
func flag(_ name: String) -> Bool {
    guard let i = args.firstIndex(of: name) else { return false }
    args.remove(at: i); return true
}
func value(_ name: String) -> String? {
    guard let i = args.firstIndex(of: name), i + 1 < args.count else { return nil }
    let v = args[i + 1]; args.removeSubrange(i...(i + 1)); return v
}

// An app started with `open` has no stdout of ours, so `--log FILE` takes the lines too.
let logPath = value("--log")
let logFile: FileHandle? = logPath.flatMap {
    FileManager.default.createFile(atPath: $0, contents: nil)
    return FileHandle(forWritingAtPath: $0)
}
let out = NSLock()
func emit(_ event: String, _ fields: [String: Any] = [:]) {
    var all = fields
    all["ev"] = event
    all["t"] = (Double(DispatchTime.now().uptimeNanoseconds) / 1e6).rounded() / 1e3
    let line = (try! JSONSerialization.data(withJSONObject: all, options: [.sortedKeys])) + Data("\n".utf8)
    out.lock(); defer { out.unlock() }
    FileHandle.standardOutput.write(line)
    logFile?.write(line)
}
func code(_ s: OSStatus) -> String {
    let b = withUnsafeBytes(of: s.bigEndian) { Array($0) }
    return b.allSatisfy { (32...126).contains($0) } ? "'\(String(decoding: b, as: UTF8.self))'" : "\(s)"
}
func fail(_ at: String, _ s: OSStatus) -> Never { emit("error", ["at": at, "status": code(s)]); exit(3) }

// MARK: Core Audio's properties

let system = AudioObjectID(kAudioObjectSystemObject)
func address(_ s: AudioObjectPropertySelector, _ scope: AudioObjectPropertyScope = kAudioObjectPropertyScopeGlobal)
    -> AudioObjectPropertyAddress { .init(mSelector: s, mScope: scope, mElement: kAudioObjectPropertyElementMain) }
func read<T>(_ id: AudioObjectID, _ s: AudioObjectPropertySelector, _ zero: T) -> T? {
    var a = address(s), v = zero, size = UInt32(MemoryLayout<T>.size)
    return AudioObjectGetPropertyData(id, &a, 0, nil, &size, &v) == noErr ? v : nil
}
func ids(_ id: AudioObjectID, _ s: AudioObjectPropertySelector) -> [AudioObjectID] {
    var a = address(s), size: UInt32 = 0
    guard AudioObjectGetPropertyDataSize(id, &a, 0, nil, &size) == noErr, size > 0 else { return [] }
    var v = [AudioObjectID](repeating: 0, count: Int(size) / MemoryLayout<AudioObjectID>.size)
    guard AudioObjectGetPropertyData(id, &a, 0, nil, &size, &v) == noErr else { return [] }
    return Array(v.prefix(Int(size) / MemoryLayout<AudioObjectID>.size))
}
func text(_ id: AudioObjectID, _ s: AudioObjectPropertySelector) -> String {
    var a = address(s), size = UInt32(MemoryLayout<Unmanaged<CFString>?>.size)
    var v: Unmanaged<CFString>?
    guard AudioObjectGetPropertyData(id, &a, 0, nil, &size, &v) == noErr else { return "" }
    return (v?.takeRetainedValue() as String?) ?? ""
}
func device(named name: String) -> AudioObjectID? {
    ids(system, kAudioHardwarePropertyDevices).first { text($0, kAudioObjectPropertyName).hasPrefix(name) }
}
/// Two devices as one that only this program sees: the channels of the first, then those of the second.
func together(_ first: AudioObjectID, _ second: AudioObjectID) -> AudioObjectID {
    let uids = [first, second].map { text($0, kAudioDevicePropertyDeviceUID) }
    var both = AudioObjectID(0)
    let s = AudioHardwareCreateAggregateDevice([
        kAudioAggregateDeviceNameKey: "HyperMe rig voice",
        kAudioAggregateDeviceUIDKey: UUID().uuidString,
        kAudioAggregateDeviceMainSubDeviceKey: uids[0],
        kAudioAggregateDeviceIsPrivateKey: true,
        kAudioAggregateDeviceIsStackedKey: false,
        kAudioAggregateDeviceSubDeviceListKey: uids.enumerated().map {
            [kAudioSubDeviceUIDKey: $1, kAudioSubDeviceDriftCompensationKey: $0 > 0] as [String: Any]
        },
    ] as CFDictionary, &both)
    if s != noErr { fail("two devices as one", s) }
    return both
}
/// The channels of each stream that a device plays, as Core Audio has them now.
func buffers(_ id: AudioObjectID) -> [Int] {
    var a = address(kAudioDevicePropertyStreamConfiguration, kAudioObjectPropertyScopeOutput), size: UInt32 = 0
    guard AudioObjectGetPropertyDataSize(id, &a, 0, nil, &size) == noErr, size > 0 else { return [] }
    let raw = UnsafeMutableRawPointer.allocate(byteCount: Int(size), alignment: 16)
    defer { raw.deallocate() }
    guard AudioObjectGetPropertyData(id, &a, 0, nil, &size, raw) == noErr else { return [] }
    return UnsafeMutableAudioBufferListPointer(raw.assumingMemoryBound(to: AudioBufferList.self)).map { Int($0.mNumberChannels) }
}
/// Writes `x` on one channel of a device's output (-1: the last it has now); `clear` silences the others.
func put(_ list: UnsafeMutablePointer<AudioBufferList>, _ at: Int, clear: Bool, _ x: (Int) -> Float) {
    let all = UnsafeMutableAudioBufferListPointer(list)
    let channel = at >= 0 ? at : all.reduce(0) { $0 + Int($1.mNumberChannels) } - 1
    var first = 0
    for b in all {
        let n = Int(b.mNumberChannels)
        guard n > 0, let data = b.mData else { first += n; continue }
        if clear { memset(data, 0, Int(b.mDataByteSize)) }
        if channel >= first, channel < first + n {
            let p = data.assumingMemoryBound(to: Float.self)
            for i in 0..<Int(b.mDataByteSize) / 4 / n { p[i * n + channel - first] = x(i) }
        }
        first += n
    }
}
/// Leaves a device's inputs closed for one player: open, they make it a program that uses the microphone.
/// Or its outputs for one that only listens; or all but the last stream, which is the tap's.
func noInputs(_ id: AudioObjectID, _ proc: AudioDeviceIOProcID, _ scope: AudioObjectPropertyScope = kAudioObjectPropertyScopeInput,
              butLast: Bool = false) -> OSStatus {
    var a = address(kAudioDevicePropertyIOProcStreamUsage, scope), size: UInt32 = 0
    var s = AudioObjectGetPropertyDataSize(id, &a, 0, nil, &size)
    guard s == noErr, size > 0 else { return s }
    let raw = UnsafeMutableRawPointer.allocate(byteCount: Int(size), alignment: 16)
    defer { raw.deallocate() }
    memset(raw, 0, Int(size))
    // AudioHardwareIOProcStreamUsage: the player, how many streams, and for each whether it is on.
    raw.storeBytes(of: unsafeBitCast(proc, to: UnsafeMutableRawPointer.self), as: UnsafeMutableRawPointer.self)
    s = AudioObjectGetPropertyData(id, &a, 0, nil, &size, raw)
    if s != noErr { return s }
    let count = Int(raw.load(fromByteOffset: MemoryLayout<AudioHardwareIOProcStreamUsage>.offset(of: \.mNumberStreams)!, as: UInt32.self))
    let on = MemoryLayout<AudioHardwareIOProcStreamUsage>.offset(of: \.mStreamIsOn)!
    for i in 0..<count { raw.storeBytes(of: butLast && i == count - 1 ? 1 : 0, toByteOffset: on + 4 * i, as: UInt32.self) }
    return AudioObjectSetPropertyData(id, &a, 0, nil, size, raw)
}
func defaultDevice(_ s: AudioObjectPropertySelector) -> AudioObjectID { read(system, s, AudioObjectID(0)) ?? 0 }

// MARK: Levels and files

let listen = (value("--listen") ?? "").split(separator: ",").compactMap { Double($0) }

/// One side of a recording: counts what arrives, writes it, and says how loud each second was.
final class Side {
    let name: String
    var file: AVAudioFile?
    var frames = 0, callbacks = 0, sum = 0.0, n = 0, peak: Float = 0
    var first: Double?
    /// For each tone of `--listen`, how much of it there is this second (one bin of a Fourier sum).
    var tones = listen.map { ($0, 0.0, 0.0) }
    var place = 0
    let rate: Double
    let lock = NSLock()
    /// Where the latest sound ended, by the clock of `t`; the breaks over 5 ms, and the blocks with no time.
    var end: Double?
    var breaks = 0, untimed = 0
    init(_ name: String, _ format: AVAudioFormat, _ dir: String?) throws {
        self.name = name
        rate = format.sampleRate
        file = try dir.map {
            try AVAudioFile(forWriting: URL(fileURLWithPath: "\($0)/\(name).wav"),
                            settings: [AVFormatIDKey: kAudioFormatLinearPCM, AVSampleRateKey: format.sampleRate,
                                       AVNumberOfChannelsKey: format.channelCount, AVLinearPCMBitDepthKey: 16,
                                       AVLinearPCMIsFloatKey: false],
                            commonFormat: format.commonFormat, interleaved: format.isInterleaved)
        }
    }
    /// Says a break before this block: where it began, how long it was, and after how many frames of the WAV.
    /// Asked before `take`, for the Mac's sound alone.
    func came(_ time: AudioTimeStamp, _ count: Int) {
        guard time.mFlags.contains(.hostTimeValid) else { untimed += 1; return }
        let from = AVAudioTime.seconds(forHostTime: time.mHostTime)
        if let end, from - end > 0.005 {
            breaks += 1
            emit("break", ["at": end, "ms": ((from - end) * 1e4).rounded() / 10, "frame": frames])
        }
        end = max(end ?? 0, from + Double(count) / rate)
    }
    func take(_ b: AVAudioPCMBuffer) {
        lock.lock(); defer { lock.unlock() }
        if first == nil { first = Double(DispatchTime.now().uptimeNanoseconds) / 1e9 }
        callbacks += 1; frames += Int(b.frameLength)
        for buf in UnsafeMutableAudioBufferListPointer(b.mutableAudioBufferList) {
            guard let p = buf.mData?.assumingMemoryBound(to: Float.self) else { continue }
            for i in 0..<Int(buf.mDataByteSize) / 4 { sum += Double(p[i] * p[i]); n += 1; peak = max(peak, abs(p[i])) }
        }
        if !tones.isEmpty, let data = b.floatChannelData {
            // One channel from the mean of all, as HyperMe makes it.
            let count = Int(b.format.channelCount), step = b.stride
            for i in 0..<Int(b.frameLength) {
                var x = 0.0
                for c in 0..<count { x += Double(data[c][i * step]) }
                x /= Double(count)
                for t in tones.indices {
                    let turn = 2 * .pi * tones[t].0 * Double(place + i) / rate
                    tones[t].1 += x * cos(turn); tones[t].2 += x * sin(turn)
                }
            }
            place += Int(b.frameLength)
        }
        try? file?.write(from: b)
    }
    func close() { lock.lock(); file = nil; lock.unlock() }  // writes the length into the header
    func second() {
        lock.lock(); defer { lock.unlock() }
        let rms = n == 0 ? -160 : 10 * log10(max(sum / Double(n), 1e-16))
        emit("level", ["side": name, "db": (rms * 10).rounded() / 10, "peak": Double(peak), "frames": frames, "callbacks": callbacks])
        if !tones.isEmpty {
            var said: [String: Double] = [:]
            for t in tones.indices {
                let size = place == 0 ? 0 : 2 * (tones[t].1 * tones[t].1 + tones[t].2 * tones[t].2).squareRoot() / Double(place)
                said[String(Int(tones[t].0))] = (200 * log10(max(size, 1e-8))).rounded() / 10
                tones[t].1 = 0; tones[t].2 = 0
            }
            emit("tones", ["side": name, "db": said])
            place = 0
        }
        sum = 0; n = 0; peak = 0
    }
}

func startMic(_ dir: String?) throws -> (AVAudioEngine, Side) {
    let engine = AVAudioEngine()
    let format = engine.inputNode.outputFormat(forBus: 0)
    emit("mic_format", ["rate": format.sampleRate, "channels": format.channelCount])
    let side = try Side("mic", format, dir)
    engine.inputNode.installTap(onBus: 0, bufferSize: 4096, format: format) { b, _ in side.take(b) }
    // When a sound device changes, macOS stops the engine and says so: whoever records opens it again.
    NotificationCenter.default.addObserver(forName: .AVAudioEngineConfigurationChange, object: engine, queue: .main) { _ in
        emit("mic_stopped_by_macos")
        engine.inputNode.removeTap(onBus: 0)
        let now = engine.inputNode.outputFormat(forBus: 0)
        engine.inputNode.installTap(onBus: 0, bufferSize: 4096, format: now) { b, _ in side.take(b) }
        do { try engine.start(); emit("mic_open_again", ["rate": now.sampleRate, "channels": now.channelCount]) }
        catch { emit("error", ["at": "mic again", "msg": "\(error)"]) }
    }
    try engine.start()
    emit("mic_started")
    return (engine, side)
}

/// Everything the Mac plays, except this program and `skip`: a tap, and the private device it is read through.
/// `asHyperMe`: without the key that lets a start wait until some app plays.
func tapDevice(skip: [pid_t], asHyperMe: Bool = false) -> (AudioObjectID, AudioObjectID, AVAudioFormat) {
    let out = ([getpid()] + skip).compactMap { pid -> AudioObjectID? in
        var a = address(kAudioHardwarePropertyTranslatePIDToProcessObject), p = pid, o = AudioObjectID(0)
        var size = UInt32(MemoryLayout<AudioObjectID>.size)
        let s = AudioObjectGetPropertyData(system, &a, UInt32(MemoryLayout<pid_t>.size), &p, &size, &o)
        return s == noErr && o != 0 ? o : nil
    }
    let what = CATapDescription(monoGlobalTapButExcludeProcesses: out)
    what.isPrivate = true
    what.muteBehavior = .unmuted
    var tap = AudioObjectID(0)
    emit("tap_asking", ["left_out": out.count])
    var s = AudioHardwareCreateProcessTap(what, &tap)
    emit("tap_created", ["status": code(s), "id": tap])
    if s != noErr { fail("tap", s) }
    var asbd = read(tap, kAudioTapPropertyFormat, AudioStreamBasicDescription())!
    let format = AVAudioFormat(streamDescription: &asbd)!
    emit("tap_format", ["rate": format.sampleRate, "channels": format.channelCount])
    let output = text(defaultDevice(kAudioHardwarePropertyDefaultSystemOutputDevice), kAudioDevicePropertyDeviceUID)
    var agg = AudioObjectID(0)
    var parts: [String: Any] = [
        kAudioAggregateDeviceNameKey: "HyperMe meeting probe",
        kAudioAggregateDeviceUIDKey: UUID().uuidString,
        kAudioAggregateDeviceMainSubDeviceKey: output,
        kAudioAggregateDeviceIsPrivateKey: true,
        kAudioAggregateDeviceIsStackedKey: false,
        kAudioAggregateDeviceSubDeviceListKey: [[kAudioSubDeviceUIDKey: output]],
        kAudioAggregateDeviceTapListKey: [[kAudioSubTapDriftCompensationKey: true, kAudioSubTapUIDKey: what.uuid.uuidString]],
    ]
    if !asHyperMe { parts[kAudioAggregateDeviceTapAutoStartKey] = true }
    s = AudioHardwareCreateAggregateDevice(parts as CFDictionary, &agg)
    emit("aggregate_created", ["status": code(s)])
    if s != noErr { fail("aggregate", s) }
    return (tap, agg, format)
}
func startTap(_ dir: String?, skip: [pid_t]) throws -> (AudioObjectID, AudioObjectID, AudioDeviceIOProcID, Side) {
    let (tap, agg, format) = tapDevice(skip: skip)
    let side = try Side("system", format, dir)
    var proc: AudioDeviceIOProcID?
    var told = false
    var s = AudioDeviceCreateIOProcIDWithBlock(&proc, agg, DispatchQueue(label: "tap")) { _, input, time, _, _ in
        // An output device that also has a microphone (a headset, BlackHole) puts its own streams
        // before the tap's: the tap is the last buffer, not the only one.
        let all = UnsafeMutableAudioBufferListPointer(UnsafeMutablePointer(mutating: input))
        if !told {
            told = true
            emit("tap_first", ["buffers": all.map { Int($0.mNumberChannels) }, "at": AVAudioTime.seconds(forHostTime: time.pointee.mHostTime)])
        }
        guard let last = all.last else { return }
        var one = AudioBufferList(mNumberBuffers: 1, mBuffers: last)
        if let b = AVAudioPCMBuffer(pcmFormat: format, bufferListNoCopy: &one) { side.came(time.pointee, Int(b.frameLength)); side.take(b) }
    }
    if s != noErr { fail("ioproc", s) }
    s = AudioDeviceStart(agg, proc)
    emit("tap_started", ["status": code(s)])
    if s != noErr { fail("start", s) }
    return (tap, agg, proc!, side)
}

/// One recording of `hold`. The audio thread only writes numbers into memory made beforehand, as HyperMe's does: a
/// file written there would hold the sound up, and break what it is there to witness.
final class Held {
    struct Block { var host: UInt64 = 0, sample = 0.0, frames = 0, timed = false }
    let name: String, room: Int, most: Int, samples: UnsafeMutablePointer<Int16>, blocks: UnsafeMutablePointer<Block>
    var frames = 0, count = 0, full = false, faint = 0, rate = 0.0
    var device = AudioObjectID(0), tap = AudioObjectID(0), proc: AudioDeviceIOProcID?
    init(_ name: String, _ secs: Double) {
        self.name = name
        room = Int(secs * 48000); most = Int(secs * 48000 / 64)
        samples = .allocate(capacity: room); samples.initialize(repeating: 0, count: room)
        blocks = .allocate(capacity: most); blocks.initialize(repeating: Block(), count: most)
    }
    /// The first channel of the last buffer. A block with no samples is counted too: HyperMe passes over it.
    func take(_ list: UnsafePointer<AudioBufferList>, _ time: UnsafePointer<AudioTimeStamp>) {
        var n = 0, sound = false, kept = false
        guard count < most else { full = true; return }
        if let b = UnsafeMutableAudioBufferListPointer(UnsafeMutablePointer(mutating: list)).last,
           let p = b.mData?.assumingMemoryBound(to: Float.self) {
            let step = max(1, Int(b.mNumberChannels))
            n = Int(b.mDataByteSize) / 4 / step
            guard frames + n <= room else { full = true; return }
            for i in 0..<n {
                let x = p[i * step], y = x.isFinite ? Int16(max(-1, min(1, x)) * 32767) : 0
                samples[frames + i] = y
                if x != 0 { sound = true }
                if y != 0 { kept = true }
            }
        }
        // Sound too faint for its file, which has zeros there.
        if sound && !kept { faint += 1 }
        let t = time.pointee
        blocks[count] = Block(host: t.mHostTime, sample: t.mSampleTime, frames: n, timed: t.mFlags.contains(.hostTimeValid))
        frames += n; count += 1
    }
    func start(on device: AudioObjectID, tap: AudioObjectID = 0, alone: Bool = false) {
        self.device = device; self.tap = tap
        rate = read(device, kAudioDevicePropertyNominalSampleRate, Float64(0)) ?? 0
        var s = AudioDeviceCreateIOProcIDWithBlock(&proc, device, nil) { [self] _, input, time, _, _ in take(input, time) }
        if s != noErr { fail("\(name)'s ioproc", s) }
        // Of the tap's device only the tap, and nothing to say when it is alone, as HyperMe; on the other, nothing is played.
        if tap == 0 { s = noInputs(device, proc!, kAudioObjectPropertyScopeOutput) }
        else if !alone { s = noInputs(device, proc!, butLast: true) }
        if s != noErr { fail("\(name)'s streams", s) }
        s = AudioDeviceStart(device, proc)
        if s != noErr { fail("\(name)'s start", s) }
    }
    func stop() {
        AudioDeviceStop(device, proc)
        if let proc { AudioDeviceDestroyIOProcID(device, proc) }
        if tap != 0 { AudioHardwareDestroyAggregateDevice(device); AudioHardwareDestroyProcessTap(tap) }
    }
    /// `break`: over 5 ms with no block, or a jump of 1 ms or more in macOS's own count of samples. `back`: a block
    /// stamped over 5 ms before the end of the last. `empty`: one with no samples.
    func tell() {
        var end: Double?, next = 0.0, at = 0, breaks = 0, untimed = 0, empty = 0, back = 0, first = -1.0
        for i in 0..<count {
            let b = blocks[i]
            if b.frames == 0 {
                empty += 1
                emit("empty", ["side": name, "at": b.timed ? AVAudioTime.seconds(forHostTime: b.host) : end ?? -1, "frame": at])
                continue
            }
            guard b.timed else { untimed += 1; at += b.frames; continue }
            let from = AVAudioTime.seconds(forHostTime: b.host)
            if let was = end {
                let said: [String: Any] = ["side": name, "at": was, "ms": ((from - was) * 1e4).rounded() / 10, "frame": at, "jump": b.sample - next]
                if from - was < -0.005 { back += 1; emit("back", said) }
                else if from - was > 0.005 || abs(b.sample - next) >= 48 { breaks += 1; emit("break", said) }
            } else { first = from }
            end = from + Double(b.frames) / rate; next = b.sample + Double(b.frames); at += b.frames
        }
        emit("held", ["side": name, "at": first, "frames": frames, "blocks": count, "breaks": breaks, "back": back, "empty": empty,
                      "untimed": untimed, "full": full, "faint": faint, "rate": rate])
    }
    func write(_ dir: String) throws {
        func le<T: FixedWidthInteger>(_ x: T) -> Data { withUnsafeBytes(of: x.littleEndian) { Data($0) } }
        let bytes = UInt32(frames * 2), hz = UInt32(rate)
        var file = Data("RIFF".utf8)
        for part in [le(36 + bytes), Data("WAVEfmt ".utf8), le(UInt32(16)), le(UInt16(1)), le(UInt16(1)), le(hz), le(hz * 2),
                     le(UInt16(2)), le(UInt16(16)), Data("data".utf8), le(bytes)] { file.append(part) }
        file.append(Data(bytesNoCopy: samples, count: Int(bytes), deallocator: .none))
        try file.write(to: URL(fileURLWithPath: "\(dir)/\(name).wav"))
    }
}

func permission() -> String {
    ["not_determined", "restricted", "denied", "authorized"][AVCaptureDevice.authorizationStatus(for: .audio).rawValue]
}

// MARK: The commands

let command = args.isEmpty ? "" : args.removeFirst()
let secs = Double(value("--secs") ?? "10")!
emit("begin", ["command": command, "pid": getpid(), "bundle": Bundle.main.bundleIdentifier ?? "", "mic_permission": permission()])
// Every copy ends by itself, whatever hangs.
DispatchQueue.global().asyncAfter(deadline: .now() + secs + 120) { emit("error", ["at": "timeout"]); exit(4) }

switch command {
case "assets":
    let install = flag("--install")
    emit("recognizer", ["available": SpeechTranscriber.isAvailable,
                        "supported": await SpeechTranscriber.supportedLocales.map { $0.identifier(.bcp47) }.sorted(),
                        "installed": await SpeechTranscriber.installedLocales.map { $0.identifier(.bcp47) }.sorted()])
    for l in ["es-ES", "en-US"] {
        let mods: [any SpeechModule] = [SpeechTranscriber(locale: Locale(identifier: l), preset: .transcription), SpeechDetector()]
        emit("model", ["locale": l, "status": "\(await AssetInventory.status(forModules: mods))"])
        guard install else { continue }
        let start = Date()
        do {
            try await AssetInventory.assetInstallationRequest(supporting: mods)?.downloadAndInstall()
            emit("model", ["locale": l, "status": "\(await AssetInventory.status(forModules: mods))", "seconds": Date().timeIntervalSince(start)])
        } catch { emit("error", ["at": "install \(l)", "msg": "\(error)"]) }
    }

case "devices":
    for d in ids(system, kAudioHardwarePropertyDevices) {
        emit("device", ["name": text(d, kAudioObjectPropertyName), "uid": text(d, kAudioDevicePropertyDeviceUID)])
    }
    emit("defaults", ["in": text(defaultDevice(kAudioHardwarePropertyDefaultInputDevice), kAudioObjectPropertyName),
                      "out": text(defaultDevice(kAudioHardwarePropertyDefaultOutputDevice), kAudioObjectPropertyName)])

case "default":
    guard args.count == 2, var d = device(named: args[1]) else { emit("error", ["at": "no such device"]); exit(3) }
    let which = args[0] == "in" ? [kAudioHardwarePropertyDefaultInputDevice]
        : [kAudioHardwarePropertyDefaultOutputDevice, kAudioHardwarePropertyDefaultSystemOutputDevice]
    for s in which {
        var a = address(s)
        emit("set", ["status": code(AudioObjectSetPropertyData(system, &a, 0, nil, UInt32(MemoryLayout<AudioObjectID>.size), &d))])
    }

case "witness":
    // `notice` lines come from macOS's listeners; `poll` lines from reading every 100 ms. A change
    // that only `poll` shows is a notice that did not arrive.
    struct Use: Equatable { var mic: Bool, plays: Bool }
    let queue = DispatchQueue(label: "witness")
    var watched = Set<AudioObjectID>(), last: [AudioObjectID: Use] = [:], names: [AudioObjectID: [String: Any]] = [:]
    func use(_ p: AudioObjectID) -> Use {
        Use(mic: (read(p, kAudioProcessPropertyIsRunningInput, UInt32(0)) ?? 0) != 0,
            plays: (read(p, kAudioProcessPropertyIsRunningOutput, UInt32(0)) ?? 0) != 0)
    }
    func who(_ p: AudioObjectID, _ u: Use) -> [String: Any] {
        (names[p] ?? [:]).merging(["mic": u.mic, "plays": u.plays]) { $1 }
    }
    func look(_ via: String) {
        let now = ids(system, kAudioHardwarePropertyProcessObjectList)
        for p in now where !watched.contains(p) {
            watched.insert(p)
            names[p] = ["pid": Int(read(p, kAudioProcessPropertyPID, pid_t(0)) ?? 0), "app": text(p, kAudioProcessPropertyBundleID)]
            for s in [kAudioProcessPropertyIsRunningInput, kAudioProcessPropertyIsRunningOutput, kAudioProcessPropertyIsRunning, kAudioProcessPropertyDevices] {
                var a = address(s, kAudioObjectPropertyScopeWildcard)
                AudioObjectAddPropertyListenerBlock(p, &a, queue) { _, _ in emit("notice", who(p, use(p)).merging(["about": code(OSStatus(bitPattern: s))]) { $1 }) }
            }
            last[p] = use(p)
            emit("seen", who(p, last[p]!).merging(["via": via]) { $1 })
        }
        for p in watched.subtracting(now) {
            emit("gone", (names[p] ?? [:]).merging(["via": via]) { $1 })
            watched.remove(p); last[p] = nil
        }
        for p in now { let u = use(p); if u != last[p] { last[p] = u; emit("poll", who(p, u)) } }
    }
    // The other way to know: each device says when anybody at all starts or stops using it.
    for d in ids(system, kAudioHardwarePropertyDevices) {
        var a = address(kAudioDevicePropertyDeviceIsRunningSomewhere)
        AudioObjectAddPropertyListenerBlock(d, &a, queue) { _, _ in
            emit("device_notice", ["name": text(d, kAudioObjectPropertyName), "running": (read(d, kAudioDevicePropertyDeviceIsRunningSomewhere, UInt32(0)) ?? 0) != 0])
        }
    }
    var list = address(kAudioHardwarePropertyProcessObjectList)
    AudioObjectAddPropertyListenerBlock(system, &list, queue) { _, _ in look("notice") }
    let timer = DispatchSource.makeTimerSource(queue: queue)
    timer.schedule(deadline: .now(), repeating: 0.1)
    timer.setEventHandler { look("poll") }
    timer.resume()
    try await Task.sleep(for: .seconds(secs))
    timer.cancel()

case "call":
    let mic = flag("--mic"), hz = value("--tone").flatMap(Double.init), dev = value("--device")
    let channel = value("--channel").flatMap(Int.init)
    let muteAt = Double(value("--mute-at") ?? "0")!, muteFor = Double(value("--mute-for") ?? "0")!
    var input: AVAudioEngine?
    if mic { input = try startMic(nil).0 }
    let player = AVAudioEngine()
    if let hz {
        let target = dev.flatMap(device(named:))
        if dev != nil {
            guard var d = target else { emit("error", ["at": "no such device"]); exit(3) }
            let s = AudioUnitSetProperty(player.outputNode.audioUnit!, kAudioOutputUnitProperty_CurrentDevice,
                                         kAudioUnitScope_Global, 0, &d, UInt32(MemoryLayout<AudioObjectID>.size))
            if s != noErr { fail("output device", s) }
        }
        var f = AVAudioFormat(standardFormatWithSampleRate: 48000, channels: 1)!
        if channel != nil {
            // The device's own channels, which no mixer spreads.
            let all = player.outputNode.outputFormat(forBus: 0).channelCount
            guard all >= 2, channel! <= all, let layout = AVAudioChannelLayout(layoutTag: kAudioChannelLayoutTag_DiscreteInOrder | all) else {
                emit("error", ["at": "no such channel", "channels": all]); exit(3)
            }
            f = AVAudioFormat(standardFormatWithSampleRate: 48000, channelLayout: layout)
        }
        var phase = 0.0
        let tone = AVAudioSourceNode(format: f) { _, _, count, list in
            let buffers = UnsafeMutableAudioBufferListPointer(list)
            for i in 0..<Int(count) {
                let x = Float(sin(phase) * 0.2); phase += 2 * .pi * hz / 48000
                for (c, b) in buffers.enumerated() {
                    b.mData!.assumingMemoryBound(to: Float.self)[i] = channel == nil || c == channel! - 1 ? x : 0
                }
            }
            return noErr
        }
        player.attach(tone); player.connect(tone, to: channel == nil ? player.mainMixerNode : player.outputNode, format: f)
        try player.start(); emit("tone_started", ["hz": hz, "channels": f.channelCount])
        // Choosing a device can stop the engine a moment later.
        try await Task.sleep(for: .seconds(1))
        if !player.isRunning { try player.start(); emit("tone_started_again") }
        NotificationCenter.default.addObserver(forName: .AVAudioEngineConfigurationChange, object: player, queue: .main) { _ in
            // macOS puts the tone back on the default device: it goes where it was told to.
            if var d = target {
                AudioUnitSetProperty(player.outputNode.audioUnit!, kAudioOutputUnitProperty_CurrentDevice,
                                     kAudioUnitScope_Global, 0, &d, UInt32(MemoryLayout<AudioObjectID>.size))
            }
            try? player.start(); emit("tone_started_again")
        }
    }
    if muteFor > 0 {
        try await Task.sleep(for: .seconds(muteAt))
        input?.stop(); emit("mic_let_go")
        try await Task.sleep(for: .seconds(muteFor))
        try input?.start(); emit("mic_taken_again")
        try await Task.sleep(for: .seconds(max(0, secs - muteAt - muteFor)))
    } else { try await Task.sleep(for: .seconds(secs)) }
    input?.stop(); player.stop(); emit("stopped")

case "voice":
    // By Core Audio itself: an AVAudioEngine given the joined device still says it has 2 channels (run 52396705483).
    let hz = Double(value("--tone")!)!, by = Float(value("--by")!)!
    guard let one = device(named: "BlackHole 16ch"), let two = device(named: "BlackHole 2ch") else { emit("error", ["at": "no such device"]); exit(3) }
    let both = together(one, two)
    // A device just made is not ready at once.
    for _ in 0..<250 where buffers(both).reduce(0, +) != 18 { try await Task.sleep(for: .milliseconds(20)) }
    var phase = 0.0, made: AudioDeviceIOProcID?
    var s = AudioDeviceCreateIOProcIDWithBlock(&made, both, nil) { _, _, _, out, _ in
        let from = phase, step = 2 * .pi * hz / 48000
        var count = 0
        put(out, 2, clear: true) { count = max(count, $0 + 1); return Float(sin(from + step * Double($0)) * 0.2) }
        put(out, -1, clear: false) { -by * Float(sin(from + step * Double($0)) * 0.2) }
        phase = (from + step * Double(count)).truncatingRemainder(dividingBy: 2 * .pi)
    }
    guard s == noErr, let proc = made else { fail("the voice's player", s) }
    let closed = noInputs(both, proc)
    s = AudioDeviceStart(both, proc)
    if s != noErr { fail("the voice's start", s) }
    emit("tone_started", ["hz": hz, "channels": buffers(both), "inputs_closed": code(closed)])
    // What macOS says of this program, as HyperMe's sensor and the witness read it.
    try await Task.sleep(for: .seconds(2))
    let me = ids(system, kAudioHardwarePropertyProcessObjectList).first { (read($0, kAudioProcessPropertyPID, pid_t(0)) ?? 0) == getpid() }
    let uses: UInt32 = me.flatMap { read($0, kAudioProcessPropertyIsRunningInput, UInt32(0)) } ?? 9
    emit("voice_input", ["mic": uses == 0 ? "no" : uses == 9 ? "not known" : "yes"])
    try await Task.sleep(for: .seconds(secs))
    AudioDeviceStop(both, proc); AudioDeviceDestroyIOProcID(both, proc); emit("stopped")

case "record":
    let dir = value("--out"), skip = (value("--skip") ?? "").split(separator: ",").compactMap { pid_t($0) }
    var sides: [Side] = []
    var engine: AVAudioEngine?, tap: (AudioObjectID, AudioObjectID, AudioDeviceIOProcID, Side)?
    if flag("--mic") { let m = try startMic(dir); engine = m.0; sides.append(m.1) }
    // Off the main thread: asking for the tap may wait for the person's answer.
    if flag("--tap") {
        Thread.detachNewThread {
            do { let made = try startTap(dir, skip: skip); DispatchQueue.main.async { tap = made; sides.append(made.3) } }
            catch { emit("error", ["at": "tap", "msg": "\(error)"]) }
        }
    }
    // A dictation that starts while macOS's question about system sound is still open.
    let later = value("--mic-at").flatMap(Double.init)
    if let later {
        DispatchQueue.global().asyncAfter(deadline: .now() + later) {
            emit("mic_asked")
            do { let m = try startMic(nil); DispatchQueue.main.async { engine = m.0; sides.append(m.1) } }
            catch { emit("error", ["at": "mic", "msg": "\(error)"]) }
        }
    }
    for _ in 0..<Int(secs) { try await Task.sleep(for: .seconds(1)); sides.forEach { $0.second() } }
    engine?.stop()
    if let tap { AudioDeviceStop(tap.1, tap.2); AudioDeviceDestroyIOProcID(tap.1, tap.2)
        AudioHardwareDestroyAggregateDevice(tap.1); AudioHardwareDestroyProcessTap(tap.0)
        // How many it told: a log that lost one, or its end, does not count (rig/live/lost.py).
        emit("breaks", ["count": tap.3.breaks, "untimed": tap.3.untimed]) }
    for s in sides { s.close(); emit("side", ["side": s.name, "frames": s.frames, "first": s.first ?? -1]) }

case "hold":
    guard let dir = value("--out") else { emit("error", ["at": "no --out"]); exit(1) }
    let skip = (value("--skip") ?? "").split(separator: ",").compactMap { pid_t($0) }
    guard let output = device(named: "BlackHole 2ch"), output == defaultDevice(kAudioHardwarePropertyDefaultOutputDevice) else {
        emit("error", ["at": "the Mac does not play on BlackHole 2ch"]); exit(3)
    }
    let held = ["played", "tap-a", "tap-b"].map { Held($0, secs + 5) }
    let asked = UnsafeMutablePointer<Bool>.allocate(capacity: 1); asked.initialize(to: false)
    signal(SIGTERM, SIG_IGN)
    let term = DispatchSource.makeSignalSource(signal: SIGTERM, queue: .global())
    term.setEventHandler { asked.pointee = true }; term.resume()
    held[0].start(on: output)
    func inputs(_ id: AudioObjectID) -> Int {
        var a = address(kAudioDevicePropertyStreams, kAudioObjectPropertyScopeInput), size: UInt32 = 0
        return AudioObjectGetPropertyDataSize(id, &a, 0, nil, &size) == noErr ? Int(size) / MemoryLayout<AudioObjectID>.size : 0
    }
    // The output that `tapDevice` builds on, as HyperMe does: the one for alerts. It need not be the one that plays, and
    // a device with no input of its own gives the tap alone (run 52851806990 counted against the wrong one).
    let under = inputs(defaultDevice(kAudioHardwarePropertyDefaultSystemOutputDevice))
    for one in held.dropFirst() {
        let (tap, both, _) = tapDevice(skip: skip, asHyperMe: true)
        // A device just made may list its streams late, and the last has to be the tap's.
        for _ in 0..<80 where inputs(both) <= under { try await Task.sleep(for: .milliseconds(25)) }
        emit("tap_listed", ["side": one.name, "streams": inputs(both), "under": under])
        guard inputs(both) > under else { emit("error", ["at": "the tap's device does not list the tap"]); exit(3) }
        one.start(on: both, tap: tap, alone: inputs(both) == 1)
    }
    try await Task.sleep(for: .seconds(1))
    guard held.allSatisfy({ $0.frames > 0 && $0.rate == 48000 }) else {
        emit("error", ["at": "nothing comes", "frames": held.map(\.frames), "rates": held.map(\.rate)]); exit(3)
    }
    emit("holding")
    let last = Date().addingTimeInterval(secs)
    while !asked.pointee && Date() < last { try await Task.sleep(for: .milliseconds(250)) }
    held.forEach { $0.stop() }
    try await Task.sleep(for: .milliseconds(300))
    for one in held { one.tell(); try one.write(dir) }

case "hear":
    // Apple's detector does not run without the recognizer; `--alone` is the recognizer without it.
    let alone = flag("--alone")
    let locale = Locale(identifier: args.removeFirst())
    for level in alone ? [SpeechDetector.SensitivityLevel.medium] : [.low, .medium, .high] {
        for path in args {
            let words = SpeechTranscriber(locale: locale, transcriptionOptions: [], reportingOptions: [], attributeOptions: [.transcriptionConfidence])
            let detector = SpeechDetector(detectionOptions: .init(sensitivityLevel: level), reportResults: true)
            let analyzer = SpeechAnalyzer(modules: alone ? [words] : [detector, words])
            let file = try AVAudioFile(forReading: URL(fileURLWithPath: path))
            let start = DispatchTime.now().uptimeNanoseconds
            async let heard = { () async throws -> (Double, Int) in
                var secs = 0.0, n = 0
                if alone { return (0, 0) }
                for try await r in detector.results { n += 1; if r.speechDetected { secs += r.range.duration.seconds } }
                return (secs, n)
            }()
            async let said = { () async throws -> (Int, [Double]) in
                var n = 0, sure: [Double] = []
                for try await r in words.results where r.isFinal {
                    n += String(r.text.characters).split(separator: " ").count
                    sure += r.text.runs.compactMap(\.transcriptionConfidence)
                }
                return (n, sure)
            }()
            do {
                if let last = try await analyzer.analyzeSequence(from: file) { try await analyzer.finalizeAndFinish(through: last) }
                else { await analyzer.cancelAndFinishNow() }
                let (h, w) = try await (heard, said)
                emit("heard", ["file": path, "level": level.rawValue, "speech_secs": h.0, "results": h.1, "words": w.0,
                               "confidence": w.1.isEmpty ? 0 : w.1.reduce(0, +) / Double(w.1.count),
                               "secs": Double(file.length) / file.processingFormat.sampleRate,
                               "took": Double(DispatchTime.now().uptimeNanoseconds - start) / 1e9])
            } catch { emit("error", ["at": "hear", "file": path, "msg": "\(error)"]) }
        }
    }

default:
    emit("error", ["at": "no such command"]); exit(1)
}
emit("end")
exit(0)
